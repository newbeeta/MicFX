//! Streaming voice processor. Fixed internal clock, one mono capture and a stereo bus.
#[cfg(any(windows,test))]
#[path = "calibration.rs"]
pub mod calibration;
#[path = "gaming.rs"]
mod gaming;
#[path = "adaptive.rs"]
mod adaptive;
use serde::Deserialize;
use std::{collections::HashMap, f32::consts::TAU};
pub const RATE: f32 = 48000.;
pub type Stereo = [f32; 2];
#[derive(Clone, Default, Deserialize, Debug)]
#[serde(default)]
pub struct Patch {
    pub gaming: bool,
    pub adaptive: bool,
    pub auto_gain: bool,
    pub ultra: bool,
    pub b: [f32; 6],
    pub filters: Vec<u8>,
    pub bands: Vec<[f32; 3]>,
    pub active: HashMap<String, Vec<f32>>,
    pub wet: f32,
}
#[inline]
fn gain(v: f32) -> f32 {
    10f32.powf(v / 20.)
}
pub fn db(x: f32) -> f32 {
    20. * x.max(1e-6).log10()
}
fn pole(ms: f32) -> f32 {
    1. - (-1. / (48. * ms.max(0.01))).exp()
}
fn follow(e: &mut f32, x: f32, a: f32, r: f32) -> f32 {
    *e += (x - *e) * if x > *e { a } else { r };
    *e
}
#[derive(Default, Clone, Copy)]
struct Bq {
    c: [f32; 5],
    a: f32,
    b: f32,
}
impl Bq {
    fn set(&mut self, kind: u8, h: f32, q: f32, g: f32) {
        let (si, co) = (TAU * h.clamp(16., 21000.) / RATE).sin_cos();
        let l = si / (2. * q.clamp(0.1, 40.));
        let a = gain(g.clamp(-30., 30.) * 0.5);
        let (x, y, z, k, u, v) = match kind {
            1 => (
                (1. + co) * 0.5,
                -1. - co,
                (1. + co) * 0.5,
                1. + l,
                -2. * co,
                1. - l,
            ),
            2 => (
                (1. - co) * 0.5,
                1. - co,
                (1. - co) * 0.5,
                1. + l,
                -2. * co,
                1. - l,
            ),
            3 => (l, 0., -l, 1. + l, -2. * co, 1. - l),
            4 => (1., -2. * co, 1., 1. + l, -2. * co, 1. - l),
            5 | 6 => {
                let sign = if kind == 5 { 1. } else { -1. };
                let u = a + 1.;
                let v = a - 1.;
                let t = 2. * a.sqrt() * l;
                (
                    a * (u - sign * v * co + t),
                    2. * a * (sign * v - u * co),
                    a * (u - sign * v * co - t),
                    u + sign * v * co + t,
                    -2. * (sign * v + u * co),
                    u + sign * v * co - t,
                )
            }
            _ => (
                1. + l * a,
                -2. * co,
                1. - l * a,
                1. + l / a,
                -2. * co,
                1. - l / a,
            ),
        };
        self.c = [x / k, y / k, z / k, u / k, v / k];
    }
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let [a, b, c, d, e] = self.c;
        let y = a * x + self.a;
        self.a = b * x - d * y + self.b;
        self.b = c * x - e * y;
        y
    }
}
struct Delay {
    v: Vec<f32>,
    i: usize,
}
impl Delay {
    fn new(n: usize) -> Self {
        Self {
            v: vec![0.; n],
            i: 0,
        }
    }
    fn push(&mut self, x: f32) {
        self.v[self.i] = x;
        self.i = (self.i + 1) % self.v.len()
    }
    fn get(&self, n: usize) -> f32 {
        self.v[(self.i + self.v.len() - n.clamp(1, self.v.len())) % self.v.len()]
    }
    fn read(&self, n: f32) -> f32 {
        let a = n.floor() as usize;
        let x = self.get(a);
        x + (self.get(a + 1) - x) * n.fract()
    }
}
struct Pitch {
    delay: Delay,
    phase: f32,
}
impl Pitch {
    fn tick(&mut self, x: f32, st: f32) -> f32 {
        self.delay.push(x);
        if st.abs() < 0.01 {
            return x;
        }
        self.phase = (self.phase + (1. - 2f32.powf(st / 12.)) / 1680.).rem_euclid(1.);
        let w = (1. - (self.phase * TAU).cos()) * 0.5;
        let a = self.delay.read(1. + self.phase * 1680.);
        let b = self.delay.read(1. + (self.phase + 0.5).fract() * 1680.);
        a * w + b * (1. - w)
    }
}
struct Space {
    pre: Delay,
    comb: [Delay; 8],
    lp: [f32; 8],
    echo: [Delay; 2],
    modulation: Delay,
    phase: f32,
    duck: f32,
    feedback: [f32; 2],
    dec: [f32; 8],
    taps: [usize; 8],
}
impl Space {
    fn new() -> Self {
        Self {
            pre: Delay::new(10000),
            comb: std::array::from_fn(|_| Delay::new(6000)),
            lp: [0.; 8],
            echo: [Delay::new(50000), Delay::new(50000)],
            modulation: Delay::new(6000),
            phase: 0.,
            duck: 0.,
            feedback: [0.; 2],
            dec: [0.; 8],
            taps: [1; 8],
        }
    }
    fn configure(&mut self, fx: &Params) {
        let p = fx.p[21];
        for j in 0..8 {
            let n = [1117, 1283, 1451, 1613, 1777, 1901, 2039, 2141][j] as f32;
            let len = (n * (0.34 + p[0] * 0.011) * [1., 0.68, 1.23, 1.7][fx.room]) as usize;
            self.taps[j] = len.clamp(20, 5999);
            self.dec[j] = 10f32.powf(-3. * len as f32 / (RATE * p[1].max(0.1)))
        }
    }
    fn tick(&mut self, x: f32, fx: &Params) -> Stereo {
        let mut wet = [0.; 2];
        let p = fx.p[21];
        if fx.on[21] {
            let v = if p[2] < 0.01 {
                x
            } else {
                self.pre.read(48. * p[2])
            };
            self.pre.push(x);
            for j in 0..8 {
                let y = self.comb[j].get(self.taps[j]);
                self.lp[j] += (y - self.lp[j]) * (1. - p[3] * 0.0095);
                let cross = if fx.room == 2 { p[5] * 0.003 } else { 0.13 };
                self.comb[j].push(
                    v * (if j % 3 == 0 { -1. } else { 1. })
                        + self.dec[j] * (self.lp[j] * (1. - cross) + self.lp[(j + 1) % 8] * cross),
                );
                wet[j % 2] += y * p[4] * 0.004
            }
        }
        if fx.on[22] {
            let p = fx.p[22];
            let l = self.echo[0].read(p[0] * 48.);
            let r = self.echo[1].read(p[1] * 48.);
            let ping = fx.delay == 2;
            self.echo[0].push(x + if ping { r } else { l } * p[2] * 0.01);
            self.echo[1].push((if ping { 0. } else { x }) + if ping { l } else { r } * p[2] * 0.01);
            let side = (l - r) * p[3] * 0.005;
            wet[0] += ((l + r) * 0.5 + side) * p[4] * 0.01;
            wet[1] += ((l + r) * 0.5 - side) * p[4] * 0.01
        }
        if fx.on[24] {
            let p = fx.p[24];
            let env = follow(
                &mut self.duck,
                if x.abs() > gain(p[0]) { 1. } else { 0. },
                0.04,
                pole(p[2]),
            );
            wet.iter_mut().for_each(|v| *v *= gain(-p[1] * env))
        }
        if fx.on[23] {
            let p = fx.p[23];
            self.phase = (self.phase + TAU * p[0] / RATE) % TAU;
            for j in 0..2 {
                let d = if j == 0 { 1. } else { -1. };
                let y = self
                    .modulation
                    .read(48. * (p[4] + d * self.phase.sin() * p[1] * 0.055));
                self.feedback[j] = y;
            }
            let center = (self.feedback[0] + self.feedback[1]) * 0.5;
            let width = if p[5] > 0. {
                p[5] * 0.01
            } else if p[6] > 0. {
                0.
            } else {
                1.
            };
            for j in 0..2 {
                wet[j] += (center + (self.feedback[j] - center) * width) * p[3] * 0.01
            }
            self.modulation
                .push(x + (self.feedback[0] + self.feedback[1]) * 0.005 * p[2])
        }
        [x + wet[0] * fx.wet, x + wet[1] * fx.wet]
    }
}
#[derive(Clone, Copy, Default)]
struct Params {
    p: [[f32; 10]; 30],
    on: [bool; 30],
    room: usize,
    delay: usize,
    wet: f32,
    voice: usize,
    ing: f32,
    out: f32,
    warm: f32,
}
const KEYS: [&str; 30] = [
    "gate", "expander", "comp", "multi", "rider", "limit", "noise", "ai", "ess", "hum", "plosive",
    "feedback", "tube", "tape", "excite", "presence", "dynamic", "air", "body", "pitch", "formant",
    "room", "delay", "mod", "duck", "voice", "lowBand", "highBand", "unused", "unused2",
];
// Four-phase finite impulse response interpolation, shared by both channels.
struct Limiter {
    ring: [Stereo; 16],
    pos: usize,
    taps: [[f32; 16]; 4],
    delay: [Delay; 2],
    hold: usize,
    g: f32,
}
impl Limiter {
    fn new() -> Self {
        let mut taps = [[0.; 16]; 4];
        for (i, co) in taps.iter_mut().enumerate() {
            for (j, a) in co.iter_mut().enumerate() {
                let x = j as f32 - 7. - i as f32 / 4.;
                let z = std::f32::consts::PI * x;
                *a = if x == 0. {
                    1.
                } else {
                    z.sin() / z * (0.5 + 0.5 * (z / 8.).cos())
                }
            }
            let sum: f32 = co.iter().sum();
            co.iter_mut().for_each(|v| *v /= sum)
        }
        Self {
            ring: [[0.; 2]; 16],
            pos: 0,
            taps,
            delay: [Delay::new(1200), Delay::new(1200)],
            hold: 0,
            g: 1.,
        }
    }
    fn tick(&mut self, mut y: Stereo, p: [f32; 10]) -> Stereo {
        let ceiling = gain(p[0]).min(1.);
        let n = (p[2] * 48.) as usize + 16;
        y.iter_mut().for_each(|v| *v *= gain(p[1]));
        self.ring[self.pos] = y;
        self.pos = (self.pos + 1) % 16;
        let mut max: f32 = 0.000001;
        for t in self.taps {
            let mut v = [0.; 2];
            for (i, c) in t.iter().enumerate() {
                let r = self.ring[(self.pos + i) % 16];
                v[0] += r[0] * c;
                v[1] += r[1] * c
            }
            max = max.max(v[0].abs()).max(v[1].abs())
        }
        let g = (ceiling / max).min(1.);
        if g < self.g {
            self.g = g;
            self.hold = n + 16
        } else if self.hold > 0 {
            self.hold -= 1
        } else {
            self.g += (g - self.g) * pole(p[3])
        }
        for (i, b) in self.delay.iter_mut().enumerate() {
            b.push(y[i]);
            y[i] = (b.get(n) * self.g).clamp(-ceiling, ceiling)
        }
        y
    }
}
// Estimate the energy change for a fixed speech-shaped reference, never
// from the live mic. Silence and speaking intensity cannot drive the trim.
fn eq_trim(filters: &[Bq], warmth: f32) -> f32 {
    let (mut dry, mut wet) = (0.0_f64, 0.0_f64);
    for i in 0..72 {
        let hz = 60. * 2f64.powf(i as f64 / 9.);
        let w = std::f64::consts::TAU * hz / RATE as f64;
        let (s, c) = w.sin_cos();
        let power = |a: f64, b: f64, d: f64| {
            (a + b*c + d*(2.*c*c-1.)).powi(2) + (b*s + 2.*d*s*c).powi(2)
        };
        let mut response = 1.;
        for filter in filters {
            let [a,b,d,u,v] = filter.c.map(f64::from);
            response *= power(a,b,d) / power(1.,u,v).max(1e-24);
        }
        let weight = 1. / ((1. + (110. / hz).powi(4)) * (1. + (hz / 1100.).powf(1.25)));
        dry += weight;
        wet += weight * response;
    }
    let ratio = wet / dry * (1. + warmth.max(0.) as f64).powi(2);
    gain((-10. * ratio.log10()).clamp(-6., 6.) as f32)
}

