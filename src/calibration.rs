//! Offline analysis of the same raw 48 kHz clip used for A/B playback.
use super::{db, Bq, Engine, Patch};
use crate::model::{data, num, patch};
use serde_json::{json, Value};

pub type Clip = std::sync::Arc<Vec<f32>>;
pub type Analysis = Result<Value, Issue>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Issue {
    pub start: usize,
    pub title: &'static str,
    pub hint: &'static str,
}
impl Issue {
    pub const INTERRUPTED: Self = Self::new(0, "Calibration interrupted", "Check your microphone and try again.");
    const fn new(start: usize, title: &'static str, hint: &'static str) -> Self {
        Self { start, title, hint }
    }
}

// Replace only the failed interval in a complete recording. Keep subsequent
// steps intact and report the write position to the UI until the retry ends.
pub fn replace_step(clip: &mut [f32], cursor: &mut usize, end: usize, input: &[f32]) -> bool {
    let count = input.len().min(end - *cursor);
    clip[*cursor..*cursor + count].copy_from_slice(&input[..count]);
    *cursor += count;
    *cursor == end
}

const BLOCK: usize = 2400;
const BANDS: [f32; 7] = [70., 160., 320., 750., 1600., 3200., 6700.];

fn quantile(mut x: Vec<f32>, q: f32) -> f32 {
    x.sort_unstable_by(f32::total_cmp);
    x[((x.len() - 1) as f32 * q) as usize]
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt()
}

// Cascaded bandpasses reduce leakage from adjacent octaves. Subtract
// room energy per band and never try to restore a missing frequency.
fn spectrum(samples: &[f32], frame_levels: &[f32], gate: f32) -> [f32; 7] {
    BANDS.map(|hz| {
        let mut a = Bq::default();
        a.set(3, hz, 1.05, 0.);
        let mut b = a;
        let mut room = Vec::new();
        let mut speech = Vec::new();
        for (i, block) in samples[..300 * BLOCK].chunks_exact(BLOCK).enumerate() {
            let mut power = 0.;
            for &x in block {
                let y = b.tick(a.tick(x));
                power += y * y;
            }
            power /= BLOCK as f32;
            if (5..93).contains(&i) {
                room.push(power)
            }
            if (106..296).contains(&i) && frame_levels[i] > gate {
                speech.push(power)
            }
        }
        let noise = quantile(room, 0.75);
        let cap = quantile(speech.clone(), 0.95);
        let p = speech.iter().map(|x| x.min(cap)).sum::<f32>() / speech.len() as f32;
        db((p - noise).max(0.).sqrt())
    })
}
fn half(x: f32) -> f32 {
    (x * 2.).round() * 0.5
}
// Compare bursts against each band's usual speech level. Steady fan hiss
// should not trigger aggressive de-essing. Work only on the analysis thread.
fn sibilance(samples: &[f32], levels: &[f32], gate: f32, gain: f32) -> (i32, f32, i32) {
    let mut best = (6500, -24., 0);
    let mut score = 0.;
    for hz in [5000, 6500, 8000] {
        let mut filter = Bq::default();
        filter.set(3, hz as f32, 2., 0.);
        let mut energy = Vec::new();
        let mut share = Vec::new();
        for (i, frame) in samples.chunks_exact(BLOCK).enumerate().take(296).skip(106) {
            let power = frame.iter().map(|&x| filter.tick(x).powi(2)).sum::<f32>();
            if levels[i] > gate {
                let band = db((power / BLOCK as f32).sqrt());
                energy.push(band);
                share.push(band - levels[i]);
            }
        }
        let burst = quantile(share.clone(), 0.94);
        let contrast = burst - quantile(share, 0.5);
        let strength = (burst + 14.).min(contrast - 3.);
        if strength > score {
            score = strength;
            best = (hz, half((quantile(energy, 0.94) + gain - 3.).clamp(-45., -18.)),
                    (2. + strength * 0.45).round().min(6.) as i32);
        }
    }
    best
}

fn compression(profile: usize, spread: f32, crest: f32) -> (f32, i32, i32) {
    let ratio = (1.6 + (spread - 5.).max(0.) * 0.11 + (crest - 14.).max(0.) * 0.06)
        .min(if profile == 4 { 2.2 } else { 3.8 });
    ((ratio * 10.).round() / 10., if crest > 16. { 6 } else { 12 },
     if spread > 13. { 170 } else { 115 })
}

