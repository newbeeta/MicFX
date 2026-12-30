MicFX 0.7.0 Beta | Windows 10/11 x64
=====================================
Pilih salah satu paket. Keduanya membutuhkan Microsoft Edge WebView2 Runtime.
Aplikasi ini belum ditandatangani secara digital. WebView2Loader.dll adalah
pemuat, bukan runtime. Bila runtime belum tersedia gunakan Evergreen Runtime
dari https://developer.microsoft.com/microsoft-edge/webview2/

Portable
Ekstrak seluruh ZIP ke folder baru yang dapat ditulis. Buka MicFX.exe.
Biarkan WebView2Loader.dll dan portable.flag di folder yang sama. Data sesi
ada di Data/state.json. Untuk mencoba pengaturan lama, tutup kedua versi
lalu salin state.json ke Data versi baru. Simpan salinan asli.

Installer
Tutup versi lama lewat Exit. Cadangkan %LOCALAPPDATA%\MicFX\state.json
sebelum memperbarui. Ekstrak paket lalu jalankan MicFX-Setup.exe.
Lokasi awal instalasi %LOCALAPPDATA%\Programs\MicFX.

Mulai
1. Pilih mikrofon fisik di kiri bawah. Default Communications mengikuti
   perangkat komunikasi Windows. Izinkan akses mic untuk aplikasi desktop.
2. Klik Record untuk merekam WAV stereo 48 kHz. Klik lagi untuk berhenti.
   Folder awal Documents\MicFX\Recordings. Periksa Settings > Recording.
3. Gunakan headphone dengan volume rendah. Klik ikon headphone untuk
   mengaktifkan monitor. Pilih Monitor Device di Settings > Audio Devices.
   Jangan memonitor lewat speaker di dekat mikrofon karena risiko feedback.
4. Virtual Mic tanpa VB-CABLE masih dalam pengembangan. Installer ini
   hanya memasang aplikasi. Driver MicFXAudio.sys di paket pengembangan
   belum ditandatangani Microsoft dan belum siap dipasang. Jangan ubah
   keamanan Windows. Saat driver tidak tersedia, rekaman dan Monitor
   tetap bisa digunakan. Tidak ada audio langsung ke Discord atau OBS
   melalui Virtual Mic sampai driver terpasang dan berfungsi.
   Settings > Audio Devices menampilkan status Virtual Mic. MicFX hanya
   mengirim audio jika satu pasangan MicFX Virtual Audio terdeteksi dan
   input fisik tersedia. Jika pasangan ada, pengiriman aktif secara
   default dan dapat dimatikan di sini. Pilih sisi mikrofon MicFX di
   aplikasi tujuan. Jangan jadikan sisi playback sebagai speaker default.
   Build eksperimen ini menggantikan pilihan kabel virtual versi 0.6.2.
5. Tombol X secara default menyembunyikan aplikasi ke tray. Audio termasuk
   rekaman tetap berjalan. Klik kanan ikon tray atau buka Settings > Exit
   MicFX untuk keluar. Gunakan Exit sebelum mengganti versi.

Efek
• Pilih tab di sidebar. Klik judul besar di atas kontrol untuk bypass
  seluruh tab. Klik lagi untuk mengaktifkan kembali. Warna abu-abu = bypass.
• Tahan ] untuk perbandingan sementara saat jendela MicFX aktif. Lepaskan
  untuk memulihkan kondisi sebelumnya. Pindah tab atau kehilangan fokus
  juga mengakhiri perbandingan. Ganti tombol di Settings > Shortcuts & Alerts.
  Shortcut mute global awal Ctrl + Shift + M. Tombol power utama melewatkan
  semua efek. Record, mute dan monitor tetap tersedia.
• Mode EQ saling eksklusif. Vocal 15, Graphic 31, Parametric 1–16 band.
  Klik ganda di area kosong grafik Parametric untuk menambah titik, klik
  kanan titik untuk menghapus, geser untuk Hz/dB, gulir untuk Q. Pilih
  jenis filter di atas grafik. Gain tidak berlaku untuk pass dan notch.
  Spectrum menampilkan sinyal hasil proses. Reset di kanan bawah berlaku
  pada tab aktif dan pada mode aktif untuk EQ.
• Klik nama preset. Neutral memberi titik awal datar. Simpan perubahan
  factory dengan Save new. Ikon simpan menimpa preset pribadi yang aktif.
  Jumlah preset pribadi tidak dibatasi lima lagi. Bintang berarti setelan
  berbeda dari preset. Dengan Remember Last Preset aktif, perubahan terakhir
  dipulihkan tanpa menimpa preset. Bypass tab adalah preferensi sesi terpisah.
• Smart Calibration dimulai manual. Matikan Monitor, hentikan rekaman,
  aktifkan FX, matikan mute dan pulihkan tab yang di-bypass. Pilih profil,
  diam 5 detik, bicara normal 10 detik lalu lebih lantang 5 detik.
  Selama proses, jalur virtual yang sudah aktif tetap membawa suara langsung.
  Sampel disimpan sementara di RAM. Original dan Enhanced memutar bagian
  15 detik terakhir ke Monitor Device. Apply Settings mengubah setelan sesi.
  Save as Preset membuka dialog simpan. Hasil rekomendasi berbasis level
  ruang, ucapan dan puncak. EQ dan warna suara memakai profil yang dipilih.
  Periksa kembali volume dan potensi clipping sebelum live.

Batas pengujian
Engine Rust, antarmuka lokal WebView2, audio WASAPI. Driver eksperimental
terpisah dari aplikasi. Pengujian otomatis menggunakan sinyal sintetis serta
Chromium dengan host tiruan. Instalasi dan startup Windows, tray, hotkey
global, output virtual, mic fisik, audio Bluetooth dan kualitas kalibrasi
belum diverifikasi pada perangkat asli. Waktu transisi 30 ms tidak menjamin
semua efek dengan latensi berbeda terdengar mulus. Jika gagal memulai,
cek startup.log dan startup-error.txt di folder data. Pembaruan manual.
