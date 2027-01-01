//! Causal downward expander. History estimates the room, never delays audio.
use super::{db, gain};

pub(super) struct Adaptive {
    energy: f32,
    frames: usize,
    history: [f32; 100],
    next: usize,
    count: usize,
    floor: f32,
    onset: f32,
    target: f32,
    volume: f32,
    hold: usize,
}

impl Default for Adaptive {
    fn default() -> Self {
        Self {
            energy: 0., frames: 0, history: [-80.; 100], next: 0, count: 0,
            floor: -70., onset: 1., target: 1., volume: 1., hold: 0,
        }
    }
}

impl Adaptive {
    fn update(&mut self, level: f32, params: &[f32]) {
        self.history[self.next] = level;
        self.next = (self.next + 1) % self.history.len();
        self.count = (self.count + 1).min(self.history.len());
        if self.count < 20 { return; }

        // A low percentile ignores intermittent speech. Freeze upward tracking
        // in strongly modulated passages instead of learning the speaker.
        let mut window = self.history;
        let active = &mut window[..self.count];
        let low = *active.select_nth_unstable_by(self.count / 5, f32::total_cmp).1;
        let high = *active.select_nth_unstable_by(self.count * 4 / 5, f32::total_cmp).1;
        let candidate = low.clamp(-80., -34.);
        if candidate < self.floor || high - low < 7. {
            self.floor += (candidate - self.floor) * if candidate < self.floor { 0.15 } else { 0.045 };
        }
        let preserve = (params[2] * 0.01).clamp(0., 1.);
        self.onset = gain(self.floor) * (6. - 2.5 * preserve);
        let margin = level - self.floor;
        if margin > 11. - preserve * 5. {
            self.hold = 3 + (preserve * 9.) as usize;
        }
        let quiet = ((10. - 4. * preserve - margin) / (7. - 4. * preserve)).clamp(0., 1.);
        let depth = params[0].clamp(0., 100.) * 0.01 * params[1].clamp(0., 60.);
        self.target = if self.hold > 0 {
            self.hold -= 1;
            1.
        } else {
            gain(-depth * quiet * quiet * (3. - 2. * quiet))
        };
    }

    #[inline]
    pub(super) fn tick(&mut self, x: f32, params: &[f32]) -> f32 {
        self.energy += x * x;
        self.frames += 1;
        if self.frames == 480 {
            self.update(db((self.energy / 480.).sqrt()), params);
            self.energy = 0.;
            self.frames = 0;
        }
        // React to the start of a word before the next 10 ms analysis.
        if self.target < 1. && x.abs() > self.onset {
            self.target = 1.;
        }
        self.volume += (self.target - self.volume) * if self.target > self.volume { 0.04 } else { 0.0006 };
        x * self.volume
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tracks_room_changes_and_releases_for_speech() {
        let mut a = Adaptive::default();
        let controls = [80., 15., 90.];
        let mut seed = 37u32;
        for amplitude in [0.002, 0.014, 0.003] {
            let mut dry = 0.;
            let mut wet = 0.;
            for i in 0..120000 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let x = amplitude * (seed as i32 as f32 / 2147483648.);
                let y = a.tick(x, &controls);
                if i > 96000 { dry += x*x; wet += y*y; }
            }
            let change = 10. * (wet / dry).log10();
            println!("room amplitude {amplitude}: {change:.1} dB");
            assert!((-12.1..-9.).contains(&change));
            for _ in 0..120 { a.tick(0.12, &controls); }
            assert!(a.tick(0.12, &controls) > 0.118);
        }
    }
}
