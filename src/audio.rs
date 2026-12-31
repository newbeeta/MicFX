//! WASAPI shared mode, automatic 48 kHz conversion, separate render clocks.
use crate::{dsp::*, wav::Wave};
use ebur128::{EbuR128, Mode};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Result, HSTRING},
    Win32::{
        Devices::FunctionDiscovery::{PKEY_DeviceInterface_FriendlyName, PKEY_Device_FriendlyName},
        Media::Audio::*,
        System::Com::*,
    },
};

use crate::is_virtual_bus;
// Avoid accumulating waveform data while Windows suspends tray redraws.
pub static METER_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

unsafe fn list(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Value> {
    let devices = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
    let id = |d: &IMMDevice| -> Result<String> {
        let id = d.GetId()?;
        let txt = id.to_string();
        CoTaskMemFree(Some(id.0.cast()));
        Ok(txt?)
    };
    let def = e
        .GetDefaultAudioEndpoint(flow, eCommunications)
        .and_then(|d| id(&d))
        .unwrap_or_default();
    let mut rows = vec![];
    let mut micfx = vec![];
    let mut vb = vec![];
    let mut virtual_sinks = vec![];
    for i in 0..devices.GetCount()? {
        if let Ok(d) = devices.Item(i) {
            if let Ok(uid) = id(&d) {
                let name = d
                    .OpenPropertyStore(STGM_READ)
                    .and_then(|s| s.GetValue(&PKEY_Device_FriendlyName))
                    .map(|p| p.to_string())
                    .unwrap_or_else(|_| uid.clone());
                let adapter = d
                    .OpenPropertyStore(STGM_READ)
                    .and_then(|s| s.GetValue(&PKEY_DeviceInterface_FriendlyName))
                    .map(|p| p.to_string())
                    .unwrap_or_default();
                // Keep both halves of our adapter out of the mic and monitor menus.
                if adapter.eq_ignore_ascii_case("VB-Audio Virtual Cable")
                    || name.ends_with("(VB-Audio Virtual Cable)")
                {
                    // The base cable also exposes a 16-channel playback device.
                    // Never feed it or use the cable as the source or monitor.
                    if flow == eCapture || name.to_ascii_lowercase().starts_with("cable input") {
                        vb.push(json!([uid, name]));
                    }
                } else if adapter.eq_ignore_ascii_case("MicFX Virtual Audio")
                    || name.ends_with("(MicFX Virtual Audio)")
                {
                    micfx.push(json!([uid, name]));
                } else if is_virtual_bus(&adapter, &name) {
                    if flow == eRender {
                        virtual_sinks.push(json!([uid, name]));
                    }
                } else {
                    rows.push(json!([uid, name]))
                }
            }
        }
    }
    let default_id = if rows.iter().any(|r| r[0] == def) {
        def
    } else {
        String::new()
    };
    Ok(json!({"def":default_id,"list":rows,"micfx":micfx,"vb":vb,"virtual":virtual_sinks}))
}
struct Capture {
    started: bool,
    _c: IAudioClient,
    s: IAudioCaptureClient,
    ch: usize,
}
struct Render {
    c: IAudioClient,
    s: IAudioRenderClient,
    size: u32,
    started: bool,
    q: VecDeque<Stereo>,
}
unsafe fn open(
    e: &IMMDeviceEnumerator,
    id: &str,
    input: bool,
    low_latency: bool,
    buffer: u32,
) -> Result<(IAudioClient, usize)> {
    let d = e.GetDevice(&HSTRING::from(id))?;
    let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
    let m = c.GetMixFormat()?;
    let channels = if input {
        (*m).nChannels.clamp(1, 32)
    } else {
        2
    };
    CoTaskMemFree(Some(m.cast()));
    let fmt = WAVEFORMATEX {
        wFormatTag: 3,
        nChannels: channels,
        nSamplesPerSec: 48000,
        nAvgBytesPerSec: 192000 * channels as u32,
        nBlockAlign: 4 * channels,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    // Try a short device-supported period on a separate client. Keep the
    // normal conversion path intact for endpoints locked to another format.
    if low_latency {
        use windows::core::Interface;
        if let Ok(low) = d.Activate::<IAudioClient3>(CLSCTX_ALL, None) {
            let (mut def, mut step, mut min, mut max) = (0, 0, 0, 0);
            if low
                .GetSharedModeEnginePeriod(&fmt, &mut def, &mut step, &mut min, &mut max)
                .is_ok()
                && step > 0
                && min <= max
            {
                let period = if buffer == 128 && min > 0 {
                    min
                } else {
                    (240u32.div_ceil(step) * step).clamp(min, max)
                };
                if period <= def
                    && low
                        .InitializeSharedAudioStream(0, period, &fmt, None)
                        .is_ok()
                {
                    return Ok((low.cast()?, channels as usize));
                }
            }
        }
    }
    let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    let mut dur = buffer as i64 * 10_000_000 / 48000;
    if buffer == 0 {
        let mut def = 100000;
        let _ = c.GetDevicePeriod(Some(&mut def), None);
        dur = (2 * def).clamp(50000, 900000);
    }
    c.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, dur, 0, &fmt, None)?;
    Ok((c, channels as usize))
}
impl Capture {
    unsafe fn new(
        e: &IMMDeviceEnumerator,
        id: &str,
        low_latency: bool,
        buffer: u32,
    ) -> Result<Self> {
        let (c, ch) = open(e, id, true, low_latency, buffer)?;
        let s = c.GetService()?;
        c.Start()?;
        Ok(Self {
            started: false,
            _c: c,
            s,
            ch,
        })
    }
    unsafe fn read(&mut self, channel: usize, out: &mut Vec<f32>, drops: &mut u64) -> Result<()> {
        out.clear();
        for _ in 0..10 {
            if self.s.GetNextPacketSize()? == 0 {
                break;
            }
            let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
            self.s.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
            if self.started && flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0 {
                *drops += 1;
            }
            if n > 0 {
                self.started = true;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                    out.resize(out.len() + n as usize, 0.)
                } else {
                    let v = std::slice::from_raw_parts(p.cast::<f32>(), self.ch * n as usize);
                    for f in v.chunks_exact(self.ch) {
                        out.push(if channel == 0 {
                            f.iter().sum::<f32>() / self.ch as f32
                        } else {
                            f[(channel - 1).min(self.ch - 1)]
                        })
                    }
                }
                self.s.ReleaseBuffer(n)?
            }
        }
        Ok(())
    }
}
impl Render {
    unsafe fn new(e: &IMMDeviceEnumerator, id: &str, low_latency: bool, b: u32) -> Result<Self> {
        let (c, _) = open(e, id, false, low_latency, b)?;
        let s = c.GetService()?;
        let size = c.GetBufferSize()?;
        Ok(Self {
            c,
            s,
            size,
            started: false,
            q: VecDeque::with_capacity(16000),
        })
    }
    unsafe fn pump(&mut self, v: &[Stereo], vol: f32) -> Result<()> {
        if self.q.is_empty() && v.is_empty() {
            return Ok(());
        }
        self.q.extend(v);
        let top = self.size as usize + 960;
        if self.q.len() > top {
            self.q.drain(..self.q.len() - top);
        }
        let n = self
            .size
            .saturating_sub(self.c.GetCurrentPadding()?)
            .min(self.q.len() as u32);
        if n == 0 {
            return Ok(());
        }
        let ptr = self.s.GetBuffer(n)?;
        let buf = std::slice::from_raw_parts_mut(ptr.cast::<f32>(), n as usize * 2);
        for out in buf.chunks_exact_mut(2) {
            let y = self.q.pop_front().unwrap_or_default();
            out[0] = y[0] * vol;
            out[1] = y[1] * vol
        }
        self.s.ReleaseBuffer(n, 0)?;
        if !self.started {
            self.c.Start()?;
            self.started = true
        }
        Ok(())
    }
}
#[derive(serde::Deserialize)]
struct Config {
    transition: String,
    patch: Patch,
    input: String,
    output: String,
    monitor: String,
    listen: bool,
    mute: bool,
    fx: bool,
    volume: f32,
    channel: usize,
    low_latency: bool,
    buffer: u32,
}
pub enum Command {
    Config(Value),
    Sample(Value),
    Record(PathBuf, u16, u32),
    Stop,
    Quit,
}
enum WriteJob {
    Start(PathBuf, u16, u32),
    Write(Vec<Stereo>),
    Stop,
}
#[derive(Clone)]
struct Events(Sender<Value>, usize);
impl Events {
    fn send(&self, event: Value) -> std::result::Result<(), mpsc::SendError<Value>> {
        let wake = matches!(
            event["event"].as_str(),
            Some("channels" | "devices" | "rec" | "lost")
        );
        self.0.send(event)?;
        if wake {
            use windows::Win32::{
                Foundation::{HWND, LPARAM, WPARAM},
                UI::WindowsAndMessaging::{PostMessageW, WM_PAINT},
            };
            unsafe {
                let _ = PostMessageW(HWND(self.1 as _), WM_PAINT, WPARAM(0), LPARAM(0));
            }
        }
        Ok(())
    }
}
pub fn spawn(ui: Sender<Value>, hwnd: usize) -> (Sender<Command>, thread::JoinHandle<()>) {
    let (tx, rx) = mpsc::channel();
    let ui = Events(ui, hwnd);
    let u = ui.clone();
    thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let mut prev = Value::Null;
        loop {
            if let Ok(e) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            {
                let v = json!({"event":"devices","input":list(&e,eCapture).unwrap_or_default(),"output":list(&e,eRender).unwrap_or_default()});
                if prev != v {
                    prev = v.clone();
                    if u.send(v).is_err() {
                        break;
                    }
                }
            }
            thread::sleep(Duration::from_millis(900))
        }
    });
    let join = thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || unsafe {
            if let Err(t) = worker(rx, ui.clone()) {
                let _ = ui.send(json!({"event":"error","text":format!("Audio: {t}")}));
            }
        })
        .unwrap();
    (tx, join)
}
unsafe fn worker(rx: Receiver<Command>, ui: Events) -> Result<()> {
    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let (send, recv) = mpsc::sync_channel(200);
    let file_ui = ui.clone();
    let writer = thread::spawn(move || {
        let mut wave: Option<Wave> = None;
        while let Ok(job) = recv.recv() {
            let res: std::io::Result<()> = match job {
                WriteJob::Start(dir, b, rate) => Wave::create(dir, b, rate).map(|f| {
                    let _ = file_ui.send(json!({"event":"rec","active":true,"path":f.path}));
                    wave = Some(f)
                }),
                WriteJob::Write(d) => wave.as_mut().map(|w| w.write(&d)).unwrap_or(Ok(())),
                WriteJob::Stop => wave
                    .take()
                    .map(|f| {
                        let path = f.path.clone();
                        f.finish().map(|_| {
                            let _ = file_ui.send(json!({"event":"rec","active":false,"path":path}));
                        })
                    })
                    .unwrap_or(Ok(())),
            };
            if let Err(err) = res {
                wave = None;
                let _ = file_ui.send(json!({"event":"rec","active":false,"error":err.to_string()}));
            }
        }
    });
    let mut cfg = Config {
        transition: String::new(),
        input: String::new(),
        output: String::new(),
        monitor: String::new(),
        listen: false,
        mute: false,
        fx: true,
        volume: 0.75,
        channel: 0,
        patch: Patch::default(),
        low_latency: false,
        buffer: 1024,
    };
    let mut engine = Box::new(Engine::new());
    let mut guard = PeakGuard(1.);
    let mut fade = crate::Transition::new();
    let mut drops = 0u64;
    let mut capture: Option<Capture> = None;
    let mut sink: [Option<Render>; 2] = [None, None];
    let mut keys = [String::new(), String::new()];
    let mut rec = false;
    let mut collecting = false;
    let mut clip = Vec::<f32>::new();
    let mut preview: Option<(Render, usize, Option<Box<Engine>>)> = None;
    let mut input = Vec::with_capacity(8192);
    let mut bus = Vec::<Stereo>::with_capacity(8192);
    let mut stats = Vec::<f32>::with_capacity(4800);
    let mut last_sample = Instant::now();
    let mut meter = EbuR128::new(2, 48000, Mode::I | Mode::M).unwrap();
    let (mut last, mut retry) = (Instant::now(), Instant::now());
    let mut busy = 0.;
    let mut peak = 0f32;
    let mut sum = 0f64;
    let mut count = 0;
    let msg = |txt: String| {
        let _ = ui.send(json!({"event":"error","text":txt}));
    };
    let mut vu_in = 0f32;
    let mut vu_out = 0f32;
    let mut last_error = String::new();
    let _ = windows::Win32::Media::timeBeginPeriod(1);
    'main: loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Command::Sample(data) => {
                    preview = None;
                    collecting = false;
                    if data == "clear" {
                        clip.clear()
                    } else if data == "start" && !cfg.mute && !rec {
                        clip.clear();
                        clip.reserve(960000);
                        collecting = true;
                    } else if let Some(from) = data["retry"].as_u64() {
                        if !cfg.mute
                            && !rec
                            && [0, 240000, 720000].contains(&from)
                            && from as usize <= clip.len()
                        {
                            clip.truncate(from as usize);
                            collecting = true;
                        }
                    } else if data.is_object() && !cfg.mute && clip.len() == 960000 {
                        if cfg.monitor.is_empty() || cfg.monitor == cfg.output {
                            msg("Select a separate monitor device.".into());
                            continue;
                        }
                        match Render::new(&e, &cfg.monitor, cfg.low_latency, cfg.buffer) {
                            Ok(out) => {
                                let fx = serde_json::from_value::<Patch>(data["patch"].clone())
                                    .ok()
                                    .map(|p| {
                                        let mut a = Box::new(Engine::new());
                                        a.configure(&p);
                                        a
                                    });
                                preview = Some((out, 240000, fx))
                            }
                            Err(err) => msg(format!("Preview: {err}")),
                        }
                    }
                }
                Command::Config(obj) => match serde_json::from_value::<Config>(obj) {
                    Ok(mut c) => {
                        if c.mute || c.input != cfg.input || c.monitor != cfg.monitor {
                            preview = None;
                            collecting = false;
                            clip.clear();
                        }
                        if c.buffer != 0 {
                            c.buffer = c.buffer.clamp(128, 4096);
                        }
                        if c.input != cfg.input
                            || c.buffer != cfg.buffer
                            || c.low_latency != cfg.low_latency
                        {
                            capture = None;
                            sink = [None, None];
                            retry = Instant::now();
                            if c.input != cfg.input {
                                fade.remaining = 0;
                                engine = Box::new(Engine::new())
                            }
                        }
                        if c.mute != cfg.mute || c.fx != cfg.fx {
                            fade.remaining = 0;
                            engine = Box::new(Engine::new());
                            sink = [None, None];
                            retry = Instant::now()
                        }
                        if cfg.transition != c.transition
                            && !cfg.transition.is_empty()
                            && c.input == cfg.input
                            && c.fx
                            && cfg.fx
                            && !c.mute
                            && !cfg.mute
                        {
                            fade.switch(&mut engine, &cfg.transition, &c.transition, &c.patch);
                        } else {
                            engine.configure(&c.patch);
                        }
                        cfg = c;
                        let (a, b) = crate::paths(&cfg.output, &cfg.monitor, cfg.listen);
                        let ids = [
                            if a { cfg.output.clone() } else { String::new() },
                            if b {
                                cfg.monitor.clone()
                            } else {
                                String::new()
                            },
                        ];
                        for i in 0..2 {
                            if keys[i] != ids[i] {
                                sink[i] = None;
                                retry = Instant::now()
                            }
                        }
                        keys = ids;
                        if cfg.input.is_empty() && rec {
                            rec = false;
                            let _ = send.send(WriteJob::Stop);
                        }
                    }
                    Err(err) => msg(format!("Settings: {err}")),
                },
                Command::Record(dir, b, rate) => {
                    if capture.is_some() && !rec {
                        last_sample = Instant::now();
                        let _ = send.send(WriteJob::Start(dir, b, rate));
                        rec = true
                    } else if capture.is_none() {
                        msg("No microphone available".into())
                    }
                }
                Command::Stop => {
                    rec = false;
                    let _ = send.send(WriteJob::Stop);
                }
                Command::Quit => break 'main,
            }
        }
        if Instant::now() >= retry {
            retry = Instant::now() + Duration::from_millis(1000);
            let mut issues = String::new();
            if capture.is_none() && !cfg.input.is_empty() {
                match Capture::new(&e, &cfg.input, cfg.low_latency, cfg.buffer) {
                    Ok(d) => {
                        let _ = ui.send(json!({"event":"channels","n":d.ch}));
                        last_sample = Instant::now();
                        guard = PeakGuard(1.);
                        fade.remaining = 0;
                        engine = Box::new(Engine::new());
                        engine.configure(&cfg.patch);
                        capture = Some(d)
                    }
                    Err(err) => issues.push_str(&format!("Mic: {err} ")),
                }
            }
            if capture.is_some() {
                for i in 0..2 {
                    if !keys[i].is_empty() && sink[i].is_none() {
                        match Render::new(&e, &keys[i], cfg.low_latency, cfg.buffer) {
                            Ok(d) => sink[i] = Some(d),
                            Err(err) => issues.push_str(&format!("Output: {err} ")),
                        }
                    }
                }
            }
            if last_error != issues {
                if !issues.is_empty() {
                    msg(issues.clone())
                }
                last_error = issues;
            }
        }
        let work = Instant::now();
        input.clear();
        bus.clear();
        if let Some(c) = &mut capture {
            if let Err(err) = c.read(cfg.channel, &mut input, &mut drops) {
                capture = None;
                sink = [None, None];
                collecting = false;
                preview = None;
                clip.clear();
                let _ = ui.send(json!({"event":"lost"}));
                retry = Instant::now();
                msg(format!("Mic: {err}"));
                if rec {
                    rec = false;
                    let _ = send.send(WriteJob::Stop);
                }
                continue;
            }
        }
        if !input.is_empty() {
            last_sample = Instant::now();
        }
        if rec && last_sample.elapsed().as_secs() >= 2 {
            let _ = send.send(WriteJob::Stop);
            rec = false;
            msg("No capture data. Recording stopped.".into());
        }
        if capture.is_some() && last_sample.elapsed() >= Duration::from_secs(2) {
            capture = None;
            sink = [None, None];
            collecting = false;
            preview = None;
            clip.clear();
            let _ = ui.send(json!({"event":"lost"}));
            retry = Instant::now();
            msg("Microphone stalled. Reconnecting…".into());
            continue;
        }
        if collecting {
            clip.extend(input.iter().copied().take(960000 - clip.len()));
            if clip.len() == 960000 {
                collecting = false
            }
        }
        if let Some((out, pos, fx)) = preview.as_mut() {
            let end = (*pos + input.len()).min(clip.len());
            let frames: Vec<_> = clip[*pos..end]
                .iter()
                .map(|x| match fx.as_mut() {
                    Some(engine) => engine.sample(*x),
                    None => [*x, *x],
                })
                .collect();
            *pos = end;
            if out.pump(&frames, cfg.volume.clamp(0., 1.)).is_err()
                || (end == clip.len()
                    && out.q.is_empty()
                    && out.c.GetCurrentPadding().unwrap_or(0) == 0)
            {
                preview = None
            }
        }
        for &x in &input {
            let y = crate::process(&mut engine, x, cfg.fx, cfg.mute);
            let y = if cfg.fx && !cfg.mute {
                guard.apply(fade.mix(x, y))
            } else {
                guard.0 = 1.;
                y
            };
            peak = peak.max(x.abs());
            sum += (x as f64).powi(2);
            count += 1;
            bus.push(y);
            stats.extend_from_slice(&y)
        }
        if rec && !bus.is_empty() && send.try_send(WriteJob::Write(bus.clone())).is_err() {
            msg("Disk too slow. Recording stopped.".into());
            rec = false;
            let _ = send.send(WriteJob::Stop);
        }
        for i in 0..2 {
            if let Some(d) = &mut sink[i] {
                if let Err(err) = d.pump(
                    &bus,
                    if i == 1 || cfg.monitor == cfg.output {
                        cfg.volume.clamp(0., 1.)
                    } else {
                        1.
                    },
                ) {
                    sink[i] = None;
                    msg(format!("Playback: {err}"))
                }
            }
        }
        busy += work.elapsed().as_secs_f32();
        if last.elapsed().as_millis() >= 44 {
            let _ = meter.add_frames_f32(&stats);
            if !METER_PENDING.swap(true, std::sync::atomic::Ordering::Relaxed) {
                let mut wave = vec![];
                let mut max = 0f32;
                for r in stats.chunks(20) {
                    let a = r
                        .iter()
                        .copied()
                        .max_by(|x, y| x.abs().total_cmp(&y.abs()))
                        .unwrap_or_default();
                    wave.push((a * 2048.) as i32);
                    max = max.max(a.abs())
                }
                let rms = (sum / (count.max(1) as f64)).sqrt();
                let rms_out =
                    (stats.iter().map(|x| x * x).sum::<f32>() / stats.len().max(1) as f32).sqrt();
                vu_out += 0.32 * (rms_out - vu_out);
                vu_in += 0.32 * (rms as f32 - vu_in);
                let fft = spectrum(&stats);
                let _=ui.send(json!({"event":"meter","dropouts":drops,"capturing":capture.is_some(),"virtualReady":sink[0].is_some(),"monitorReady":sink[1].is_some(),"protected":guard.0<0.995,"effectsMs":if cfg.fx{engine.latency as f32/48.}else{0.},"frames":clip.len(),"fft":fft,"vu":[db(vu_in)+18.,db(vu_out)+18.],"wave":wave,"raw":peak,"peak":max,"rms":rms,"gr":if cfg.fx&&!cfg.mute{engine.gr}else{0.},"busy":busy/last.elapsed().as_secs_f32()*100.,"lat":(capture.as_ref().and_then(|c|c._c.GetBufferSize().ok()).unwrap_or(cfg.buffer)as usize+sink.iter().flatten().map(|s|s.size as usize+s.q.len()).max().unwrap_or(0)+if cfg.fx{engine.latency}else{0})as f32/48.,"m":meter.loudness_momentary().unwrap_or(-100.).max(-100.),"i":meter.loudness_global().unwrap_or(-100.).max(-100.)}));
            }
            peak = 0.;
            sum = 0.;
            count = 0;
            busy = 0.;
            stats.clear();
            last = Instant::now();
        }
        thread::sleep(Duration::from_millis(if capture.is_some() {
            1
        } else {
            16
        }));
    }
    let _ = send.send(WriteJob::Stop);
    drop(send);
    let _ = writer.join();
    let _ = windows::Win32::Media::timeEndPeriod(1);
    Ok(())
}