fn shape(profile: usize, band: [f32; 7]) -> [f32; 15] {
    let [_, bass, mud, mid, upper, focus, hiss] = band;
    let reference = (mid + upper) * 0.5;
    // Small, broad corrections. Do not flatten natural vocal formants.
    let adjust = |level: f32, target: f32| {
        let delta = target - (level - reference);
        if delta > 0. && level < reference - 22. {
            0.
        } else {
            (delta * 0.24).clamp(-2.5, 1.5)
        }
    };
    // Do not boost missing bass or add warmth to an already boomy mic.
    let warmth = ((reference + 7. - bass) / 6.).clamp(0., 1.);
    let body = if bass < reference - 22. { 0. } else {
        adjust(bass, 4.) + warmth * [0., 1., 0.5, 0., 0.5, 0.][profile]
    };
    let boxy = adjust(mud, 3.).min(0.) - 0.5;
    let focus_bias = ((reference - focus) / 5.).clamp(0., 1.);
    let presence = if focus < reference - 22. { 0. } else {
        adjust(focus, -5.) + focus_bias * [0.5, 1., 1., 1., 0.5, 1.5][profile]
    };
    let air = adjust(hiss, -12.).clamp(-2., 0.5);
    [
        -1.,
        body * 0.55,
        body,
        body * 0.55 + boxy * 0.25,
        boxy * 0.7,
        boxy,
        boxy * 0.55,
        0.,
        0.,
        presence * 0.55,
        presence,
        presence * 0.5 + air * 0.25,
        air,
        air * 0.5,
        0.,
    ]
    .map(|v| half(v.clamp(-3., 2.5)))
}