pub struct Engine {
    trim: f32,
    trim_target: f32,
    k: Params,
    eq: [Bq; 48],
    len: usize,
    bank: [Bq; 24],
    env: [f32; 24],
    comp: [f32; 4],
    hold: usize,
    gate: f32,
    noise_floor: f32,
    adaptive: Option<adaptive::Adaptive>,
    ai: Box<nnnoiseless::DenoiseState<'static>>,
    inp: [f32; 480],
    out: [f32; 480],
    dry: [f32; 480],
    synced: [f32; 480],
    pos: usize,
    phase: f32,
    pitch: Pitch,
    space: Space,
    lim: Limiter,
    mask: gaming::Gaming,
    gaming: bool,
    ultra: bool,
    pub gr: f32,
    pub latency: usize,
    feedback: Feedback,
}
struct Feedback {
    buf: [f32; 2048],
    i: usize,
    targets: [usize; 3],
    age: [usize; 3],
    prev: usize,
}
impl Feedback {
    fn tick(&mut self, x: f32, p: [f32; 10], b: &mut [Bq]) -> f32 {
        self.buf[self.i] = x;
        self.i += 1;
        if self.i == 2048 {
            self.i = 0;
            let mut a = self.buf.iter().map(|x| *x as f64).collect::<Vec<_>>();
            let mut im = vec![0.; 2048];
            let mut j = 0;
            for i in 0..2048 {
                if j > i {
                    a.swap(i, j)
                }
                let mut b = 1024;
                while j & b != 0 {
                    j ^= b;
                    b >>= 1
                }
                j ^= b
            }
            let mut n = 2;
            while n <= 2048 {
                for i in 0..n / 2 {
                    let (s, c) = (-std::f64::consts::TAU * i as f64 / n as f64).sin_cos();
                    for j in (i..2048).step_by(n) {
                        let k = j + n / 2;
                        let r = a[k] * c - im[k] * s;
                        let t = a[k] * s + im[k] * c;
                        a[k] = a[j] - r;
                        im[k] = im[j] - t;
                        a[j] += r;
                        im[j] += t
                    }
                }
                n *= 2
            }
            let mut high = 0.;
            let mut peak = 0;
            let mut sum = 1.;
            for i in 12..600 {
                let m = a[i] * a[i] + im[i] * im[i];
                sum += m;
                if m > high {
                    high = m;
                    peak = i
                }
            }
            for h in &mut self.age {
                *h = h.saturating_sub(1)
            }
            if high > sum * (0.92 - p[0] as f64 * 0.006) && peak == self.prev && high > 200. {
                let count = (p[1] as usize).clamp(1, 3);
                let n = (0..count)
                    .find(|&i| self.targets[i] == peak)
                    .unwrap_or_else(|| (0..count).min_by_key(|&i| self.age[i]).unwrap());
                self.age[n] = 35;
                self.targets[n] = peak;
                b[n].set(0, peak as f32 * RATE / 2048., 17., -p[2])
            }
            self.prev = peak
        }
        let mut t = x;
        for i in 0..3 {
            if self.age[i] > 0 {
                t = b[i].tick(t)
            }
        }
        t
    }
}
fn compress(x: f32, env: &mut f32, p: &[f32], knee: f32) -> (f32, f32) {
    let e = follow(env, x.abs(), pole(p[2]), pole(p[3]));
    let over = db(e) - p[0];
    let d = if knee > 0. && over.abs() < knee * 0.5 {
        (over + knee * 0.5).powi(2) / (2. * knee)
    } else {
        over.max(0.)
    };
    let gr = d * (1. - 1. / p[1].max(1.));
    (x * gain(-gr), gr)
}
impl Engine {
    pub fn new() -> Self {
        Self {
            trim: 1.,
            trim_target: 1.,
            k: Params::default(),
            eq: [Bq::default(); 48],
            len: 0,
            bank: [Bq::default(); 24],
            env: [0.; 24],
            comp: [0.; 4],
            hold: 0,
            gate: 1.,
            noise_floor: 0.002,
            adaptive: None,
            ai: nnnoiseless::DenoiseState::new(),
            inp: [0.; 480],
            out: [0.; 480],
            dry: [0.; 480],
            synced: [0.; 480],
            pos: 0,
            phase: 0.,
            pitch: Pitch {
                delay: Delay::new(2000),
                phase: 0.,
            },
            space: Space::new(),
            lim: Limiter::new(),
            mask: Default::default(),
            gaming: false,
            ultra: false,
            gr: 0.,
            latency: 0,
            feedback: Feedback {
                buf: [0.; 2048],
                i: 0,
                targets: [0; 3],
                age: [0; 3],
                prev: 0,
            },
        }
    }
    pub fn configure(&mut self, c: &Patch) {
        let mut k = Params {
            ing: gain(c.b[0].clamp(-24., 24.)),
            out: gain(c.b[1].clamp(-24., 24.)),
            warm: c.b[5] * 0.036,
            wet: c.wet * 0.01,
            ..Default::default()
        };
        for (i, name) in KEYS.iter().enumerate() {
            if let Some(v) = c.active.get(*name) {
                k.on[i] = true;
                for (a, b) in k.p[i].iter_mut().zip(v) {
                    *a = b.clamp(-20000., 20000.)
                }
            }
        }
        k.room = (k.p[21][6] as usize).min(3);
        k.delay = k.p[22][5] as usize;
        k.voice = k.p[25][3] as usize;
        if (k.on[6] && c.adaptive) != self.adaptive.is_some() {
            self.adaptive = (k.on[6] && c.adaptive).then(adaptive::Adaptive::default);
            self.noise_floor = 0.002;
            self.env[6] = 0.;
        }
        if k.on[7] != self.k.on[7] || self.gaming != c.gaming {
            self.gaming = c.gaming;
            self.mask = Default::default();
            self.env[15] = 0.;
            self.dry.fill(0.);
            self.pos = 0;
            self.synced.fill(0.);
            self.out.fill(0.);
            self.inp.fill(0.);
            self.ai = nnnoiseless::DenoiseState::new()
        }
        self.latency = if k.on[7] && !c.gaming { 960 } else { 0 }
            + if k.on[5] && !c.ultra {
                16 + (k.p[5][2] * 48.) as usize
            } else {
                0
            };
        if k.on[21..25] != self.k.on[21..25] || k.room != self.k.room || k.delay != self.k.delay {
            self.space = Space::new()
        }
        if k.on[5] != self.k.on[5] || self.ultra != c.ultra {
            self.ultra = c.ultra;
            self.lim = Limiter::new()
        }
        if k.voice != self.k.voice || k.on[19] != self.k.on[19] || k.on[25] != self.k.on[25] {
            self.pitch = Pitch {
                delay: Delay::new(2000),
                phase: 0.,
            }
        }
        self.k = k;
        let prevlen = self.len;
        self.len = 0;
        let mut add = |kind, h, q, g: f32| {
            if self.len < 48 && (kind != 0 || g.abs() > 0.001) {
                self.eq[self.len].set(kind, h, q, g);
                self.len += 1
            }
            self.len
        };
        if c.b[2] > 0. {
            add(1, c.b[2], 0.707, 0.);
        }
        for (i, [f, g, q]) in c.bands.iter().enumerate() {
            let k = c.filters.get(i).copied().unwrap_or(0);
            add(k, *f, if k >= 5 { q.min(1.5) } else { *q }, *g);
        }
        add(0, 3600., 0.74, c.b[3] * 0.62);
        let tonal_len = add(0, 132., 0.68, c.b[4] * 0.75);
        if k.on[9] {
            for h in 1..=(k.p[9][1] as usize).min(6) {
                add(0, k.p[9][0] * h as f32, k.p[9][3], -k.p[9][2]);
            }
        }
        if k.on[15] {
            let p = k.p[15];
            add(0, p[0], p[2], p[1]);
        }
        for (i, h) in [(17, 0.57), (18, 0.82)] {
            if k.on[i] {
                add(0, k.p[i][0], h, k.p[i][1] * 0.095);
            }
        }
        if k.on[20] {
            let p = k.p[20];
            for f in [620., 1350., 2450.] {
                let g = p[0].abs().min(6.) * p[1] * 0.01;
                add(0, f, 2.5, -g);
                add(0, f * 2f32.powf(p[0] / 12.), 2.5, g);
            }
        }
        self.trim_target = if c.auto_gain {
            eq_trim(&self.eq[..tonal_len], k.warm)
        } else { 1. };
        for (i, kind, hz, q) in [
            (0, 3, k.p[8][0], 1.3),
            (1, 2, k.p[10][1], 0.707),
            (2, 2, 250., 0.707),
            (3, 2, k.p[3][0], 0.707),
            (4, 1, k.p[14][0], 0.707),
            (5, 3, k.p[16][0], k.p[16][2]),
            (6, 2, 1200. + k.p[12][2] * 86., 0.6),
            (7, 2, 1000. + k.p[13][2] * 100., 0.6),
            (8, 1, 440., 0.7),
            (9, 2, 3200., 0.7),
            (10, 0, 140., 0.7),
            (11, 0, 3700., 0.9),
            (12, 2, 480., 0.7),
        ] {
            self.bank[i].set(kind, hz, q, if i == 10 { 5. } else { 4. })
        }
        if prevlen != self.len {
            for f in &mut self.eq {
                f.a = 0.;
                f.b = 0.;
            }
        }
        self.space.configure(&k)
    }
    pub fn sample(&mut self, input: f32) -> Stereo {
        let k = &self.k;
        let mut x = input * k.ing;
        let p = &k.p;
        let a = &k.on;
        self.gr *= 0.9997;
        if a[7] {
            let i = self.pos;
            self.inp[i] = x * 32768.;
            let dry = self.synced[i];
            let blend =
                (p[7][0] * 0.01) * (1. - gain(-p[7][1])) * (1. - p[7][2] * 0.002 * self.env[15]);
            x = if self.gaming {
                self.mask.tick(x, blend)
            } else {
                dry + (self.out[i] / 32768. - dry) * blend
            };
            self.pos += 1;
            if self.pos == 480 {
                self.pos = 0;
                self.synced = self.dry;
                for j in 0..480 {
                    self.dry[j] = self.inp[j] / 32768.
                }
                self.env[15] = self.ai.process_frame(&mut self.out, &self.inp);
                if self.gaming {
                    self.mask.analyze(&self.synced, &self.out, self.env[15]);
                }
            }
        }
        if let Some(auto) = &mut self.adaptive {
            x = auto.tick(x, &p[6]);
        } else if a[6] {
            let e = follow(&mut self.env[6], x.abs(), 0.02, 0.001);
            let n = follow(&mut self.noise_floor, e, 0.00001, 0.001).min(0.022);
            let q = (1. - e / (n * 3. + 0.0002)).clamp(0., 1.);
            x *= gain(-p[6][0] * 0.01 * p[6][1] * q * (1. - p[6][2] * 0.006))
        }
        if a[10] {
            let low = self.bank[1].tick(x);
            let l = follow(&mut self.env[10], low.abs(), 0.05, 0.0007);
            let h = follow(&mut self.env[11], (x - low).abs(), 0.02, 0.001);
            let m = ((l - h * 1.5) * p[10][0] * 0.3).clamp(0., 1.);
            x -= low * m * (1. - gain(-p[10][2]))
        }
        if a[11] {
            x = self.feedback.tick(x, p[11], &mut self.bank[18..])
        }
        if a[0] || a[1] {
            let g = p[if a[0] { 0 } else { 1 }];
            let e = follow(&mut self.env[0], x.abs(), 0.07, 0.0015);
            let d = g[0] - db(e);
            let t = if a[0] {
                if d <= 0. {
                    self.hold = (g[2] * 48.) as usize
                }
                self.hold = self.hold.saturating_sub(1);
                if self.hold == 0 && d > 0. {
                    gain(-g[4])
                } else {
                    1.
                }
            } else {
                gain(-(d.max(0.) * (g[1] - 1.)).min(g[4]))
            };
            x *= follow(
                &mut self.gate,
                t,
                pole(g[if a[0] { 1 } else { 2 }]),
                pole(g[3]),
            )
        }
        for b in &mut self.eq[..self.len] {
            x = b.tick(x)
        }
        if a[16] {
            let t = p[16];
            let z = self.bank[5].tick(x);
            let det = follow(&mut self.env[16], z.abs(), pole(t[4]), pole(t[5]));
            x += z * (gain(t[1] * ((db(det) - t[3]) * 0.1).clamp(0., 1.)) - 1.)
        }
        if a[8] {
            let z = self.bank[0].tick(x);
            let t = p[8];
            let e = follow(&mut self.env[8], z.abs(), pole(t[3]), pole(t[4]));
            x += z * (gain(-(db(e) - t[1]).clamp(0., t[2])) - 1.)
        }
        if a[4] {
            let t = p[4];
            let e = follow(&mut self.env[4], x.abs(), 0.002, 0.00012);
            let target = if db(e) > -65. + (100. - t[2]) * 0.27 {
                (t[0] - db(e)).clamp(-t[3], t[3])
            } else {
                0.
            };
            self.env[5] += (target - self.env[5]) * pole(1200. - t[1] * 11.);
            x *= gain(self.env[5])
        }
        if a[2] {
            let t = p[2];
            let (y, g) = compress(x, &mut self.comp[0], &t, t[4]);
            self.gr = self.gr.max(g);
            x += (y * gain(t[5]) - x) * t[6] * 0.01
        }
        if a[3] {
            let l = self.bank[2].tick(x);
            let m = self.bank[3].tick(x);
            let z = [l, m - l, x - m];
            x = 0.;
            for (i, j) in [26, 3, 27].iter().enumerate() {
                let (y, g) = compress(z[i], &mut self.comp[i + 1], &p[*j][1..], 3.);
                self.gr = self.gr.max(g);
                x += y * gain(p[*j][5])
            }
        }
        if k.warm > 0. {
            x += k.warm * ((2. * x).tanh() - x)
        }
        for j in [12, 13] {
            if a[j] {
                let t = p[j];
                let d = 1. + t[0] * 0.06;
                let bias = t[1] * 0.002;
                let y = ((d * x + bias).tanh() - bias.tanh()) / d.sqrt();
                let low = self.bank[j - 6].tick(y);
                x += ((0.35 * y + 0.65 * low) - x) * t[3] * 0.01
            }
        }
        if a[14] {
            let t = p[14];
            let h = self.bank[4].tick(x);
            x += ((h * (1. + t[2])).tanh() - h) * t[1] * t[3] * 0.00004
        }
        let voice = if a[25] { k.voice } else { 0 };
        let shift = if a[19] { p[19][0] } else { 0. }
            + match voice {
                2 => 5.,
                3 => -4.,
                5 => -1.5,
                11 => -8.,
                _ => 0.,
            };
        if shift != 0. {
            let m = if a[19] { p[19][1] } else { p[25][2] };
            x += (self.pitch.tick(x, shift) - x) * m * 0.01
        }
        if voice != 0 {
            let t = p[25];
            self.phase = (self.phase + TAU * t[0] / RATE) % TAU;
            let hp = self.bank[8].tick(x);
            let band = self.bank[9].tick(hp);
            let y = match voice {
                1 => x * self.phase.sin() * 1.6,
                2 => self.bank[11].tick(x),
                3 | 5 => self.bank[10].tick(x),
                4 => (self.bank[10].tick(x) * 2.4).tanh() * 0.7,
                6 => self.bank[11].tick(x) + 0.23 * self.space.pre.get(3600),
                7 => band,
                8 => (band * 4.).tanh() * 0.55,
                9 => (band * 6.).tanh() * 0.6,
                10 => band * (1. + 0.20 * self.phase.sin()),
                11 => self.bank[10].tick(x) * (0.9 + 0.3 * self.phase.sin()),
                12 => (x - self.bank[12].tick(x)) * self.phase.sin() * 1.5,
                _ => x,
            };
            if voice == 6 && !a[21] {
                self.space.pre.push(x)
            }
            x += (y - x) * (t[2] * 0.01) * (if voice == 1 { t[1] * 0.01 } else { 1. })
        }
        let mut y = self.space.tick(x, k);
        // Smooth over ~30 ms without delaying the signal or moving thresholds.
        self.trim += (self.trim_target - self.trim) * 0.0006942;
        if (self.trim_target - self.trim).abs() < 0.0001 { self.trim = self.trim_target; }
        for z in &mut y {
            *z *= k.out * self.trim;
            if !z.is_finite() {
                *z = 0.
            }
        }
        if a[5] {
            if self.ultra {
                let ceiling = gain(p[5][0]).min(1.);
                let boosted = y.map(|v| v * gain(p[5][1]));
                let peak = boosted[0].abs().max(boosted[1].abs());
                let needed = ceiling / peak.max(ceiling);
                self.lim.g = needed.min(self.lim.g + (1. - self.lim.g) * pole(p[5][3]));
                y = boosted.map(|v| v * self.lim.g);
            } else {
                y = self.lim.tick(y, p[5])
            }
        }
        y
    }
}

