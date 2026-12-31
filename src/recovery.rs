use super::*;
use std::{io::Read, path::Path};

fn restore(path: &Path) -> io::Result<bool> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("Invalid source"));
    }
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let mut source = options.open(path)?;
    let mut h = [0u8; 44];
    source.read_exact(&mut h)?;
    let bits = u16::from_le_bytes([h[34], h[35]]);
    let rate = u32::from_le_bytes(h[24..28].try_into().unwrap());
    let block = bits / 4;
    if &h[..4] != b"RIFF"
        || &h[8..20] != b"WAVEfmt \x10\0\0\0"
        || &h[36..40] != b"data"
        || !matches!(bits, 16 | 24 | 32)
        || !RATES.contains(&rate)
        || h[20..24] != [if bits == 32 { 3 } else { 1 }, 0, 2, 0]
        || h[32..34] != block.to_le_bytes()
        || h[28..32] != (rate * block as u32).to_le_bytes()
    {
        return Err(io::Error::other("Unsupported header"));
    }
    let available = source.metadata()?.len() - 44;
    let size = available / block as u64 * block as u64;
    if size == 0 || size > u32::MAX as u64 - 36 {
        return Err(io::Error::other("Invalid length"));
    }
    let len = size as u32;
    let output = path.with_extension("recovered.wav");
    let mut dest = File::create_new(&output)?;
    h[4..8].copy_from_slice(&(36 + len).to_le_bytes());
    h[40..44].copy_from_slice(&len.to_le_bytes());
    let result = (|| {
        dest.write_all(&h)?;
        if io::copy(&mut source.take(size), &mut dest)? != size {
            return Err(io::Error::other("Incomplete copy"));
        }
        dest.sync_all()
    })();
    drop(dest);
    if let Err(e) = result {
        let _ = fs::remove_file(output);
        return Err(e);
    }
    Ok(true)
}

pub fn scan(dir: &Path) -> io::Result<(usize, usize)> {
    let mut ok = 0;
    let mut failed = 0;
    if !dir.try_exists()? {
        return Ok((0, 0));
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let marker = entry.path();
        let Some(stem) = marker
            .file_name()
            .and_then(|v| v.to_str())
            .and_then(|v| v.strip_suffix(".micfx-pending"))
            .and_then(|v| v.strip_prefix("MicFX-"))
        else {
            continue;
        };
        if !entry.file_type()?.is_file()
            || stem.is_empty()
            || !stem.bytes().all(|b| b.is_ascii_digit() || b == b'-')
            || entry.metadata()?.len() != 0
        {
            continue;
        }
        match restore(&marker.with_extension("wav")) {
            Ok(_) => {
                ok += 1;
                let _ = fs::remove_file(marker);
            }
            Err(_) => failed += 1,
        }
    }
    Ok((ok, failed))
}
#[test]
fn interrupted_recordings() {
    let dir = std::env::temp_dir().join(format!(
        "mx-recovery-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for bits in [16, 24, 32] {
        let mut w = Wave::create(dir.clone(), bits, 48000).unwrap();
        let path = w.path.clone();
        w.write(&[[0.4, -0.2]; 500]).unwrap();
        drop(w);
        let good = fs::read(&path).unwrap();
        let mut broken = good.clone();
        broken[4..8].fill(0);
        broken[40..44].fill(0);
        broken.push(9);
        fs::write(&path, &broken).unwrap();
        assert_eq!(scan(&dir).unwrap(), (1, 0));
        assert_eq!(fs::read(&path).unwrap(), broken);
        assert_eq!(
            fs::read(path.with_extension("recovered.wav")).unwrap(),
            good
        );
        assert_eq!(scan(&dir).unwrap(), (0, 0));
    }
    Wave::create(dir.clone(), 24, 44100)
        .unwrap()
        .finish()
        .unwrap();
    assert_eq!(scan(&dir).unwrap(), (0, 0));
    fs::remove_dir_all(dir).unwrap()
}
