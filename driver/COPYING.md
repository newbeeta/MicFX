# MicFX Virtual Audio 0.7.0 development build

Derived from the RadioVoice virtual audio driver by the RadioVoice contributors.
https://github.com/doctorspider42/radio-voice/tree/fb63b056b87c392a776922bc3f84e970d29a83fa/driver
GPL-3.0-or-later. The full licence is in LICENSE. The driver is a separate kernel program. The MicFX app uses standard WASAPI.

Changes made 2026-12-30 include the adapter identity, names and hardware ID, minimum Windows build 19041 for ExAllocatePool2, descriptor storage to support Clang, driver entry via the stack cookie initializer, build script, and a user-mode test harness. Microsoft SDK and WDK files are not included.

## Build and test

On a Windows x64 development PC with Visual Studio C++ and SDK/WDK 10.0.26100 installed, run build.ps1 -Configuration Release from this directory using PowerShell. The build script produces the unsigned SYS and INF in build/Release. For the supplied binary we used Clang/LLD 19 targeting x64 MSVC with Microsoft SDK and WDK NuGet 10.0.26100.6584 and case-normalized include filenames on Linux. See build-clang.sh. The unsigned binary is for inspection, not installation.

On a C++17 host run g++ -std=c++17 -O2 ring_test.cpp -o ring_test and run the resulting executable. This tests real ring logic with single-threaded memory and lock substitutes. It cannot check DPC scheduling, concurrency, loading, endpoint naming or audio quality.

## Release gate

A signed catalog and live Windows verification are missing. The app installer does not stage this driver. Do not disable Windows security controls. Before deployment, have a qualified publisher review, build and validate the driver using the Windows Driver Kit including InfVerif, generate the catalog with Inf2Cat, complete Microsoft hardware signing and verify the returned package with SignTool. The root hardware ID is ROOT\MicFXAudio. A future installer must create a single root device instance and bind the signed INF, support rollback and remove only that instance on uninstall.

On a dedicated test machine verify render and capture appear under the MicFX Virtual Audio adapter. Keep physical speakers and mic as defaults. Check 48 kHz stereo, no output with an empty ring, FX on/off, mute, monitor isolation, app shutdown, suspend/resume, device removal and reopening. Check the captured waveform in a second app. Never route system playback into the virtual adapter as that audio could reach the microphone.
