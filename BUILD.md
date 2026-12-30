# MicFX 0.7.1 Beta

Use the repository root as the working directory. Rust implements the Windows host, WASAPI streams, DSP and WAV writer. The interface is local HTML, CSS and JavaScript embedded in the executable and rendered by Microsoft Edge WebView2. Presets live in assets/state.js. See README.txt for runtime setup, audio routing and limitations.

## Build on Windows x64

Use Rust stable 1.88 or later with the MSVC toolchain and Developer PowerShell for Visual Studio with Desktop development with C++ and the Windows SDK (rc.exe). Use NSIS 3 to package the installer. Node.js 18 or later is only needed to regenerate assets/ui.html after changes to the interface. No npm install is required.

```powershell
node assets/gen.cjs
cargo test --release --locked
cargo build --release --locked
New-Item -ItemType Directory -Force dist
Copy-Item target\release\micfx.exe dist\MicFX.exe
Copy-Item README.txt,NOTICE.txt,LICENSE,vendor\WebView2Loader.dll -Destination dist
makensis setup.nsi
New-Item -ItemType File -Force dist\portable.flag
Compress-Archive -Path dist\* -DestinationPath MicFX-Portable.zip -Force
Compress-Archive -Path MicFX-Setup.exe -DestinationPath MicFX-Setup.zip -Force
```

Use a clean staging folder. The installer never copies portable.flag. The included GNU release uses the x64 loader shipped with webview2-com-sys 0.34.0. Both builds require the WebView2 Runtime installed separately.

## Cross-compile the Windows executable on Linux

The packaged beta was built from Linux with Rust 1.88 and MinGW-w64. Install the x86_64 MinGW POSIX GCC and binutils packages, NSIS and zip. Ensure x86_64-w64-mingw32-windres and x86_64-w64-mingw32-gcc are in PATH.

```bash
rustup target add x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
cargo test --release --locked
cargo build --release --locked --target x86_64-pc-windows-gnu
mkdir -p dist
cp target/x86_64-pc-windows-gnu/release/micfx.exe dist/MicFX.exe
cp vendor/WebView2Loader.dll NOTICE.txt README.txt LICENSE dist/
makensis setup.nsi
touch dist/portable.flag
(cd dist && zip -9 ../MicFX-Portable.zip MicFX.exe WebView2Loader.dll portable.flag NOTICE.txt README.txt LICENSE)
zip -9 MicFX-Setup.zip MicFX-Setup.exe
```

## Verification

The native test suite uses synthetic audio and qa/patches.json. For an optional UI test with mock devices, install Python Playwright and Chromium, then run `python qa/test_ui.py`. Set CHROMIUM to use a specific browser executable. Inspect screenshots and exported configurations under qa/results. Copy qa/results/patches.json to qa/patches.json after reviewing intentional changes.

Before stable release, test the installer, portable startup and uninstall on Windows x64. Check microphone permissions, USB reconnection, default communications switching, mute hotkey conflicts, tray, notifications and persistence. Test equal and distinct output and monitor devices with headphones at low volume. Verify no duplicate audio. Record WAV files with FX enabled, bypassed and muted, then inspect each bit depth. Check latency and dropouts in a longer session. Verify all five custom slots, import/export, settings navigation and preset switching. Sign release binaries before public distribution.


## VB-CABLE

The optional setup component embeds the original standard VB-CABLE pack 46 files in vendor/VBCABLE. Source https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip
Archive SHA-256 bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90.
VB-CABLE by VB-Audio, www.vb-cable.com. VB-CABLE is a donationware, all participations are welcome. See https://vb-audio.com/Services/licensing.htm for terms. The experimental MicFX driver is a separate project and is not installed.
