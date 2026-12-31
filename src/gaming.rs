// Use the last RNNoise estimate as a causal three-band gain mask.
// The analysis branch sees delayed frames. No output samples are queued.
#[derive(Default)]
struct Split(f32, f32);
impl Split {
    fn bands(&mut self, x: f32) -> [f32; 3] {
        self.0 += 0.0322 * (x - self.0);
        self.1 += 0.342 * (x - self.1);
        [self.0, self.1 - self.0, x - self.1]
    }
}
pub(super) struct Gaming {
    live: Split,
    reference: Split,
    enhanced: Split,
    gains: [f32; 3],
    target: [f32; 3],
    level: f32,
    onset: f32,
}
impl Default for Gaming {
    fn default() -> Self {
        Self {
            live: Split::default(),
            reference: Split::default(),
            enhanced: Split::default(),
            gains: [1.; 3],
            target: [1.; 3],
            level: 0.,
            onset: 0.,
        }
    }
}
impl Gaming {
    pub(super) fn analyze(&mut self, dry: &[f32; 480], wet: &[f32; 480], speech: f32) {
        let mut a = [0.; 3];
        let mut b = [0.; 3];
        for (&x, &y) in dry.iter().zip(wet) {
            let raw = self.reference.bands(x);
            let clean = self.enhanced.bands(y / 32768.);
            for i in 0..3 {
                a[i] += raw[i] * raw[i];
                b[i] += clean[i] * clean[i];
            }
        }
        for i in 0..3 {
            let ratio = (b[i] / (a[i] + 1e-10)).sqrt().clamp(0., 1.);
            self.target[i] = ratio.max(0.8 * speech.clamp(0., 1.));
        }
    }
    pub(super) fn tick(&mut self, x: f32, blend: f32) -> f32 {
        if x.abs() > self.level * 5. + 0.007 {
            self.onset = 1.;
        }
        self.level += 0.002 * (x.abs() - self.level);
        self.onset *= 0.998;
        let mut y = 0.;
        for (i, v) in self.live.bands(x).into_iter().enumerate() {
            let goal = self.target[i].max(self.onset);
            let g = &mut self.gains[i];
            *g += (goal - *g) * if goal > *g { 0.08 } else { 0.002 };
            y += v * (1. - blend.clamp(0., 1.) * (1. - *g));
        }
        y
    }
}
