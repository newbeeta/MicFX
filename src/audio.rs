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
        System::Threading::{CreateEventW, WaitForMultipleObjects},
        Foundation::{CloseHandle, HANDLE, WAIT_FAILED},
    },
};

use crate::is_virtual_bus;
use crate::voice_test::{Action, Test};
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
struct WakeEvent(HANDLE);
impl Drop for WakeEvent {
    fn drop(&mut self) {
        unsafe { let _ = CloseHandle(self.0); }
    }
}
struct Capture {
    started: bool,
    _c: IAudioClient,
    s: IAudioCaptureClient,
    ch: usize,
    // Drop the event after both WASAPI interfaces.
    wake: Option<WakeEvent>,
}
struct Render {
    c: IAudioClient,
    s: IAudioRenderClient,
    size: u32,
    started: bool,
    q: VecDeque<Stereo>,
    ahead: usize,
    wake: Option<WakeEvent>,
}
unsafe fn open(
    e: &IMMDeviceEnumerator,
    id: &str,
    input: bool,
    low_latency: bool,
    buffer: u32,
    event: u32,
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
                if let Some(period) = crate::short_period(min, max, step, def, buffer == 128) {
                    if low.InitializeSharedAudioStream(event, period, &fmt, None).is_ok() {
                        return Ok((low.cast()?, channels as usize));
                    }
                    // An endpoint may advertise a minimum it cannot open while
                    // another application is using it. Try the 5 ms tier first.
                    if let Some(next) = crate::short_period(min, max, step, def, false)
                        .filter(|&next| next > period)
                    {
                        if let Ok(retry) = d.Activate::<IAudioClient3>(CLSCTX_ALL, None) {
                            if retry.InitializeSharedAudioStream(event, next, &fmt, None).is_ok() {
                                return Ok((retry.cast()?, channels as usize));
                            }
                        }
                    }
                }
            }
        }
    }
    let flags = event | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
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
        if low_latency {
            if let Ok(handle) = CreateEventW(None, false, false, None) {
                if let Ok(stream) = Self::start(e, id, true, buffer, Some(WakeEvent(handle))) {
                    return Ok(stream);
                }
            }
        }
        // Some drivers only support polling. Retry on a fresh client.
        Self::start(e, id, low_latency, buffer, None)
    }
    unsafe fn start(
        e: &IMMDeviceEnumerator, id: &str, low_latency: bool, buffer: u32, wake: Option<WakeEvent>,
    ) -> Result<Self> {
        let flags = if wake.is_some() { AUDCLNT_STREAMFLAGS_EVENTCALLBACK } else { 0 };
        let (c, ch) = open(e, id, true, low_latency, buffer, flags)?;
        if let Some(event) = &wake {
            c.SetEventHandle(event.0)?;
        }
        let s = c.GetService()?;
        c.Start()?;
        Ok(Self {
            started: false,
            _c: c,
            s,
            ch,
            wake,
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
        if low_latency {
            if let Ok(handle) = CreateEventW(None, false, false, None) {
                if let Ok(stream) = Self::start(e, id, true, b, Some(WakeEvent(handle))) {
                    return Ok(stream);
                }
            }
        }
        Self::start(e, id, low_latency, b, None)
    }
    unsafe fn start(e: &IMMDeviceEnumerator, id: &str, low_latency: bool, b: u32,
                    wake: Option<WakeEvent>) -> Result<Self> {
        let flags = if wake.is_some() { AUDCLNT_STREAMFLAGS_EVENTCALLBACK } else { 0 };
        let (c, _) = open(e, id, false, low_latency, b, flags)?;
        if let Some(event) = &wake { c.SetEventHandle(event.0)?; }
        let s = c.GetService()?;
        let size = c.GetBufferSize()?;
        Ok(Self {
            c,
            s,
            size,
            started: false,
            q: VecDeque::with_capacity(16000),
            ahead: 0,
            wake,
        })
    }
    unsafe fn pump(&mut self, v: &[Stereo], vol: f32) -> Result<()> {
        if self.q.is_empty() && v.is_empty() {
            return Ok(());
        }
        let padding = self.c.GetCurrentPadding()?;
        if !v.is_empty() {
            self.ahead = padding as usize + self.q.len();
        }
        // Preserve bursts across clock boundaries. A stalled device is
        // reopened instead of continually discarding the oldest audio.
        if self.q.len() + v.len() > self.size as usize + 12000 {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_FAIL, "Output stalled. Reconnecting."
            ));
        }
        self.q.extend(v);
        let n = self
            .size
            .saturating_sub(padding)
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
    Voice(Action),
    Config(Value),
    Sample(Value),
    Analyze(std::sync::mpsc::Sender<crate::dsp::calibration::Clip>),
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
                // A transient enumeration error must not erase the current routes.
                let (Ok(input), Ok(output)) = (list(&e,eCapture), list(&e,eRender)) else {
                    thread::sleep(Duration::from_millis(900));
                    continue;
                };
                let v = json!({"event":"devices","input":input,"output":output});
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
    let mut replacement = None;
    let mut clip = crate::dsp::calibration::Clip::default();
    let mut voice = Test::default();
    let mut speaker: Option<Render> = None;
    let mut take = Vec::new();
    let mut preview_guard = PeakGuard(1.);
    let mut preview: Option<(Render, usize, Option<Box<Engine>>)> = None;
    let mut input = Vec::with_capacity(8192);
    let mut bus = Vec::<Stereo>::with_capacity(8192);
    let mut stats = Vec::<f32>::with_capacity(4800);
    let mut last_sample = Instant::now();
    let mut meter = EbuR128::new(2, 48000, Mode::I | Mode::M).unwrap();
    let (mut last, mut retry) = (Instant::now(), Instant::now());
    let mut busy = 0.;
    let mut visual = true;
    let mut batch = 0usize;
    let mut work_ms = 0f32;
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
                Command::Voice(action) => {
                    if matches!(action, Action::Record | Action::Play) &&
                        (rec || collecting || capture.is_none() || cfg.mute || preview.is_some()) {
                        msg("Connect and unmute your mic, then stop other recordings.".into());
                        continue;
                    }
                    if matches!(action, Action::Record | Action::Play) &&
                        (cfg.monitor.is_empty() || cfg.monitor == cfg.output) {
                        msg("Choose a separate Monitor Device in Audio Devices.".into());
                        continue;
                    }
                    voice.action(action);
                    if !voice.playing() { speaker = None; take = Vec::new(); }
                }
                Command::Analyze(tx) => {
                    if !collecting && clip.len() == 960000 && !cfg.mute {
                        let _ = tx.send(clip.clone());
                    }
                }
                Command::Sample(data) => {
                    voice.action(Action::Exit);
                    speaker = None;
                    preview = None;
                    preview_guard = PeakGuard(1.);
                    collecting = false;
                    replacement = None;
                    if data == "clear" {
                        clip = Default::default()
                    } else if data == "start" && !cfg.mute && !rec {
                        clip = Default::default();
                        std::sync::Arc::make_mut(&mut clip).reserve(960000);
                        collecting = true;
                    } else if let Some(from) = data["retry"].as_u64() {
                        if !cfg.mute
                            && !rec
                            && [0, 240000, 720000].contains(&from)
                            && from as usize <= clip.len()
                        {
                            if clip.len() == 960000 {
                                let end = match from { 0 => 240000, 240000 => 720000, _ => 960000 };
                                replacement = Some((from as usize, end));
                            } else {
                                std::sync::Arc::make_mut(&mut clip).truncate(from as usize);
                            }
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
                        if c.mute {
                            voice.pause();
                            speaker = None;
                            take = Vec::new();
                        }
                        if c.input != cfg.input || c.monitor != cfg.monitor || c.monitor == c.output {
                            voice.action(Action::Exit);
                            speaker = None;
                            take = Vec::new();
                        }
                        if c.buffer != cfg.buffer || c.low_latency != cfg.low_latency {
                            speaker = None;
                        }
                        voice.configure(&c.patch);
                        if c.mute || c.input != cfg.input || c.monitor != cfg.monitor {
                            preview = None;
                            collecting = false;
                            replacement = None;
                            clip = Default::default();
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
                    if capture.is_some() && !rec && !voice.active() {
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
                replacement = None;
                preview = None;
                clip = Default::default();
                voice.action(Action::Exit);
                speaker = None;
                take = Vec::new();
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
            batch = input.len();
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
            replacement = None;
            preview = None;
            clip = Default::default();
            voice.action(Action::Exit);
            speaker = None;
            take = Vec::new();
            let _ = ui.send(json!({"event":"lost"}));
            retry = Instant::now();
            msg("Microphone stalled. Reconnecting…".into());
            continue;
        }
        if let Some((cursor, end)) = &mut replacement {
            if crate::dsp::calibration::replace_step(
                std::sync::Arc::make_mut(&mut clip).as_mut_slice(), cursor, *end, &input,
            ) {
                replacement = None;
                collecting = false;
            }
        } else if collecting {
            let left = 960000 - clip.len();
            std::sync::Arc::make_mut(&mut clip).extend(input.iter().copied().take(left));
            if clip.len() == 960000 {
                collecting = false
            }
        }
        if let Some((out, pos, fx)) = preview.as_mut() {
            let end = (*pos + input.len()).min(clip.len());
            let frames: Vec<_> = clip[*pos..end]
                .iter()
                .map(|x| match fx.as_mut() {
                    Some(engine) => preview_guard.apply(engine.sample(*x)),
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
        // Only the physical monitor can receive the preview. The live bus
        // below remains the sole source for the virtual cable and WAV writer.
        let was_playing = voice.playing();
        voice.capture(&input);
        if voice.playing() && speaker.is_none() {
            match Render::new(&e, &cfg.monitor, cfg.low_latency, cfg.buffer) {
                Ok(out) => speaker = Some(out),
                Err(err) => {
                    voice.action(Action::Play);
                    msg(format!("Voice Test: {err}"));
                }
            }
        }
        let mut monitoring_test = false;
        if let Some(out) = &mut speaker {
            monitoring_test = true;
            voice.render(if was_playing { input.len() } else { 0 }, &cfg.patch, &mut take);
            if let Err(err) = out.pump(&take, cfg.volume.clamp(0.,1.)) {
                if voice.playing() { voice.action(Action::Play); }
                speaker = None;
                msg(format!("Voice Test: {err}"));
            } else if !voice.playing() && out.q.is_empty() && out.c.GetCurrentPadding().unwrap_or(0) == 0 {
                speaker = None;
            }
            if visual {
                for frame in &take { stats.extend_from_slice(frame); }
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
            bus.push(y);
            if visual {
                peak = peak.max(x.abs());
                sum += (x as f64).powi(2);
                count += 1;
                if voice.recording() {
                    stats.extend_from_slice(&[x, x]);
                } else if !monitoring_test {
                    stats.extend_from_slice(&y);
                }
            }
        }
        if rec && !bus.is_empty() && send.try_send(WriteJob::Write(bus.clone())).is_err() {
            msg("Disk too slow. Recording stopped.".into());
            rec = false;
            let _ = send.send(WriteJob::Stop);
        }
        for i in 0..2 {
            if let Some(d) = &mut sink[i] {
                if let Err(err) = d.pump(
                    if i == 1 && monitoring_test { &[] } else { &bus },
                    if i == 1 || cfg.monitor == cfg.output {
                        cfg.volume.clamp(0., 1.)
                    } else {
                        1.
                    },
                ) {
                    sink[i] = None;
                    retry = Instant::now();
                    msg(format!("Playback: {err}"))
                }
            }
        }
        if !bus.is_empty() {
            work_ms = work.elapsed().as_secs_f32() * 1000.;
        }
        busy += work.elapsed().as_secs_f32();
        if last.elapsed().as_millis() >= 44 {
            use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{IsIconic, IsWindowVisible}};
            let h = HWND(ui.1 as _);
            visual = crate::render_visuals(IsWindowVisible(h).as_bool(), IsIconic(h).as_bool());
            if voice.visibility(visual, Instant::now()) {
                take = Vec::new();
                let _ = ui.send(json!({"event":"voiceExpired"}));
            }
            if !visual { speaker = None; }
            if visual && !stats.is_empty() { let _ = meter.add_frames_f32(&stats); }
            if visual && (capture.is_none() || !stats.is_empty()) && !METER_PENDING.swap(true, std::sync::atomic::Ordering::Relaxed) {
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
                let delay = if cfg.fx && !cfg.mute { engine.latency } else { 0 };
                let estimate = |ahead| crate::path_ms(batch, delay, ahead) + work_ms;
                let virtual_ms = sink[0].as_ref().map(|out| estimate(out.ahead));
                let monitor_ms = if cfg.listen && cfg.monitor == cfg.output {
                    virtual_ms
                } else { sink[1].as_ref().map(|out| estimate(out.ahead)) };
                let _=ui.send(json!({"event":"meter","voice":if voice.active(){voice.status()}else{Value::Null},"virtualMs":virtual_ms,"monitorMs":monitor_ms,"dropouts":drops,"capturing":capture.is_some(),"virtualReady":sink[0].is_some(),"monitorReady":sink[1].is_some(),"protected":guard.0<0.995,"effectsMs":delay as f32/48.,"frames":replacement.map_or(clip.len(), |(cursor, _)| cursor),"fft":fft,"vu":[db(vu_in)+18.,db(vu_out)+18.],"wave":wave,"raw":peak,"peak":max,"rms":rms,"gr":if cfg.fx&&!cfg.mute{engine.gr}else{0.},"busy":busy/last.elapsed().as_secs_f32()*100.,"lat":virtual_ms.or(monitor_ms).unwrap_or_else(|| estimate(0)),"m":meter.loudness_momentary().unwrap_or(-100.).max(-100.),"i":meter.loudness_global().unwrap_or(-100.).max(-100.)}));
            }
            peak = 0.;
            sum = 0.;
            count = 0;
            busy = 0.;
            stats.clear();
            last = Instant::now();
        }
        // Wake immediately on captured audio. Bound the wait so a different
        // output clock and UI commands continue to be serviced during stalls.
        if let Some(stream) = &mut capture {
            if let Some(event) = &stream.wake {
                // Render readiness matters only while audio is waiting. Keep
                // the polling fallback for endpoints without notifications.
                let mut handles = [event.0; 3];
                let mut used = 1;
                let mut timeout = 3;
                for out in sink.iter().flatten().filter(|out| !out.q.is_empty()) {
                    if let Some(render) = &out.wake {
                        handles[used] = render.0;
                        used += 1;
                    }
                    timeout = 1;
                }
                if WaitForMultipleObjects(&handles[..used], false, timeout) == WAIT_FAILED {
                    thread::sleep(Duration::from_millis(1));
                }
            } else {
                thread::sleep(Duration::from_millis(1));
            }
        } else {
            thread::sleep(Duration::from_millis(16));
        }
    }
    let _ = send.send(WriteJob::Stop);
    drop(send);
    let _ = writer.join();
    let _ = windows::Win32::Media::timeEndPeriod(1);
    Ok(())
}
