use crate::skin::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::mpsc};

const BUILD: u32 = 9;
#[derive(Clone, Debug)]
struct Release {
    build: u32,
    url: String,
    digest: String,
    size: usize,
}

fn candidate(data: &Value) -> Result<Option<Release>, &'static str> {
    let releases = data.as_array().ok_or("Unexpected response from GitHub.")?;
    let Some((build, release)) = releases
        .iter()
        .filter(|r| r["draft"] == false)
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let n = tag.strip_prefix("native-preview-")?.parse::<u32>().ok()?;
            (n > BUILD && tag == format!("native-preview-{n}")).then_some((n, r))
        })
        .max_by_key(|p| p.0)
    else {
        return Ok(None);
    };
    let url=format!("https://github.com/newbeeta/MicFX/releases/download/native-preview-{build}/MicFX-Setup.exe");
    let asset = release["assets"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .find(|x| x["browser_download_url"] == url && x["state"] == "uploaded")
        })
        .ok_or("This preview has no compatible Windows installer.")?;
    let digest = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("No valid installer checksum. Update blocked.")?
        .to_ascii_lowercase();
    let size = asset["size"]
        .as_u64()
        .filter(|n| (1..=64 * 1024 * 1024).contains(n))
        .ok_or("Unexpected installer size.")? as usize;
    Ok(Some(Release {
        build,
        url,
        digest,
        size,
    }))
}
fn verified(bytes: &[u8], release: &Release) -> bool {
    bytes.len() == release.size
        && bytes.starts_with(b"MZ")
        && format!("{:x}", Sha256::digest(bytes)) == release.digest
}
#[derive(Default)]
enum State {
    #[default]
    Idle,
    Available(Release),
    Ready(Release, PathBuf),
    Note(&'static str),
}
#[derive(Default)]
pub struct Updater {
    state: State,
    job: Option<mpsc::Receiver<Result<State, &'static str>>>,
}
#[cfg(windows)]
fn fetch(url: &str, limit: usize) -> Result<Vec<u8>, &'static str> {
    use std::io::Read;
    let response = ureq::AgentBuilder::new()
        .https_only(true)
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .get(url)
        .set("User-Agent", "MicFX-Native-Updater")
        .call()
        .map_err(|_| "Cannot reach GitHub. Check your connection or try again later.")?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Download interrupted. Please retry.")?;
    if bytes.len() > limit {
        return Err("Download exceeds the expected size.");
    }
    Ok(bytes)
}
#[cfg(windows)]
fn perform(state: State) -> Result<State, &'static str> {
    use std::{fs, io::Write};
    match state {
        State::Available(r) => {
            let bytes = fetch(&r.url, r.size)?;
            if !verified(&bytes, &r) {
                return Err("Installer verification failed. Nothing was installed.");
            }
            let dir = PathBuf::from(
                std::env::var_os("LOCALAPPDATA").ok_or("Missing local application folder.")?,
            )
            .join("MicFXNativePreview")
            .join("Updates");
            let err = "Cannot save the installer. Check free space and permissions.";
            fs::create_dir_all(&dir).map_err(|_| err)?;
            let path = dir.join(format!("MicFX-Setup-{}.exe", r.build));
            if path.exists() {
                fs::remove_file(&path).map_err(|_| err)?;
            }
            let mut file = fs::File::create_new(&path).map_err(|_| err)?;
            file.write_all(&bytes)
                .and_then(|_| file.sync_all())
                .map_err(|_| err)?;
            Ok(State::Ready(r, path))
        }
        _ => {
            let bytes = fetch(
                "https://api.github.com/repos/newbeeta/MicFX/releases?per_page=100",
                4 * 1024 * 1024,
            )?;
            let data = serde_json::from_slice(&bytes).map_err(|_| "Invalid release list.")?;
            Ok(match candidate(&data)? {
                Some(r) => State::Available(r),
                None => State::Note("No newer Native Preview found."),
            })
        }
    }
}
impl Updater {
    pub fn show(&mut self, c: &mut Canvas, busy: bool, quit: &mut bool) {
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(result) => {
                    self.state = result.unwrap_or_else(State::Note);
                    self.job = None
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.state = State::Note("Update interrupted. Please retry.");
                    self.job = None
                }
                _ => (),
            }
        }
        c.line(292., 536., 1200., 536., 1., L);
        c.text(
            292.,
            573.,
            format!("MicFX · Native Preview {BUILD}"),
            16.,
            W,
        );
        let (label, status) = match &self.state {
            State::Available(r) => (
                "Download Update",
                format!(
                    "Native Preview {} available · {:.1} MB",
                    r.build,
                    r.size as f64 / 1048576.
                ),
            ),
            State::Ready(r, _) => (
                "Exit & Install",
                if busy {
                    "Stop recording or calibration first.".into()
                } else {
                    format!(
                        "Preview {} verified. MicFX will close and start setup.",
                        r.build
                    )
                },
            ),
            State::Note(text) => ("Check for Updates", text.to_string()),
            State::Idle => ("Check for Updates", "GitHub · newbeeta/MicFX".into()),
        };
        let a = r(292., 596., 194., 40.);
        let blocked = self.job.is_some() || (busy && matches!(self.state, State::Ready(..)));
        c.rect(a, 9, if blocked { M } else { W });
        c.button_text(
            a,
            if self.job.is_some() {
                if matches!(self.state, State::Available(_)) {
                    "Downloading…"
                } else {
                    "Checking…"
                }
            } else {
                label
            },
        );
        c.text(508., 621., status, 14., M);
        if !blocked && c.click(a, label) {
            #[cfg(windows)]
            match &self.state {
                State::Ready(release, path) => {
                    use std::{io::Read, os::windows::fs::OpenOptionsExt};
                    // Hold a read-only handle through launch to prevent replacement after verification.
                    let file = std::fs::OpenOptions::new()
                        .read(true)
                        .share_mode(1)
                        .open(path);
                    let valid = file.as_ref().is_ok_and(|f| {
                        let mut bytes = Vec::new();
                        f.take(release.size as u64 + 1)
                            .read_to_end(&mut bytes)
                            .is_ok()
                            && verified(&bytes, release)
                    });
                    if !valid {
                        self.state = State::Note("Installer changed. Please check again.");
                        return;
                    }
                    if std::process::Command::new(path)
                        .arg("/MICFXUPDATE")
                        .spawn()
                        .is_ok()
                    {
                        *quit = true
                    } else {
                        self.state = State::Note("Could not launch setup. Please retry.")
                    }
                }
                _ => {
                    let task = if let State::Available(r) = &self.state {
                        State::Available(r.clone())
                    } else {
                        State::Idle
                    };
                    let (tx, rx) = mpsc::channel();
                    self.job = Some(rx);
                    std::thread::spawn(move || {
                        let _ = tx.send(perform(task));
                    });
                }
            }
            #[cfg(not(windows))]
            let _ = quit;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn preview_only_and_integrity() {
        let mut data = json!([{"draft":false,"tag_name":"v9.0.0"},{"draft":false,"tag_name":"native-preview-9"},{"draft":true,"tag_name":"native-preview-11"}]);
        assert!(candidate(&data).unwrap().is_none());
        let bytes = b"MZpreview";
        data.as_array_mut().unwrap().push(json!({"draft":false,"tag_name":"native-preview-10","assets":[{"state":"uploaded","browser_download_url":"https://github.com/newbeeta/MicFX/releases/download/native-preview-10/MicFX-Setup.exe","size":bytes.len(),"digest":format!("sha256:{:x}",Sha256::digest(bytes))}]}));
        let r = candidate(&data).unwrap().unwrap();
        assert!(r.url.ends_with("/MicFX-Setup.exe"));
        let _available = State::Available(r.clone());
        let ready = State::Ready(r.clone(), PathBuf::from("MicFX-Setup.exe"));
        assert!(matches!(ready,State::Ready(_,p) if p.ends_with("MicFX-Setup.exe")));
        assert!(verified(bytes, &r));
        assert!(!verified(b"MZchanged", &r));
        data[3]["assets"][0]["digest"] = Value::Null;
        assert!(candidate(&data).is_err());
    }
}
