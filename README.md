<p align="center">
  <img src="docs/micfx.png" alt="MicFX waveform logo" width="96" height="96">
</p>
<h1 align="center">MicFX 1.0 Beta</h1>

<p align="center">
  <strong>Real-time microphone effects for Windows</strong><br>
  Shape your voice for live calls, streams and recordings.
</p>
<p align="center">
  <a href="#download"><strong>Download</strong></a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="README.txt">User guide</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>
<p align="center">
  <a href="https://github.com/newbeeta/MicFX/actions/workflows/windows.yml"><img src="https://github.com/newbeeta/MicFX/actions/workflows/windows.yml/badge.svg?branch=main" alt="Windows build"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Freeware-087fea" alt="License Freeware"></a>
  <img src="https://img.shields.io/badge/Free_to_Use-100%25-238636" alt="Free to use">
  <a href="LICENSE"><img src="https://img.shields.io/badge/Source-Available-555555" alt="Source available"></a>
  <img src="https://img.shields.io/badge/Built_with-Rust-087fea" alt="Built with Rust">
  <img src="https://img.shields.io/badge/Windows-10_%2F_11_x64-087fea" alt="Windows 10 and 11 x64">
</p>

MicFX processes your microphone locally using Rust and WASAPI. Start with **Deep Clear Voice**, run **Smart Calibration** or build a preset from scratch. Hold <kbd>]</kbd> while MicFX is focused to hear what the current panel changes.

The interface uses English control names. Choose English or Indonesian tooltips in **Settings → General**.

![MicFX showing the Deep Clear Voice preset, live waveform and Vocal EQ](docs/equalizer.png)

## Download

**[MicFX 1.0 Beta · Build 20 for Windows x64](https://github.com/newbeeta/MicFX/releases/latest)** · [All releases](https://github.com/newbeeta/MicFX/releases)

**[Download Windows installer (.exe)](https://github.com/newbeeta/MicFX/releases/latest/download/MicFX-Installer.exe)**

Check for updates in **Settings → Help → Check for Updates**. Close MicFX before installing. Build 20 appears as 0.7.2.20 in Windows setup.

> [!IMPORTANT]
> **The default virtual microphone output uses [VB-CABLE](https://vb-audio.com/Cable/), a third-party driver by VB-Audio.** Select the optional VB-CABLE component during setup to send processed audio to Discord, OBS or Zoom. Skip it if already installed or if you only record locally or monitor through headphones.

MicFX uses egui. The native app and installer are unsigned. Live Windows hardware testing is pending. The experimental MicFX driver is not included in the installer.

## Getting started

1. Run **MicFX-Installer.exe**.
2. Choose your physical microphone at the bottom left. Keep your usual speakers as the Windows playback device.
3. Select **Neutral** and speak. Try **Deep Clear Voice**, then toggle FX Power to compare.
4. Click **Record** to save a WAV file or use headphones to monitor at low volume.

**For Discord, OBS or Zoom**, restart Windows after installing VB-CABLE. In **Settings → Audio Devices**, select **CABLE Input** under **Output Device** and enable **Virtual Mic**. MicFX sends your voice to **CABLE Input**. Select **CABLE Output** as the microphone in the receiving app. If you renamed it, select **Microphone (MicFX)**.

Already using Voicemeeter or Virtual Audio Cable? Choose its virtual input under **Output Device** and route the matching output to your voice app. MicFX remembers your selection and pauses transmission if it disconnects.

VB-CABLE is a donationware, all participations are welcome. [Support VB-Audio](https://www.vb-cable.com/).

## Voice controls

| Control | What it does |
| --- | --- |
| Equalizer | Switch between Vocal, Graphic and Parametric EQ. One mode runs at a time. |
| Dynamics & Restoration | Control peaks, reduce background noise and soften sharp consonants. |
| Enhancement, Space & Voice FX | Add warmth, room ambience or a different vocal character. |
| Smart Calibration | Measure room noise and two speaking levels in 20 seconds. Preview before applying. |
| My Presets | Save a personal copy, export settings or import a .micfx file. A star marks edits. |

In **Restoration → Noise Control**, choose **AI Gaming** for fast response or **AI Quality** for stronger noise suppression. You can set **Ultra Low Latency** separately in **Settings → Performance**. If audio breaks up, try **Low Latency**.

Use **Ctrl + Alt + M** for mute, **Ctrl + Alt + N** for FX Power and **Ctrl + Alt + B** for monitoring. Change the shortcut under **Settings → Shortcuts & Alerts**. Closing the window sends MicFX to the tray by default. Choose **Settings → Exit MicFX** to stop processing.

## License

**Copyright © 2026 MicFX.** The [MicFX Freeware License v1.0](LICENSE) permits free personal and professional use, including monetized content. You can study the source and make private test builds. Resale, rebranding, distributing modifications outside the permitted contribution process and incorporating the code into commercial products require written permission.

The [experimental driver](driver/COPYING.md) remains GPL-3.0-or-later. Third-party components have separate terms. Check [VB-Audio licensing](https://vb-audio.com/Services/licensing.htm) for professional deployments.

[Build from source](BUILD.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Third-party notices](NOTICE.txt) · [Experimental driver license](driver/LICENSE)