/// Hann-windowed radix-2 FFT with logarithmic bin grouping for the UI.
pub fn spectrum(stereo: &[f32]) -> Vec<i16> {
    const N: usize = 2048;
    let mut a = [0f32; N];
    let mut b = [0f32; N];
    for (i, frame) in stereo.rchunks_exact(2).take(N).enumerate() {
        a[i] = (frame[0] + frame[1]) * 0.25 * (1. - (TAU * i as f32 / N as f32).cos())
    }
    let mut j = 0;
    for i in 0..N {
        if i < j {
            a.swap(i, j)
        }
        let mut mask = N / 2;
        while j & mask > 0 {
            j ^= mask;
            mask >>= 1
        }
        j ^= mask
    }
    let mut n = 2;
    while n <= N {
        for i in 0..n / 2 {
            let (si, co) = (-TAU * i as f32 / n as f32).sin_cos();
            for j in (i..N).step_by(n) {
                let k = j + n / 2;
                let re = a[k] * co - b[k] * si;
                let im = a[k] * si + b[k] * co;
                a[k] = a[j] - re;
                b[k] = b[j] - im;
                a[j] += re;
                b[j] += im
            }
        }
        n *= 2
    }
    let mut bins = vec![-100i16; 98];
    for i in 1..900 {
        let f = i as f32 * RATE / N as f32;
        let idx = ((f / 20.).log10() * 32.).floor() as usize;
        if idx < bins.len() {
            bins[idx] = bins[idx].max(db(a[i].hypot(b[i]) * 4. / N as f32).round() as i16)
        }
    }
    bins
}

