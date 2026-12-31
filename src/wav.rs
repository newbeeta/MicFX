use crate::dsp::Stereo;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Seek, SeekFrom, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
pub const RATES: [u32; 9] = [
    16000, 22050, 24000, 32000, 44100, 48000, 88200, 96000, 192000,
];
pub const SOURCE: u32 = crate::dsp::RATE as u32;
pub fn rate_or_default(rate: u32) -> u32 {
    if RATES.contains(&rate) {
        rate
    } else {
        SOURCE
    }
}
pub fn label(rate: u32) -> String {
    format!("{} kHz", rate as f64 / 1000.)
}

// File thread only. Keep integer timestamps across callbacks and delay
// conversion until the symmetric filter has received its right-hand samples.
const HALF: usize = 96;
struct Converter {
    rate: u64,
    step: u64,
    phases: Vec<Vec<f32>>,
    samples: Vec<Stereo>,
    base: u64,
    received: u64,
    emitted: u64,
}
impl Converter {
    fn new(hz: u32) -> Self {
        let (mut a, mut b) = (SOURCE, hz);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let rate = (hz / a) as u64;
        let step = (SOURCE / a) as u64;
        let cutoff = 0.94 * (hz as f64 / SOURCE as f64).min(1.);
        let phases = (0..rate)
            .map(|p| {
                let mut taps: Vec<_> = (0..2 * HALF)
                    .map(|i| {
                        let x = i as f64 + 1. - HALF as f64 - p as f64 / rate as f64;
                        let t = std::f64::consts::PI * x;
                        let window = 0.42
                            + 0.5 * (t / HALF as f64).cos()
                            + 0.08 * (2. * t / HALF as f64).cos();
                        window
                            * if t == 0. {
                                cutoff
                            } else {
                                (cutoff * t).sin() / t
                            }
                    })
                    .collect();
                let sum: f64 = taps.iter().sum();
                taps.drain(..).map(|v| (v / sum) as f32).collect()
            })
            .collect();
        Self {
            rate,
            step,
            phases,
            samples: vec![[0.; 2]; HALF - 1],
            base: 0,
            received: 0,
            emitted: 0,
        }
    }
    fn convert(&mut self, src: &[Stereo], end: bool) -> Vec<Stereo> {
        self.received += src.len() as u64;
        self.samples.extend_from_slice(src);
        if end {
            self.samples.extend_from_slice(&[[0.; 2]; HALF]);
        }
        let target = (self.received * self.rate + self.step / 2) / self.step;
        let mut out = Vec::with_capacity((target - self.emitted) as usize);
        while self.emitted < target {
            let time = self.emitted * self.step;
            let start = (time / self.rate - self.base) as usize;
            let Some(block) = self.samples.get(start..start + 2 * HALF) else {
                break;
            };
            let taps = &self.phases[(time % self.rate) as usize];
            let mut pair = [0f32; 2];
            for (frame, &w) in block.iter().zip(taps) {
                pair[0] += frame[0] * w;
                pair[1] += frame[1] * w
            }
            out.push(pair);
            self.emitted += 1;
        }
        let used = (self.emitted * self.step / self.rate - self.base) as usize;
        self.samples.drain(..used);
        self.base += used as u64;
        out
    }
}
pub struct Wave {
    rate: u32,
    converter: Option<Converter>,
    writer: BufWriter<File>,
    bits: u16,
    len: u32,
    pub path: PathBuf,
}
impl Wave {
    pub fn create(dir: PathBuf, bits: u16, rate: u32) -> io::Result<Self> {
        let rate = rate_or_default(rate);
        fs::create_dir_all(&dir)?;
        let bits = match bits {
            16 | 32 => bits,
            _ => 24,
        };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let mut path = dir.join(format!("MicFX-{stamp}.wav"));
        let mut suffix = 0u32;
        let file = loop {
            match File::create_new(&path) {
                Ok(file) => break file,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && suffix < 1000 => {
                    suffix += 1;
                    path = dir.join(format!("MicFX-{stamp}-{suffix}.wav"));
                }
                Err(e) => return Err(e),
            }
        };
        let mut me = Self {
            writer: BufWriter::new(file),
            rate,
            converter: (rate != SOURCE).then(|| Converter::new(rate)),
            bits,
            len: 0,
            path,
        };
        me.header()?;
        File::create_new(me.path.with_extension("micfx-pending"))?;
        Ok(me)
    }
    fn header(&mut self) -> io::Result<()> {
        let f = &mut self.writer;
        f.seek(SeekFrom::Start(0))?;
        let size = self.bits / 4;
        f.write_all(b"RIFF")?;
        f.write_all(&(36 + self.len).to_le_bytes())?;
        f.write_all(b"WAVEfmt ")?;
        f.write_all(&16u32.to_le_bytes())?;
        f.write_all(&(if self.bits == 32 { 3u16 } else { 1u16 }).to_le_bytes())?;
        f.write_all(&2u16.to_le_bytes())?;
        f.write_all(&self.rate.to_le_bytes())?;
        f.write_all(&(self.rate * size as u32).to_le_bytes())?;
        f.write_all(&size.to_le_bytes())?;
        f.write_all(&self.bits.to_le_bytes())?;
        f.write_all(b"data")?;
        f.write_all(&self.len.to_le_bytes())?;
        f.flush()?;
        f.seek(SeekFrom::End(0))?;
        Ok(())
    }
    pub fn write(&mut self, data: &[Stereo]) -> io::Result<()> {
        if let Some(conv) = self.converter.as_mut() {
            let converted = conv.convert(data, false);
            return self.encode(&converted);
        }
        self.encode(data)
    }
    fn encode(&mut self, data: &[Stereo]) -> io::Result<()> {
        let b = data.len() as u32 * (self.bits as u32 / 4);
        if self.len > u32::MAX - b - 44 {
            return Err(io::Error::other("WAV file reached 4 GiB"));
        }
        for &x in data.iter().flatten() {
            match self.bits {
                32 => self.writer.write_all(&x.to_le_bytes())?,
                16 => self
                    .writer
                    .write_all(&((x.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes())?,
                _ => self.writer.write_all(
                    &((x.clamp(-1., 1.) * 8388607.).round() as i32).to_le_bytes()[..3],
                )?,
            }
        }
        self.len += b;
        if self.len % (self.rate * (self.bits as u32 / 4)) < b {
            self.header()?
        }
        Ok(())
    }
    pub fn finish(mut self) -> io::Result<()> {
        if let Some(mut conv) = self.converter.take() {
            self.encode(&conv.convert(&[], true))?;
        }
        self.header()?;
        self.writer.get_ref().sync_all()?;
        fs::remove_file(self.path.with_extension("micfx-pending"))
    }
}
impl Drop for Wave {
    fn drop(&mut self) {
        let _ = self.header();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rate_and_duration() {
        for rate in RATES {
            for bits in [16, 24, 32] {
                let mut w = Wave::create(std::env::temp_dir(), bits, rate).unwrap();
                let path = w.path.clone();
                for chunk in vec![[0.2, -0.3]; 1200].chunks(37) {
                    w.write(chunk).unwrap()
                }
                w.finish().unwrap();
                let bytes = fs::read(&path).unwrap();
                fs::remove_file(path).unwrap();
                let frames = (rate + 20) / 40;
                let stride = u32::from(bits) / 4;
                let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
                assert_eq!(word(24), rate);
                assert_eq!(word(28), rate * stride);
                assert_eq!(word(40), frames * stride);
                assert_eq!(bytes.len(), 44 + (frames * stride) as usize);
            }
        }
    }
    #[test]
    fn tone_and_antialias() {
        let src: Vec<_> = (0..4800)
            .map(|i| {
                let t = std::f32::consts::TAU * i as f32 / 48000.;
                [(1000. * t).sin(), (12000. * t).sin()]
            })
            .collect();
        for r in [16000, 44100, 96000, 192000] {
            let mut conv = Converter::new(r);
            let mut a = vec![];
            for chunk in src.chunks(113) {
                a.extend(conv.convert(chunk, false))
            }
            a.extend(conv.convert(&[], true));
            assert_eq!(a.len(), r as usize / 10);
            for (i, p) in a
                .iter()
                .enumerate()
                .skip(r as usize / 100)
                .take(r as usize * 8 / 100)
            {
                let expected = (std::f64::consts::TAU * i as f64 * 1000. / r as f64).sin() as f32;
                assert!((p[0] - expected).abs() < 0.001);
                if r == 16000 {
                    assert!(p[1].abs() < 0.002)
                }
            }
        }
    }
}

#[path = "recovery.rs"]
pub mod recovery;
