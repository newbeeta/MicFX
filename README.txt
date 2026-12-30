MicFX 0.7.1 Beta  |  Windows 10/11 x64
ENGLISH
=======

MicFX Freeware License v1.0 | Copyright © 2026 Azka Hanif
Free for personal and professional use, including monetized content.
See LICENSE for the full terms and NOTICE.txt for third-party notices.

Use MicFX to process your microphone, record WAV files and send your voice
to other apps. For recording or headphone monitoring alone, skip VB-CABLE.

1. Install MicFX
----------------
Close any running copy with Settings > Exit MicFX. Back up your presets
before upgrading. Both editions require Microsoft Edge WebView2 Runtime.
https://developer.microsoft.com/microsoft-edge/webview2/

Setup edition
  Extract the ZIP and run MicFX-Setup.exe. For a virtual microphone, select
  "Virtual Microphone Driver - VB-CABLE by VB-Audio" under Components.
  Skip this option if the standard VB-CABLE is already installed.
  Approve the administrator prompt for VB-Audio, choose Install Driver
  and restart Windows after installation. If offered Remove Driver, cancel
  and check the existing cable first. Removing MicFX leaves VB-CABLE installed.

Portable edition
  Extract the entire ZIP to a writable folder. Keep WebView2Loader.dll and
  portable.flag next to MicFX.exe. For a virtual microphone, install the
  standard Windows VB-CABLE from https://vb-audio.com/Cable/ separately.
  Extract its ZIP, run VBCABLE_Setup_x64.exe as administrator, choose
  Install Driver and restart Windows. Open MicFX.exe.

2. Connect your microphone
--------------------------
  • In Windows, keep your usual speakers or Bluetooth speaker as playback
    output. Set the physical microphone as the communications input.
    Allow desktop apps to access the microphone.
  • In MicFX, use the lower-left selector to choose the physical microphone,
    for example your 3.5 mm headset mic. Leave Monitor off for now.
  • Open Settings > Audio Devices. Switch Virtual Mic on when VB-CABLE
    appears. MicFX remembers this choice and sends audio to CABLE Input.
  • Select CABLE Output as the microphone in Discord, Zoom or your game.
    In OBS, add an Audio Input Capture source and select CABLE Output.
    Keep headphones or speakers selected for playback in the receiving app.

Why the names look reversed
  CABLE Input receives audio from MicFX. CABLE Output delivers that audio
  to the receiving app. Any other program playing into CABLE Input can
  also be heard there. Never use it as the Windows default speaker.

Optional display name — Microphone (MicFX)
  Press Win + R, enter mmsys.cpl and press Enter. On the Recording tab,
  open CABLE Output > Properties > General. Replace the name at the top
  with Microphone (MicFX) and click OK. Leave CABLE Input unchanged.
  Reopen your voice app and reselect the renamed microphone. Some apps
  also show the VB-Audio device name. The change applies across Windows.
  To undo it, enter CABLE Output in the same field.

3. Check your sound
-------------------
  Select Neutral, speak and watch the input meter in the receiving app.
  Switch to Deep Clear Voice and compare with FX Power on and off.
  Mute MicFX. If your voice still comes through, check for a second
  physical mic source in the receiving app. Unmute before going live.

  FX Power on   Processed microphone
  FX Power off  Original microphone, with recording and monitoring available
  Mute          Silence from MicFX while the recording timer keeps running
  Monitor       Listen on headphones chosen in Settings > Audio Devices
  Record        Click once to start and again to stop a 48 kHz stereo WAV

  Start monitoring at low volume. Use headphones to avoid feedback.
  Choose the WAV format and folder in Settings > Recording.
  The default folder is Documents\MicFX\Recordings.

4. Presets, effects and calibration
----------------------------------
  Click the preset name. Under My Presets, the three buttons share one row.
  + Save New    Save current settings as a personal preset.
  Export        Write the current settings, including unsaved edits, to
                a .micfx file. This does not overwrite the saved preset.
  Import        Open a .micfx file smaller than 128 KiB and name the copy.

  A star marks edits. The save icon updates the selected personal preset.
  The pencil renames it and the trash icon deletes it. Factory presets
  stay unchanged. Remember Last Preset restores the last session and
  keeps unsaved edits marked with a star.

  Only one EQ mode runs at a time. Start with Vocal EQ. In Parametric,
  double-click empty space to add a band, drag to adjust frequency and
  gain, scroll to change Q and right-click a point to remove it.
  Click an effect panel heading to bypass that panel. Hold ] while MicFX
  has focus to compare, then release. Ctrl + Shift + M toggles global
  mute by default. Change shortcuts in Settings > Shortcuts & Alerts.

  For Smart Calibration, stop recording, turn Monitor off, enable FX,
  unmute and restore bypassed panels. Choose a profile and press Start
  Calibration. Stay quiet for 5 seconds, speak normally for 10 seconds,
  then more loudly for 5 seconds. Compare Original and Enhanced using
  headphones. Choose Apply Settings or Save as Preset.