// Linked stereo sample-peak protection after crossfades. No lookahead.
pub struct PeakGuard(pub f32);
impl PeakGuard {
    pub fn apply(&mut self, frame: Stereo) -> Stereo {
        let clean = frame.map(|x| if x.is_finite() { x } else { 0. });
        let peak = clean[0].abs().max(clean[1].abs());
        let ceiling = 0.89125094; // -1 dBFS
        self.0 = (self.0 + (1. - self.0) * 0.00026).min(ceiling / peak.max(ceiling));
        clean.map(|x| x * self.0)
    }
}
#[test]
fn peak_guard_stereo_release() {
    let mut g = PeakGuard(1.);
    assert_eq!(g.apply([0.1, -0.2]), [0.1, -0.2]);
    let y = g.apply([4., -2.]);
    assert!(y[0] <= 0.892 && y[0] > 0.89 && y[1] == -y[0] / 2.);
    assert!(g.apply([0.5, 0.])[0] < 0.12);
    for _ in 0..48000 {
        g.apply([0., 0.]);
    }
    assert!(g.0 > 0.999);
    assert_eq!(g.apply([f32::NAN, f32::INFINITY]), [0., 0.]);
}

#[test]
fn gaming_impulse_and_attenuation() {
    for gaming in [true, false] {
        let mut p = Patch {
            gaming,
            ultra: true,
            ..Default::default()
        };
        p.active.insert("ai".into(), vec![80., 22., 80.]);
        p.active.insert("limit".into(), vec![-3., 0., 3., 100.]);
        let mut e = Engine::new();
        e.configure(&p);
        let mut first = None;
        let mut peak = (0, 0f32);
        let mut power = 0.;
        let mut seed = 17u32;
        for i in 0..48000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = if i == 0 {
                0.45
            } else if i < 2400 {
                0.
            } else {
                (seed as i32 as f32 / 2147483648.) * 0.004
            };
            let y = e.sample(x)[0];
            assert!(y.is_finite() && y.abs() < 0.71);
            if i < 2400 && y.abs() > peak.1 {
                peak = (i, y.abs());
            }
            if y.abs() > 1e-5 && first.is_none() {
                first = Some(i)
            }
            if i >= 24000 {
                power += y * y;
            }
        }
        let reduction = 10. * (power / (24000. * 0.004f32.powi(2) / 3.)).log10();
        println!("gaming={gaming}, first={first:?}, peak={peak:?}, noise change={reduction:.1} dB");
        assert_eq!(peak.0, if gaming { 0 } else { 960 });
        assert!(reduction < -1.);
    }
}

