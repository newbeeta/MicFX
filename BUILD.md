# MicFX 0.7.2 Native Preview

The Windows desktop client uses Rust, egui, glow and WASAPI. Native layout and controls are in src/shell.rs and src/skin.rs. Factory data is embedded from assets/native.json. This preview installs separately and reads state.json on first run, then writes native-state.json.

## Build on Windows x64

Use Rust stable 1.88 or later with the MSVC toolchain and Developer PowerShell for Visual Studio with Desktop development with C++ and the Windows SDK (rc.exe). Use NSIS 3 to package the installer.

```powershell
cargo test --release --locked
cargo build --release --locked
New-Item -ItemType Directory -Force dist
Copy-Item target\release\micfx.exe dist\MicFX.exe
Copy-Item README.txt,NOTICE.txt,LICENSE -Destination dist
makensis setup.nsi
Get-FileHash MicFX-Installer.exe
```

Use a clean staging folder. This build requires no WebView2 installation.

## Cross-compile the Windows executable on Linux

The packaged beta was built from Linux with Rust 1.88 and MinGW-w64. Install the x86_64 MinGW POSIX GCC and binutils packages, NSIS and zip. Ensure x86_64-w64-mingw32-windres and x86_64-w64-mingw32-gcc are in PATH.

```bash
rustup target add x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
cargo test --release --locked
cargo build --release --locked --target x86_64-pc-windows-gnu
mkdir -p dist
cp target/x86_64-pc-windows-gnu/release/micfx.exe dist/MicFX.exe
cp NOTICE.txt README.txt LICENSE dist/
makensis setup.nsi
sha256sum MicFX-Installer.exe
```

## Verification

The native test suite uses synthetic audio and qa/patches.json. On Linux, cargo test also renders panels in a headless egui context using simulated OS services. Compare against the original Windows build manually before release.

Before stable release, test the installer, startup and uninstall on Windows x64. Check microphone permissions, USB reconnection, default communications switching, mute hotkey conflicts, tray, notifications and persistence. Test equal and distinct output and monitor devices with headphones at low volume. Verify no duplicate audio. Record WAV files with FX enabled, bypassed and muted, then inspect each bit depth. Check latency and dropouts in a longer session. Verify custom presets, import/export, settings navigation and preset switching. Sign release binaries before public distribution.


## VB-CABLE

The optional setup component embeds the original standard VB-CABLE pack 46 files in vendor/VBCABLE. Source https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip
Archive SHA-256 bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90.
VB-CABLE by VB-Audio, www.vb-cable.com. VB-CABLE is a donationware, all participations are welcome. See https://vb-audio.com/Services/licensing.htm for terms. The experimental MicFX driver is a separate project and is not installed.

## Native Preview updates

For the next release, increment BUILD in src/updates.rs and the version in setup.nsi and assets/icon.rc. Update the test fixture for the next build.
Publish a GitHub release in newbeeta/MicFX with a tag such as
`native-preview-10` and attach `MicFX-Installer.exe`. Include identical bytes
as `MicFX-Setup.exe` for clients using builds 7–9.
The client checks the 100 most recent release entries on demand, including
prereleases. It only offers a higher Native Preview number. It requires a
GitHub SHA-256 asset digest, compares the bytes after download and before
launch, and waits for the user to choose Exit & Install. This integrity
check does not provide publisher code signing. No API token is required.
