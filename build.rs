use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    let dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=assets");
    fs::copy("assets/ui.html", dir.join("ui.html")).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
        let o = dir.join(if msvc { "icon.res" } else { "icon.o" });
        let mut cmd = Command::new(if msvc {
            "rc.exe"
        } else if env::var("HOST").unwrap().contains("windows") {
            "windres"
        } else {
            "x86_64-w64-mingw32-windres"
        });
        if msvc {
            cmd.arg("/fo").arg(&o).arg("assets/icon.rc");
        } else {
            cmd.args(["-i", "assets/icon.rc", "-O", "coff", "-o"])
                .arg(&o);
        }
        assert!(cmd.status().unwrap().success());
        println!("cargo:rustc-link-arg={}", o.display());
    }
}
