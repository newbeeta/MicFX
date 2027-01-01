#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(any(windows,test))] mod voice_test;
#[cfg(any(windows,test))] mod updates;
#[cfg(any(windows,test))] mod skin;
#[cfg(any(windows,test))] mod tips;
mod model;
#[cfg(windows)]
mod audio;
mod dsp;
#[cfg(any(windows,test))]
mod shell;
mod wav;
#[cfg(test)]
use dsp::Patch;
use dsp::{Engine, Stereo};
fn process(eng: &mut Engine, x: f32, fx: bool, mute: bool) -> Stereo {
    let x = if x.is_finite() { x } else { 0. };
    if mute {
        [0.; 2]
    } else if !fx {
        [x, x]
    } else {
        eng.sample(x)
    }
}
// Only offer known virtual routing drivers, never arbitrary playback devices.
fn is_virtual_bus(adapter: &str, endpoint: &str) -> bool {
    let name = format!("{adapter} {endpoint}").to_ascii_lowercase();
    (name.contains("vb-audio") && (name.contains("voicemeeter")
        || name.contains("voice meeter") || name.contains("vb-audio cable ")
        || name.contains("hi-fi cable")))
        || name.contains("virtual audio cable")
}

#[test]
fn recognized_virtual_buses() {
    assert!(is_virtual_bus("VB-Audio VoiceMeeter VAIO", "Voicemeeter Input"));
    assert!(is_virtual_bus("", "Line 1 (Virtual Audio Cable)"));
    assert!(!is_virtual_bus("Bluetooth", "Speakers (LG-PL5)"));
    assert!(!is_virtual_bus("FxSound Audio Enhancer", "FxSound Speakers"));
    assert!(!is_virtual_bus("Realtek", "CABLE Input"));
}