#[test]
fn adaptive_bypass_and_delay() {
    let mut p = Patch { adaptive: true, ultra: true, ..Default::default() };
    p.active.insert("noise".into(), vec![80., 18., 80.]);
    let mut engine = Engine::new();
    engine.configure(&p);
    assert_eq!(engine.sample(0.45), [0.45; 2]);
    assert_eq!(engine.latency, 0);
    for _ in 0..48000 { engine.sample(0.002); }
    assert!(engine.sample(0.002)[0] < 0.001);
    p.active.clear();
    engine.configure(&p);
    assert_eq!(engine.sample(0.002), [0.002; 2]);
}

#[test]
fn tonal_gain_is_bounded_and_independent_of_manual_levels() {
    let mut p = Patch { auto_gain: true, bands: vec![[320., 10., 0.7]], ..Default::default() };
    let mut e = Engine::new();
    e.configure(&p);
    let trim = e.trim_target;
    assert!(trim < 1. && trim >= gain(-6.));
    assert_eq!(e.latency, 0);
    for _ in 0..16000 { assert_eq!(e.sample(0.), [0.; 2]); }
    assert_eq!(e.trim, trim);
    p.b[0] = 3.;
    p.b[1] = -4.;
    p.active.insert("hum".into(), vec![50., 3., 8., 20.]);
    e.configure(&p);
    assert_eq!(e.trim_target, trim);
    p.bands[0][1] = -10.;
    e.configure(&p);
    assert!(e.trim_target > 1. && e.trim_target <= gain(6.));
    p.auto_gain = false;
    e.configure(&p);
    assert_eq!(e.trim_target, 1.);
}
