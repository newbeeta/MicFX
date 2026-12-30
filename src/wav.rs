use crate::dsp::Stereo;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Seek, SeekFrom, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
pub struct Wave {
    writer: BufWriter<File>,
    bits: u16,
    len: u32,
    pub path: PathBuf,
}
impl Wave {
    pub fn create(dir: PathBuf, bits: u16) -> io::Result<Self> {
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
            bits,
            len: 0,
            path,
        };
        me.header()?;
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
        f.write_all(&48000u32.to_le_bytes())?;
        f.write_all(&(48000u32 * size as u32).to_le_bytes())?;
        f.write_all(&size.to_le_bytes())?;
        f.write_all(&self.bits.to_le_bytes())?;
        f.write_all(b"data")?;
        f.write_all(&self.len.to_le_bytes())?;
        f.flush()?;
        f.seek(SeekFrom::End(0))?;
        Ok(())
    }
    pub fn write(&mut self, data: &[Stereo]) -> io::Result<()> {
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
        if self.len % 960000 < b {
            self.header()?
        }
        Ok(())
    }
    pub fn finish(mut self) -> io::Result<()> {
        self.header()
    }
}
impl Drop for Wave {
    fn drop(&mut self) {
        let _ = self.header();
    }
}