5. Troubleshooting
------------------
  Driver unavailable    Restart Windows after installing the standard
                        VB-CABLE. Check for CABLE Input on Playback and
                        CABLE Output on Recording in mmsys.cpl. Enable
                        both. Keep the playback name CABLE Input.
  No voice              Check the physical mic, Virtual Mic, mute and the
                        receiving app's input. Keep MicFX running.
  Echo or double voice  Turn off Monitor and duplicate input sources.
  Music gets quieter    In mmsys.cpl > Communications, try Do nothing.
                        Check your voice app's attenuation settings too.
  Shortcut conflict     Free the shortcut and click Retry, or change it.

By default X hides MicFX in the tray. Settings > Exit MicFX stops the
audio stream. MicFX mute affects only audio sent by MicFX.
Session backups — installed %LOCALAPPDATA%\MicFX\state.json
                  portable  Data\state.json
Completely exit MicFX before copying session files.

VB-CABLE by VB-Audio • https://www.vb-cable.com/
VB-CABLE is a donationware, all participations are welcome.
Licensing and support • https://vb-audio.com/Services/licensing.htm

=======================================================================

MicFX 0.7.1 Beta  |  Windows 10/11 x64
BAHASA INDONESIA
================

MicFX Freeware License v1.0 | Hak cipta © 2026 Azka Hanif
Gratis untuk penggunaan pribadi dan profesional, termasuk konten berbayar.
Lihat LICENSE untuk ketentuan lengkap dan NOTICE.txt untuk komponen pihak ketiga.

MicFX mengolah suara mikrofon, merekam file WAV, dan mengirim suara ke
aplikasi lain. Kalau hanya ingin merekam atau mendengarkan suara lewat
headphone, kamu bisa melewati instalasi VB-CABLE.

1. Pasang MicFX
---------------
Tutup versi lama lewat Settings > Exit MicFX. Cadangkan preset sebelum
memperbarui aplikasi. Kedua versi memerlukan Microsoft Edge WebView2 Runtime.
https://developer.microsoft.com/microsoft-edge/webview2/

Versi installer
  Ekstrak ZIP dan jalankan MicFX-Setup.exe. Untuk mikrofon virtual, centang
  "Virtual Microphone Driver - VB-CABLE by VB-Audio" di halaman Components.
  Lewati pilihan ini jika VB-CABLE standar sudah terpasang.
  Izinkan akses administrator untuk VB-Audio, pilih Install Driver, lalu
  restart Windows setelah pemasangan. Jika muncul pilihan Remove Driver,
  batalkan dan cek kabel yang sudah terpasang. Menghapus MicFX tidak
  menghapus VB-CABLE.

Versi portable
  Ekstrak seluruh ZIP ke folder yang bisa ditulisi. Simpan WebView2Loader.dll
  dan portable.flag di folder yang sama dengan MicFX.exe. Untuk mikrofon
  virtual, unduh VB-CABLE standar Windows dari https://vb-audio.com/Cable/
  secara terpisah. Ekstrak ZIP, jalankan VBCABLE_Setup_x64.exe sebagai
  administrator, pilih Install Driver, lalu restart Windows. Buka MicFX.exe.

2. Hubungkan mikrofon
---------------------
  • Di Windows, pertahankan speaker biasa atau speaker Bluetooth sebagai
    perangkat pemutaran. Gunakan mikrofon fisik sebagai input komunikasi.
    Izinkan aplikasi desktop mengakses mikrofon.
  • Di MicFX, klik pemilih perangkat di kiri bawah dan pilih mikrofon
    fisik, misalnya mikrofon headset 3,5 mm. Biarkan Monitor mati dulu.
  • Buka Settings > Audio Devices. Aktifkan Virtual Mic saat VB-CABLE
    muncul. MicFX mengingat pilihan ini dan mengirim suara ke CABLE Input.
  • Di Discord, Zoom, atau game, pilih CABLE Output sebagai mikrofon.
    Di OBS, tambahkan sumber Audio Input Capture lalu pilih CABLE Output.
    Untuk mendengar suara aplikasi, tetap pilih headphone atau speaker.

Kenapa namanya seperti terbalik?
  CABLE Input menerima suara dari MicFX. CABLE Output meneruskan suara itu
  ke aplikasi tujuan. Suara dari aplikasi lain yang dikirim ke CABLE Input
  juga bisa ikut terdengar. Jangan jadikan CABLE Input sebagai speaker
  utama Windows.