pub fn calibrate(samples: &[f32], profile: usize, ultra: bool) -> Analysis {
    if samples.len() != 400 * BLOCK || profile >= 6 || samples.iter().any(|x| !x.is_finite()) {
        return Err(Issue::INTERRUPTED);
    }
    let peak = samples[100 * BLOCK..]
        .iter()
        .map(|v| v.abs())
        .fold(0., f32::max);
    if let Some(pos) = samples.iter().position(|x| x.abs() >= 0.997) {
        let start = if pos < 100 * BLOCK { 0 } else if pos < 300 * BLOCK { 5 } else { 15 };
        return Err(Issue::new(start, "Your microphone clipped", "Lower the input level and try again."));
    }
    let levels: Vec<_> = samples.chunks_exact(BLOCK).map(|b| db(rms(b))).collect();
    let room = quantile(levels[5..93].to_vec(), 0.75);
    let gate = (room + 8.).max(-60.);
    let normal: Vec<_> = levels[106..296]
        .iter()
        .copied()
        .filter(|v| *v > gate)
        .collect();
    if normal.len() < 32 {
        let strongest = levels[106..296].iter().copied().fold(-120., f32::max);
        return Err(if strongest < -70. {
            Issue::new(5, "No voice detected", "Check your mic and read the line again.")
        } else if room > -45. && strongest < room + 11. {
            Issue::new(0, "Background noise is too loud", "Reduce nearby noise and repeat Room Noise.")
        } else if strongest < -49. {
            Issue::new(5, "Your voice is too quiet", "Move closer to the mic and try again.")
        } else {
            Issue::new(5, "Not enough clear speech", "Read the full line at a steady volume.")
        });
    }
    let spread = quantile(normal.clone(), 0.90) - quantile(normal.clone(), 0.20);
    let talk = quantile(normal, 0.70);
    if talk - room < 11. || talk < -49. {
        return Err(if talk < -49. {
            Issue::new(5, "Your voice is too quiet", "Move closer to the mic and try again.")
        } else {
            Issue::new(5, "Your voice is hard to hear", "Move closer to the mic or reduce nearby noise.")
        });
    }
    if levels[304..]
        .iter()
        .filter(|&&v| v > gate.max(talk - 7.))
        .count()
        < 8
    {
        return Err(Issue::new(15, "Loud Voice was too quiet", "Read the line a little louder without shouting."));
    }
    let bands = spectrum(samples, &levels, gate);
    if bands[2..6].iter().copied().fold(-120., f32::max) < talk - 27. {
        return Err(Issue::new(5, "Speech sounds unclear", "Check your mic and read the line again."));
    }
    let d = data();
    let mut f = d["presets"][[0usize, 1, 16, 2, 8, 19][profile]].clone();
    // Use one tonal curve instead of stacking preset EQ, presence,
    // bass, saturation and room effects on the same recording.
    for (key, value) in f["on"].as_object_mut().unwrap() {
        *value = json!(matches!(key.as_str(), "10" | "11" | "13" | "20" | "21"));
    }
    f["types"]["11"] = json!(0);
    crate::model::set_noise(&mut f, 0);
    let gain = half((-20. - talk).min(-3. - db(peak)).clamp(-18., 18.));
    let cut = [65, 65, 75, 75, 60, 80][profile] + if bands[0] > bands[1] + 3. { 20 } else { 0 };
    f["b"] = json!([gain, 0, cut, 0, 0, 0]);
    f["eq"] = json!(0);
    let curve = shape(profile, bands);
    f["bands"][0] = json!(curve);
    // Carry the same correction into Graphic and approximate it in Parametric.
    let interp = |hz: f32| {
        let freq = &d["freq"][0];
        for i in 1..15 {
            let (lo, hi) = (num(&freq[i - 1]), num(&freq[i]));
            if hz <= hi {
                let k = ((hz / lo).ln() / (hi / lo).ln()).clamp(0., 1.);
                return half(curve[i - 1] + k * (curve[i] - curve[i - 1]));
            }
        }
        curve[14]
    };
    for (v, hz) in f["bands"][1]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(d["freq"][1].as_array().unwrap())
    {
        *v = json!(interp(num(hz)))
    }
    for v in f["bands"][2].as_array_mut().unwrap() {
        v[1] = json!(interp(num(&v[0])))
    }
    let loud = talk + gain;
    let (ratio, attack, release) = compression(profile, spread, db(peak) - talk);
    let (hz, threshold, reduction) = sibilance(samples, &levels, gate, gain);
    f["on"]["21"] = json!(reduction > 0);
    let p = &mut f["params"];
    p[0] = json!([
        half((loud - 2.).clamp(-42., -12.)),
        ratio,
        attack,
        release,
        6,
        3,
        100
    ]);
    p[1] = json!([
        half((room + gain + 5.).min(loud - 10.).clamp(-68., -30.)),
        2,
        140,
        200,
        12
    ]);
    p[5][0] = json!(-1);
    p[5][1] = json!(0);
    p[6][0] = json!(((45. - (talk - room)) * 1.3).round().clamp(0., 45.));
    p[8] = json!([hz, threshold, reduction, 3, 90]);
    // Measure the actual processed voice and loud passages before choosing
    // output trim. The limiter remains last in the live chain.
    let mut settings: Patch = serde_json::from_value(patch(&d, &f, [false; 6]))
        .map_err(|_| Issue::INTERRUPTED)?;
    settings.ultra = ultra;
    let mut engine = Box::new(Engine::new());
    engine.configure(&settings);
    let mut processed = Vec::new();
    let mut top = 0f32;
    for (i, block) in samples.chunks_exact(BLOCK).enumerate() {
        let mut sum = 0.;
        for &x in block {
            let y = engine.sample(x)[0];
            if i >= 100 {
                top = top.max(y.abs())
            }
            sum += y * y;
        }
        if (106..296).contains(&i) && levels[i] > gate {
            processed.push(db((sum / BLOCK as f32).sqrt()))
        }
    }
    // Keep two dB of headroom on measured peaks. Limit extra makeup
    // in noisy rooms and avoid driving the gate with boosted room noise.
    let target = if profile == 4 { -22. } else { -20. };
    let trim = (target - quantile(processed, 0.70))
        .min(-2. - db(top))
        .min((-42. - room - gain).max(0.));
    f["b"][1] = json!((trim.clamp(-6., 12.) * 2.).floor() * 0.5);
    Ok(f)
}
#[cfg(test)]
pub fn test_clip() -> Vec<f32> {
    (0..400 * BLOCK)
        .map(|i| {
            let p = i as f32 * std::f32::consts::TAU / 48000.;
            if i < 100 * BLOCK {
                return 0.0005 * (400. * p).sin();
            }
            let level = if i < 300 * BLOCK { 0.074 } else { 0.17 };
            level * ((160. * p).sin() + 0.45 * (800. * p).sin() + 0.19 * (3200. * p).sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_retries() {
        let mut x = test_clip();
        x[303 * BLOCK] = 1.;
        assert!(calibrate(&x, 0, false).unwrap_err().title.contains("clipped"));
        x[300 * BLOCK..].fill(0.);
        assert!(calibrate(&x, 0, false).unwrap_err().title.contains("Loud Voice"));
        x.fill(0.);
        assert!(calibrate(&x, 1, false).is_err());
        assert!(calibrate(&x[..100], 1, false).is_err());
    }
    #[test]
    fn isolated_retry() {
        let mut x = test_clip();
        let original = x.clone();
        x[100*BLOCK..300*BLOCK].fill(0.);
        let issue = calibrate(&x, 0, false).unwrap_err();
        assert_eq!((issue.start,issue.title), (5,"No voice detected"));
        let mut cursor = issue.start * 48000;
        let end = 300*BLOCK;
        assert!(!replace_step(&mut x,&mut cursor,end,&original[100*BLOCK..end-2]));
        assert!(replace_step(&mut x,&mut cursor,end,&[original[end-2],original[end-1],1.]));
        assert_eq!(x,original);
        x[0]=1.;
        assert_eq!(calibrate(&x,0,false).unwrap_err().start,0);
        x[0]=0.;
        x[200*BLOCK]=1.;
        assert_eq!(calibrate(&x,0,false).unwrap_err().start,5);
    }
    #[test]
    fn transient_sibilance_and_dynamics() {
        let mut x = test_clip();
        let analyze = |x: &[f32]| {
            let levels: Vec<_> = x.chunks_exact(BLOCK).map(|b| db(rms(b))).collect();
            sibilance(x, &levels, -50., 0.)
        };
        assert_eq!(analyze(&x).2, 0);
        for i in (110..290).step_by(8) {
            for j in 0..BLOCK {
                x[i * BLOCK + j] += 0.11 * (j as f32 * std::f32::consts::TAU * 8000. / 48000.).sin();
            }
        }
        let (hz, _, reduction) = analyze(&x);
        assert_eq!(hz, 8000);
        assert!((2..=6).contains(&reduction));
        assert!(compression(0, 16., 18.).0 > compression(0, 6., 10.).0);
        assert!(compression(4, 24., 21.).0 <= 2.2);
    }
    #[test]
    fn directional_eq() {
        let dark = shape(1, [-46., -16., -13., -25., -26., -39., -42.]);
        let bright = shape(1, [-46., -32., -27., -25., -26., -19., -21.]);
        assert!(
            dark[2] < bright[2]
                && dark[5] < bright[5]
                && dark[10] > bright[10]
                && dark[12] > bright[12]
        );
        assert!(dark.iter().chain(&bright).all(|v| v.abs() <= 3.));
    }
    #[test]
    fn profiles_and_headroom() {
        let d = data();
        let x = test_clip();
        for j in 0..6 {
            let f = calibrate(&x, j, j % 2 == 1).unwrap();
            assert!(crate::model::valid(&d, &f));
            assert_eq!(f["types"]["11"], 0);
            let mut p: Patch = serde_json::from_value(patch(&d, &f, [false; 6])).unwrap();
            p.ultra = j % 2 == 1;
            let mut engine = Engine::new();
            engine.configure(&p);
            let peak = x
                .iter()
                .map(|&v| engine.sample(v)[0].abs())
                .fold(0., f32::max);
            assert!(peak > 0.05 && peak <= 0.9, "profile {j} peak {peak}");
        }
    }

    #[test]
    fn adapts_to_the_recorded_signal() {
        let mut x = test_clip();
        let a = calibrate(&x, 1, false).unwrap();
        for (i, v) in x.iter_mut().enumerate().skip(100 * BLOCK) {
            *v += 0.12 * (i as f32 * std::f32::consts::TAU * 320. / 48000.).sin();
        }
        let b = calibrate(&x, 1, false).unwrap();
        assert!(num(&b["bands"][0][5]) < num(&a["bands"][0][5]));
        assert_ne!(a["bands"][1], b["bands"][1]);
        assert_ne!(a["bands"][2], b["bands"][2]);
    }
}
