<p align="center">
  <img src="docs/micfx.png" alt="MicFX waveform logo" width="96" height="96">
</p>
<h1 align="center">MicFX</h1>

<p align="center">
  <strong>Real-time microphone effects for Windows</strong><br>
  Shape your voice for live calls, streams and recordings.
</p>
<p align="center">
  <a href="#download"><strong>Download</strong></a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="README.txt">User guide</a> ·
  <a href="CONTRIBUTING.md">Contribute</a> ·
  <a href="#bahasa-indonesia">Bahasa Indonesia</a>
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

**[MicFX for Windows x64](https://github.com/newbeeta/MicFX/releases/latest)** · [All releases](https://github.com/newbeeta/MicFX/releases)

**[Download Windows installer (.exe)](https://github.com/newbeeta/MicFX/releases/latest/download/MicFX-Installer.exe)**

Check for updates in **Settings → Help → Check for Updates**. Exit the old beta before opening the native app. They install separately.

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

---

## Bahasa Indonesia

**MicFX mengolah suara mikrofon secara langsung di Windows.** Gunakan preset **Deep Clear Voice**, coba **Smart Calibration**, atau buat preset sendiri. Saat jendela MicFX aktif, tahan <kbd>]</kbd> untuk membandingkan suara dengan dan tanpa efek pada panel yang sedang dibuka.

Nama kontrol tetap dalam bahasa Inggris. Pilih penjelasan berbahasa Indonesia melalui **Settings → General → Tooltip Language**.

### Unduh dan mulai

**[Unduh installer Windows (.exe)](https://github.com/newbeeta/MicFX/releases/latest/download/MicFX-Installer.exe)**

Buka **Settings → Help → Check for Updates** untuk memperbarui aplikasi. Tutup Beta lama sebelum menjalankan versi native. Keduanya terpasang secara terpisah.

> [!IMPORTANT]
> **Output mikrofon virtual bawaan MicFX masih menggunakan [VB-CABLE](https://vb-audio.com/Cable/), driver pihak ketiga dari VB-Audio.** Centang VB-CABLE saat instalasi untuk mengirim suara ke Discord, OBS, atau Zoom. Lewati opsi ini kalau drivernya sudah terpasang atau kamu hanya ingin merekam dan mendengarkan suara lewat headphone.

1. Jalankan **MicFX-Installer.exe**. Versi native menggunakan egui.
2. Pilih mikrofon fisik di kiri bawah. Pertahankan speaker yang biasa kamu gunakan sebagai perangkat pemutaran Windows.
3. Mulai dari **Neutral**, lalu coba **Deep Clear Voice**. Klik tombol daya untuk membandingkan hasilnya dengan suara asli.
4. Klik **Record** untuk merekam WAV. Untuk mendengar suara sendiri, gunakan headphone dengan volume rendah.

**Untuk Discord, OBS, atau Zoom**, restart Windows setelah memasang VB-CABLE. Di **Settings → Audio Devices**, pilih **CABLE Input** pada **Output Device** dan aktifkan **Virtual Mic**. MicFX mengirim suara ke **CABLE Input**. Pilih **CABLE Output** sebagai mikrofon di aplikasi tujuan, atau **Microphone (MicFX)** jika sudah diganti namanya.

Kalau sudah memakai Voicemeeter atau Virtual Audio Cable, pilih input virtualnya di **Output Device** dan gunakan output pasangannya di aplikasi tujuan. MicFX mengingat pilihanmu dan menghentikan pengiriman jika perangkat terputus.

Aplikasi dan installer native belum ditandatangani secara digital. Pengujian langsung pada perangkat Windows masih diperlukan. Driver eksperimental MicFX tidak disertakan dalam installer.

### Kontrol suara

- **Equalizer** menyediakan Vocal, Graphic, dan Parametric EQ. Hanya satu mode aktif dalam satu waktu.
- **Dynamics** dan **Restoration** membantu mengendalikan lonjakan volume, derau latar, dan bunyi desis.
- **Enhancement**, **Space**, dan **Voice FX** mengatur karakter suara dan suasana ruang.
- **Smart Calibration** mengukur suara ruangan dan dua tingkat volume bicara selama 20 detik. Dengarkan hasilnya sebelum diterapkan.
- **My Presets** menyediakan **Save New**, **Export**, dan **Import**. Bintang menandai perubahan yang belum disimpan.

Di **Restoration → Noise Control**, pilih **AI Gaming** untuk respons cepat atau **AI Quality** untuk meredam derau lebih kuat. Atur **Ultra Low Latency** secara terpisah di **Settings → Performance**. Jika audio patah-patah, coba **Low Latency**.

Gunakan **Ctrl + Alt + M** untuk mute, **Ctrl + Alt + N** untuk FX Power dan **Ctrl + Alt + B** untuk monitor. Ubah shortcut di **Settings → Shortcuts & Alerts**. Secara bawaan, tombol X menyembunyikan aplikasi ke tray. Pilih **Settings → Exit MicFX** untuk menghentikan pemrosesan.

### Lisensi

**Hak cipta © 2026 MicFX.** [MicFX Freeware License v1.0](LICENSE) mengizinkan penggunaan gratis untuk keperluan pribadi dan profesional, termasuk konten yang menghasilkan uang. Kamu boleh mempelajari kode dan menguji modifikasi secara pribadi. Penjualan ulang, penggantian merek, distribusi modifikasi di luar proses kontribusi yang diizinkan, serta pemakaian kode dalam produk komersial memerlukan izin tertulis.

[Driver eksperimental](driver/COPYING.md) tetap memakai GPL-3.0-or-later. Komponen pihak ketiga memiliki ketentuan sendiri. Periksa [lisensi VB-Audio](https://vb-audio.com/Services/licensing.htm) untuk penggunaan profesional.

[Panduan lengkap dua bahasa](README.txt) · [Semua rilis](https://github.com/newbeeta/MicFX/releases)