Nama tampilan opsional — Microphone (MicFX)
  Tekan Win + R, ketik mmsys.cpl lalu tekan Enter. Di tab Recording, buka
  CABLE Output > Properties > General. Ganti nama di kolom paling atas
  menjadi Microphone (MicFX) lalu klik OK. Biarkan nama CABLE Input tetap.
  Buka kembali aplikasi tujuan dan pilih ulang mikrofon yang sudah diganti
  namanya. Beberapa aplikasi juga menampilkan nama perangkat VB-Audio.
  Perubahan berlaku di seluruh Windows. Untuk mengembalikan nama semula,
  ketik CABLE Output di kolom yang sama.

3. Cek suara
------------
  Pilih Neutral, bicara, lalu perhatikan meter input di aplikasi tujuan.
  Pilih Deep Clear Voice dan bandingkan saat FX Power aktif dan mati.
  Aktifkan Mute di MicFX. Jika suara masih masuk, cek apakah aplikasi
  tujuan juga memakai mikrofon fisik sebagai sumber kedua. Matikan Mute
  sebelum mulai siaran.

  FX Power aktif   Suara mikrofon yang sudah diproses
  FX Power mati    Suara asli mikrofon, Record dan Monitor tetap tersedia
  Mute             Suara dari MicFX hening, durasi rekaman tetap berjalan
  Monitor          Dengarkan lewat headphone di Settings > Audio Devices
  Record           Klik untuk mulai dan klik lagi untuk mengakhiri
                   rekaman WAV stereo 48 kHz

  Mulai dengan volume monitor rendah. Gunakan headphone agar suara dari
  speaker tidak masuk kembali ke mikrofon. Pilih format WAV dan lokasi
  penyimpanan di Settings > Recording.
  Folder awal rekaman adalah Documents\MicFX\Recordings.

4. Preset, efek, dan kalibrasi
-----------------------------
  Klik nama preset. Di My Presets, ketiga tombol berada dalam satu baris.
  + Save New    Simpan pengaturan saat ini sebagai preset pribadi.
  Export        Simpan pengaturan saat ini, termasuk perubahan yang belum
                disimpan, ke file .micfx. Preset yang tersimpan tetap utuh.
  Import        Buka file .micfx di bawah 128 KiB dan beri nama salinannya.

  Bintang menandai perubahan. Ikon simpan memperbarui preset pribadi yang
  dipilih. Ikon pensil mengganti nama dan ikon tempat sampah menghapus
  preset. Preset bawaan tetap utuh. Remember Last Preset memulihkan sesi
  terakhir beserta tanda bintang untuk perubahan yang belum disimpan.

  Hanya satu mode EQ yang aktif. Mulai dengan Vocal EQ. Di Parametric,
  klik dua kali area kosong untuk menambah band, geser titik untuk mengatur
  frekuensi dan gain, gulir untuk mengubah Q, lalu klik kanan untuk menghapus.
  Klik judul panel efek untuk melewati pemrosesan di panel itu saja.
  Saat jendela MicFX aktif, tahan ] untuk membandingkan lalu lepaskan.
  Shortcut awal untuk mute global adalah Ctrl + Shift + M. Ubah melalui
  Settings > Shortcuts & Alerts.

  Untuk Smart Calibration, hentikan rekaman, matikan Monitor, nyalakan FX,
  matikan Mute, dan aktifkan kembali panel yang di-bypass. Pilih profil
  lalu tekan Start Calibration. Diam 5 detik, bicara normal 10 detik,
  kemudian lebih lantang 5 detik. Bandingkan Original dan Enhanced lewat
  headphone. Pilih Apply Settings atau Save as Preset.

5. Mengatasi masalah
--------------------
  Driver unavailable   Restart Windows setelah memasang VB-CABLE standar.
                       Di mmsys.cpl, cek CABLE Input pada tab Playback dan
                       CABLE Output pada tab Recording. Aktifkan keduanya.
                       Pertahankan nama perangkat pemutaran CABLE Input.
  Suara tidak masuk    Cek mikrofon fisik, Virtual Mic, Mute, dan input di
                       aplikasi tujuan. Pastikan MicFX tetap berjalan.
  Suara bergema        Matikan Monitor dan sumber mikrofon yang rangkap.
  Musik mengecil       Buka mmsys.cpl > Communications, coba Do nothing.
                       Cek juga pengaturan peredaman di aplikasi panggilan.
  Shortcut bentrok     Bebaskan shortcut lalu klik Retry atau ganti tombol.

Secara bawaan, X menyembunyikan MicFX ke tray. Settings > Exit MicFX
menghentikan pengiriman suara. Mute hanya memengaruhi suara dari MicFX.
Lokasi cadangan sesi — installer  %LOCALAPPDATA%\MicFX\state.json
                       portable   Data\state.json
Keluar sepenuhnya dari MicFX sebelum menyalin file sesi.

VB-CABLE dibuat oleh VB-Audio • https://www.vb-cable.com/
VB-CABLE merupakan donationware. Dukungan melalui donasi sangat dihargai.
Lisensi dan dukungan • https://vb-audio.com/Services/licensing.htm