fn paths(out: &str, mon: &str, listen: bool) -> (bool, bool) {
    (
        !out.is_empty() && (out != mon || listen),
        listen && !mon.is_empty() && mon != out,
    )
}
#[cfg(windows)]
fn main() {
    shell::run()
}
#[cfg(not(windows))]
fn main() {
    println!("MicFX needs Windows 10/11 x64. Run cargo test to check the audio engine.")
}
#[cfg(test)]
mod tests {
    use super::*;
    fn patch() -> Patch {
        Patch {
            b: [0.; 6],
            wet: 22.,
            ..Default::default()
        }
    }
    #[test]
    fn bypass_is_bit_exact() {
        let mut e = Engine::new();
        for i in -100..100 {
            let x = i as f32 / 100.;
            assert_eq!(process(&mut e, x, false, false), [x; 2])
        }
    }
    #[test]
    fn muted_raw_and_fx() {
        let mut e = Engine::new();
        for on in [true, false] {
            assert_eq!(process(&mut e, 0.95, on, true), [0.; 2])
        }
    }
    #[test]
    fn no_duplicate() {
        assert_eq!(paths("a", "a", false), (false, false));
        assert_eq!(paths("a", "a", true), (true, false))
    }
    #[test]
    fn separate_routes() {
        assert_eq!(paths("cable", "usb", false), (true, false));
        assert_eq!(paths("cable", "usb", true), (true, true))
    }
    #[test]
    fn limiter() {
        let mut p = patch();
        p.active.insert("limit".into(), vec![-3., 6., 3., 100.]);
        let mut e = Engine::new();
        e.configure(&p);
        let mut peak = 0f32;
        for i in 0..4800 {
            peak = peak.max(e.sample(if i % 3 == 0 { 2. } else { -0.1 })[0].abs())
        }
        assert!(peak > 0.2 && peak < 0.709)
    }
    #[test]
    fn gate() {
        let mut p = patch();
        p.active.insert("gate".into(), vec![-40., 2., 5., 10., 50.]);
        let mut e = Engine::new();
        e.configure(&p);
        for _ in 0..4800 {
            e.sample(0.0001);
        }
        assert!(e.sample(0.0001)[0] < 1e-6);
        for _ in 0..2400 {
            e.sample(0.5);
        }
        assert!(e.sample(0.5)[0] > 0.49)
    }
    #[test]
    fn comp() {
        let mut p = patch();
        p.active
            .insert("comp".into(), vec![-20., 4., 1., 100., 0., 0., 100.]);
        let mut e = Engine::new();
        e.configure(&p);
        for _ in 0..3000 {
            e.sample(1.);
        }
        assert!((e.sample(1.)[0] - 0.178).abs() < 0.002)
    }
    #[test]
    fn eq() {
        let mut p = patch();
        p.bands.push([1000., 6., 1.]);
        let mut e = Engine::new();
        e.configure(&p);
        let mut peak = 0f32;
        for i in 0..4800 {
            peak = peak.max(e.sample((i as f32 * std::f32::consts::TAU / 48.).sin())[0].abs())
        }
        assert!((peak - 2.).abs() < 0.03)
    }
    #[test]
    fn recording() {
        for b in [16, 24, 32] {
            let mut w = wav::Wave::create(std::env::temp_dir(), b,48000).unwrap();
            w.write(&[[0.5, -0.5]; 480]).unwrap();
            let path = w.path.clone();
            w.finish().unwrap();
            let data = std::fs::read(&path).unwrap();
            assert_eq!(data.len(), 44 + 480 * b as usize / 4);
            assert_eq!(&data[..4], b"RIFF");
            assert_eq!(&data[24..28], &48000u32.to_le_bytes());
            std::fs::remove_file(path).unwrap()
        }
    }
    #[test]
    fn parallel_echo() {
        let mut p = patch();
        p.active
            .insert("delay".into(), vec![10., 20., 0., 100., 50., 0.]);
        let mut e = Engine::new();
        e.configure(&p);
        e.sample(1.);
        for i in 1..1050 {
            let y = e.sample(0.);
            if i == 480 {
                assert!(y[0] > 0.1 && y[1] == 0.)
            }
            if i == 960 {
                assert!(y[1] > 0.1 && y[0] == 0.)
            }
        }
    }
    #[test]
    fn rnnoise() {
        let mut p = patch();
        p.active.insert("ai".into(), vec![60., 22., 80.]);
        let mut e = Engine::new();
        e.configure(&p);
        for i in 0..9600 {
            assert!(e.sample((i as f32 * 0.02).sin() * 0.3)[0].is_finite())
        }
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    #[test]
    fn live_ui_presets() {
        let patches: Vec<Patch> = serde_json::from_str(include_str!("../qa/patches.json")).unwrap();
        assert!(patches.len() >= 24);
        let mut e = Engine::new();
        for (i, p) in patches.iter().enumerate() {
            e.configure(p);
            let mut peak = 0f32;
            for n in 0..9600 {
                let samp = (n as f32 * 0.034).sin() * 0.19 + (n as f32 * 0.11).cos() * 0.11;
                let bus = process(&mut e, samp, true, false);
                for x in bus {
                    assert!(x.is_finite(), "patch {i}");
                    peak = peak.max(x.abs())
                }
            }
            assert!(peak > 0.0001 && peak < 4., "patch {i}, peak={peak}");
        }
    }
    #[test]
    fn bin_detection() {
        let a: Vec<_> = (0..2048)
            .flat_map(|i| [(i as f32 * std::f32::consts::TAU * 1000. / 48000.).sin(); 2])
            .collect();
        let sp = dsp::spectrum(&a);
        let k = sp.iter().enumerate().max_by_key(|(_, v)| **v).unwrap().0;
        assert!((53..=55).contains(&k))
    }
    #[test]
    fn power_mid_recording() {
        let mut engine = Engine::new();
        let mut p = Patch::default();
        p.b[1] = -6.;
        engine.configure(&p);
        let mut data = vec![];
        for i in 0..4800 {
            data.push(process(&mut engine, 0.5, i < 1600, i >= 3200))
        }
        let mut w = wav::Wave::create(std::env::temp_dir(), 32,48000).unwrap();
        let path = w.path.clone();
        w.write(&data).unwrap();
        w.finish().unwrap();
        let b = std::fs::read(&path).unwrap();
        let sample = |n: usize| f32::from_le_bytes(b[44 + n * 8..48 + n * 8].try_into().unwrap());
        assert!((sample(100) - 0.25059).abs() < 0.001);
        assert_eq!(sample(2000), 0.5);
        assert_eq!(sample(3500), 0.);
        std::fs::remove_file(path).unwrap();
    }
}

// Run both processing paths for 30 ms. A rapid reversal continues from
// the current mix instead of jumping back to either end of the fade.
const FADE_FRAMES: usize = 1440;
struct Transition {
    previous: Box<Engine>,
    remaining: usize,
    warmup: usize,
    old_key: String,
}
impl Transition {
    fn new() -> Self {
        Self {
            previous: Box::new(Engine::new()),
            remaining: 0,
            warmup: 0,
            old_key: String::new(),
        }
    }
    fn switch(&mut self, engine: &mut Box<Engine>, from: &str, to: &str, patch: &dsp::Patch) {
        if self.remaining > 0 && self.old_key == to {
            std::mem::swap(engine, &mut self.previous);
            self.warmup = 0;
            self.remaining = FADE_FRAMES - self.remaining;
            engine.configure(patch);
        } else {
            self.previous = std::mem::replace(engine, Box::new(Engine::new()));
            engine.configure(patch);
            self.remaining = FADE_FRAMES;
            // Keep playing the old path until the new processor has output.
            self.warmup = engine.latency;
        }
        self.old_key = from.to_string();
    }
    fn mix(&mut self, x: f32, mut y: Stereo) -> Stereo {
        if self.remaining != 0 {
            let a = self.remaining as f32 / FADE_FRAMES as f32;
            let prev = process(&mut self.previous, x, true, false);
            if self.warmup > 0 {
                self.warmup -= 1;
                return prev;
            }
            for i in 0..2 {
                y[i] += (prev[i] - y[i]) * a;
            }
            self.remaining -= 1
        }
        y
    }
}
#[test]
fn tab_transition() {
    let mut t = Transition::new();
    let mut e = Box::new(Engine::new());
    let mut p = Patch::default();
    e.configure(&p);
    p.b[1] = -6.;
    t.switch(&mut e, "a", "b", &p);
    let mut last = 0.5;
    for _ in 0..720 {
        let y = t.mix(0.5, e.sample(0.5))[0];
        assert!((last - y).abs() < 0.001);
        last = y
    }
    t.switch(&mut e, "b", "a", &Patch::default());
    for _ in 0..720 {
        let y = t.mix(0.5, e.sample(0.5))[0];
        assert!((last - y).abs() < 0.001);
        last = y
    }
    assert_eq!(t.remaining, 0);
    assert!((last - 0.5).abs() < 0.001);
    t.switch(&mut e, "a", "b", &p);
    for _ in 0..1440 {
        last = t.mix(0.5, e.sample(0.5))[0]
    }
    assert_eq!(t.remaining, 0);
    assert!((last - 0.25059).abs() < 0.001);
}

#[test]
fn filter_response() {
    let measure = |kind, hz: f32| {
        let mut e = Engine::new();
        let mut p = Patch::default();
        p.bands.push([1000., 6., 0.707]);
        p.filters.push(kind);
        e.configure(&p);
        let mut energy = 0.;
        for i in 0..12000 {
            let x = 0.02 * (std::f32::consts::TAU * hz * i as f32 / 48000.).sin();
            let y = e.sample(x)[0];
            if i >= 6000 {
                energy += y * y
            }
        }
        energy
    };
    assert!(measure(0, 1000.) > measure(0, 100.) * 2.);
    assert!(measure(1, 100.) < measure(1, 8000.) * 0.01);
    assert!(measure(2, 8000.) < measure(2, 100.) * 0.01);
    assert!(measure(4, 1000.) < measure(4, 100.) * 0.01);
    assert!(measure(5, 100.) > measure(5, 8000.) * 2.);
    assert!(measure(6, 8000.) > measure(6, 100.) * 2.);
}

// Shared-mode periods are expressed in frames of the requested 48 kHz stream.
#[cfg(any(windows, test))]
fn short_period(min: u32, max: u32, step: u32, default: u32, ultra: bool) -> Option<u32> {
    let ceiling = max.min(default);
    if min == 0 || step == 0 || min > ceiling { return None; }
    let target = if ultra { min } else { 240.max(min) };
    let frames = target.div_ceil(step).checked_mul(step)?.min(ceiling / step * step);
    (frames >= min).then_some(frames)
}

#[test]
fn supported_periods() {
    assert_eq!(short_period(96, 960, 48, 480, true), Some(96));
    assert_eq!(short_period(96, 960, 48, 480, false), Some(240));
    assert_eq!(short_period(128, 512, 64, 192, false), Some(192));
    assert_eq!(short_period(240, 960, 0, 480, true), None);
    assert_eq!(short_period(480, 960, 48, 240, true), None);
}

// Estimate time through MicFX using the current capture batch and the
// frames already waiting ahead of it. Never count free endpoint capacity.
#[cfg(any(windows, test))]
fn path_ms(batch: usize, effects: usize, ahead: usize) -> f32 {
    (batch + effects + ahead) as f32 / 48.
}

#[test]
fn latency_keeps_routes_separate() {
    assert_eq!(path_ms(144, 0, 96), 5.);
    assert_eq!(path_ms(144, 960, 480), 33.);
    assert_eq!(path_ms(480, 0, 0), 10.);
}

#[test]
fn transition_warms_up_before_fade() {
    let mut t = Transition::new();
    let mut e = Box::new(Engine::new());
    e.configure(&Patch::default());
    let mut p = Patch::default();
    p.active.insert("limit".into(), vec![-1.,0.,3.,120.]);
    t.switch(&mut e, "dry", "limited", &p);
    assert!(e.latency > 0);
    for _ in 0..(e.latency + FADE_FRAMES) {
        let y = t.mix(0.1, e.sample(0.1));
        assert!((y[0] - 0.1).abs() < 0.002);
    }
    assert_eq!(t.remaining, 0);
}

#[cfg(any(windows, test))]
fn render_visuals(visible: bool, minimized: bool) -> bool {
    visible && !minimized
}

#[test]
fn visual_policy() {
    for _ in 0..100 {
        assert!(render_visuals(true, false));
        assert!(!render_visuals(true, true));
        assert!(!render_visuals(false, false));
        assert!(!render_visuals(false, true));
    }
}
