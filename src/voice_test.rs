//! Temporary mono microphone take. Owns only preview state, never the live bus.
use crate::dsp::{Engine, Patch, PeakGuard, Stereo};
use std::time::{Duration, Instant};

pub const LIMIT: usize = 15 * 48000;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action { Record, Stop, Play, Loop, Bypass, Exit }

struct Player {
    engine: Box<Engine>,
    guard: PeakGuard,
    dry: f32,
}

#[derive(Default)]
pub struct Test {
    clip: Vec<f32>,
    pos: usize,
    recording: bool,
    playing: bool,
    looping: bool,
    bypass: bool,
    hidden: Option<Instant>,
    player: Option<Player>,
}

impl Test {
    pub fn active(&self) -> bool { self.recording || !self.clip.is_empty() }
    pub fn recording(&self) -> bool { self.recording }
    pub fn playing(&self) -> bool { self.playing }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"recording":self.recording,"playing":self.playing,
            "frames":self.clip.len(),"position":self.pos,"loop":self.looping,"bypass":self.bypass})
    }
    pub fn pause(&mut self) {
        self.playing = false;
        self.recording = false;
        self.player = None;
    }
    pub fn action(&mut self, action: Action) {
        match action {
            Action::Record => {
                *self = Self::default();
                self.clip.reserve_exact(LIMIT);
                self.recording = true;
                self.looping = true;
            }
            Action::Exit => *self = Self::default(),
            Action::Stop if self.recording => {
                self.recording = false;
                self.playing = !self.clip.is_empty();
            }
            Action::Play if !self.recording && !self.clip.is_empty() => {
                if self.playing { self.pause(); }
                else {
                    if self.pos == self.clip.len() { self.pos = 0; }
                    self.playing = true;
                }
            }
            Action::Loop => self.looping = !self.looping,
            Action::Bypass => self.bypass = !self.bypass,
            _ => {}
        }
    }
    pub fn visibility(&mut self, visible: bool, now: Instant) -> bool {
        if !self.active() { return false; }
        if self.hidden.is_some_and(|at| now.duration_since(at) >= Duration::from_secs(300)) {
            self.action(Action::Exit);
            return true;
        }
        if visible { self.hidden = None; }
        else {
            self.hidden.get_or_insert(now);
            self.pause();
        }
        false
    }
    pub fn capture(&mut self, input: &[f32]) {
        if self.recording {
            let n = input.len().min(LIMIT - self.clip.len());
            self.clip.extend_from_slice(&input[..n]);
            if self.clip.len() == LIMIT { self.action(Action::Stop); }
        }
    }
    pub fn configure(&mut self, patch: &Patch) {
        if let Some(p) = self.player.as_mut() { p.engine.configure(patch); }
    }
    pub fn render(&mut self, frames: usize, patch: &Patch, out: &mut Vec<Stereo>) {
        out.clear();
        if !self.playing || frames == 0 { return; }
        if self.player.is_none() {
            let mut engine = Box::new(Engine::new());
            engine.configure(patch);
            self.player = Some(Player {engine, guard: PeakGuard(1.), dry: self.bypass as u8 as f32});
        }
        let p = self.player.as_mut().unwrap();
        let target = self.bypass as u8 as f32;
        for _ in 0..frames {
            let x = self.clip[self.pos];
            let wet = p.engine.sample(x);
            p.dry += (target - p.dry).clamp(-1./480., 1./480.);
            let edge = self.pos.min(self.clip.len() - self.pos - 1);
            let fade = (edge as f32 / 144.).min(1.);
            out.push(p.guard.apply(wet.map(|y| (y + (x - y) * p.dry) * fade)));
            self.pos += 1;
            if self.pos == self.clip.len() {
                if self.looping { self.pos = 0; }
                else { self.pause(); break; }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duration_rerecord_and_delete() {
        let mut v = Test::default();
        v.action(Action::Record);
        v.capture(&vec![0.1; LIMIT + 500]);
        assert_eq!(v.clip.len(), LIMIT);
        assert_eq!(v.status()["frames"], LIMIT);
        assert!(v.playing && v.looping && !v.bypass);
        v.action(Action::Record);
        assert!(v.clip.is_empty() && !v.playing);
        v.capture(&[0.2; 1000]);
        v.action(Action::Exit);
        assert_eq!(v.clip.capacity(), 0);
        assert!(!v.active());
    }
    #[test]
    fn mute_and_hide_stop_capture_without_resuming() {
        let mut v = Test::default();
        v.action(Action::Record);
        assert!(v.recording());
        v.capture(&[0.125;4800]);
        v.pause();
        v.capture(&[0.25;4800]);
        assert_eq!(v.clip.len(),4800);
        v.action(Action::Play);
        v.visibility(false,Instant::now());
        v.visibility(true,Instant::now());
        assert!(!v.recording() && !v.playing());
    }
    #[test]
    fn hidden_pauses_and_expires() {
        let mut v = Test::default();
        v.action(Action::Record);
        v.capture(&[0.1; 1024]);
        v.action(Action::Stop);
        let t = Instant::now();
        v.visibility(false,t);
        assert!(!v.playing());
        assert!(!v.visibility(true,t+Duration::from_secs(299)));
        assert_eq!(v.clip.len(),1024);
        v.visibility(false,t+Duration::from_secs(301));
        assert!(v.visibility(false,t+Duration::from_secs(601)));
        assert_eq!(v.clip.capacity(),0);
    }
    #[test]
    fn isolated_loop_and_bypass() {
        let mut v = Test::default();
        let mut patch = Patch::default();
        let mut live = Box::new(Engine::new());
        live.configure(&patch);
        let mut out = vec![];
        v.action(Action::Record);
        v.capture(&[0.2; 4800]);
        v.action(Action::Stop);
        v.render(600,&patch,&mut out);
        patch.b[1] = -6.;
        v.configure(&patch);
        v.render(600,&patch,&mut out);
        assert!((out[550][0]-0.1).abs()<0.002);
        v.action(Action::Bypass);
        v.render(600,&patch,&mut out);
        assert_eq!(v.pos,1800);
        assert!((out[550][0]-0.2).abs()<0.001);
        assert!(out.windows(2).all(|w| (w[1][0]-w[0][0]).abs()<0.001));
        assert_eq!(live.sample(0.05),[0.05;2]);
        v.render(3500,&patch,&mut out);
        assert_eq!(v.pos,500);
        v.action(Action::Play);
        assert!(v.player.is_none());
        v.action(Action::Play);
        v.action(Action::Loop);
        v.render(4800,&patch,&mut out);
        assert!(!v.playing && out.len()==4300);
    }
}
