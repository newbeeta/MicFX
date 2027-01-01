const $=id=>document.getElementById(id)
const tabs=[
['ultra','Ultra Low Latency','12.9 ms estimated virtual mic latency at 48 kHz, with 3.4% DSP load and zero input dropouts on this setup. Devices and effects can change latency. Voice apps and virtual cables can add delay.','Estimasi latensi mikrofon virtual 12,9 ms pada 48 kHz, dengan beban DSP 3,4% dan tanpa input terputus pada perangkat ini. Hasil bergantung pada perangkat dan efek. Aplikasi suara dan kabel virtual bisa menambah jeda.'],
['eq','Equalizer','Shape your voice with Vocal EQ, Graphic or Parametric controls. Switch between A and B to compare two settings.','Atur karakter suara dengan Vocal EQ, Graphic, atau Parametric. Gunakan A dan B untuk membandingkan dua pengaturan.'],
['enhancement','Enhancement','Blend in Tube Saturation for warmth and use Vocal Presence to help speech stand out.','Tambahkan kehangatan dengan Tube Saturation dan gunakan Vocal Presence agar ucapan lebih menonjol.'],
['calibration','Calibration','Choose a voice profile, then let Smart Calibration listen to your room and voice for 20 seconds. Preview the result before saving.','Pilih profil suara, lalu biarkan Smart Calibration mengukur suara ruangan dan suaramu selama 20 detik. Dengarkan hasilnya sebelum menyimpan.']]
const faq=[
['How do I use MicFX?','Bagaimana cara menggunakan MicFX?',
'<b>1. Choose your microphone.</b> Select your physical mic at the bottom left. Speak and check that the waveform moves.<br><br><b>2. Shape your voice.</b> Unmute the mic, turn on FX Power and try Natural Clean. For a personalized setup, open Smart Calibration and follow the prompts for 20 seconds.<br><br><b>3. Listen or record.</b> Choose headphones under Settings → Audio Devices → Monitor Device, then click the headphone icon. To test a recording, click the red button, speak and click again to stop. Find the WAV file under Settings → Recording → Recording Location.',
'<b>1. Pilih mikrofon.</b> Pilih mikrofon fisik di pojok kiri bawah. Coba bicara dan pastikan gelombang suara bergerak.<br><br><b>2. Atur suara.</b> Pastikan mikrofon tidak di-mute, nyalakan FX Power, lalu coba preset Natural Clean. Untuk menyesuaikan efek dengan suaramu, buka Smart Calibration dan ikuti petunjuk selama 20 detik.<br><br><b>3. Dengarkan atau rekam.</b> Pilih headphone di Settings → Audio Devices → Monitor Device, lalu klik ikon headphone. Untuk tes rekaman, klik tombol merah, bicara, lalu klik lagi untuk berhenti. Lokasi file WAV bisa dilihat di Settings → Recording → Recording Location.'],
['How do I hide or change tooltips?','Bagaimana cara mengatur tips?',
'Go to <b>Settings → General</b> and switch <b>Show Tooltips</b> on or off. Choose English or Indonesian under <b>Tooltip Language</b>. Both preferences are saved automatically.',
'Buka <b>Settings → General</b> dan aktifkan atau matikan <b>Show Tooltips</b>. Pilih bahasa Inggris atau Indonesia di <b>Tooltip Language</b>. Kedua pilihan tersimpan otomatis.'],
['How do I use MicFX in Discord, Zoom or OBS?','Bagaimana cara memakai MicFX di Discord, Zoom, atau OBS?',
'Install VB-CABLE once and restart Windows. In MicFX, open <b>Settings → Audio Devices</b>, select <b>CABLE Input (VB-CABLE)</b> as Output Device and enable Virtual Mic. Keep MicFX running.<br><br>In Discord or Zoom, choose <b>VB-Audio Virtual Cable (CABLE Output)</b> as the microphone. In OBS, add Audio Input Capture and select CABLE Output. Keep your usual speakers or headphones for playback. Speak and check the input meter in the receiving app.',
'Pasang VB-CABLE sekali, lalu restart Windows. Di MicFX, buka <b>Settings → Audio Devices</b>, pilih <b>CABLE Input (VB-CABLE)</b> sebagai Output Device dan aktifkan Virtual Mic. Biarkan MicFX tetap berjalan.<br><br>Di Discord atau Zoom, pilih <b>VB-Audio Virtual Cable (CABLE Output)</b> sebagai mikrofon. Di OBS, tambahkan Audio Input Capture lalu pilih CABLE Output. Tetap gunakan speaker atau headphone untuk mendengarkan suara. Coba bicara dan periksa indikator input di aplikasi tujuan.'],
['How do I save my own preset?','Bagaimana cara menyimpan preset sendiri?',
'Adjust an effect, click the preset name at the top, click <b>+ Save New</b> under My Presets, enter a name and click Save. The built-in preset stays unchanged. Use Export to back up your preset and Import to load it again.',
'Atur efek, klik nama preset di bagian atas, klik <b>+ Save New</b> di My Presets, masukkan nama, lalu klik Save. Preset bawaan tetap sama. Gunakan Export untuk mencadangkan preset dan Import untuk memuatnya kembali.'],
['Which AI mode should I use?', 'Pilih mode AI yang mana?',
'In <b>Restoration → Noise Control</b>, choose AI Gaming for fast response or AI Quality for stronger noise suppression. Sudden sounds may get through in Gaming mode. Set Ultra Low Latency separately in <b>Settings → Performance</b>. If audio breaks up, switch to Low Latency.',
'Di <b>Restoration → Noise Control</b>, pilih AI Gaming untuk respons cepat atau AI Quality untuk meredam derau lebih kuat. Suara mendadak bisa lolos di mode Gaming. Atur Ultra Low Latency secara terpisah di <b>Settings → Performance</b>. Jika suara patah-patah, pilih Low Latency.'],
['What do the tray colors mean?', 'Apa arti warna ikon di tray?',
'Blue means effects are on, gray means off, red means muted and orange means disconnected. A red dot indicates recording. Hover to check Microphone and Effects status or right-click to change them. Ctrl + Alt + M toggles the mic, N toggles effects and B toggles monitoring with the same modifiers.',
'Biru berarti efek aktif, abu-abu berarti efek mati, merah berarti mikrofon dibisukan dan oranye berarti mikrofon terputus. Titik merah menandakan perekaman. Arahkan kursor ke ikon untuk melihat status atau klik kanan untuk mengubahnya. Tekan Ctrl + Alt bersama M untuk mikrofon, N untuk efek atau B untuk monitor.'],
['Can I recover an interrupted recording?', 'Bagaimana memulihkan rekaman yang terputus?',
'Keep the .micfx-pending file next to the recording. Select the folder in <b>Settings → Recording</b> and click Check now. MicFX saves recoverable audio in a separate .recovered.wav file and keeps the original.',
'Biarkan file .micfx-pending di samping rekaman. Pilih foldernya di <b>Settings → Recording</b> lalu klik Check now. MicFX menyimpan audio yang bisa dipulihkan ke file .recovered.wav terpisah. File asli tetap utuh.'],
['How do I update MicFX?','Bagaimana cara memperbarui MicFX?',
'Open Settings → Help → Check for Updates. Choose Download Update, stop recording, then select Exit &amp; Install. If you use the older beta, exit it and install the native version using the installer above.',
'Buka Settings → Help → Check for Updates. Pilih Download Update, hentikan rekaman, lalu klik Exit &amp; Install. Jika masih memakai Beta lama, tutup aplikasi itu dan pasang versi native dengan installer di atas.'],
['Do I need VB-CABLE?','Apakah harus memakai VB-CABLE?',
'Local recording and headphone monitoring work without a driver. To use MicFX in another app, choose a supported virtual device. If you already use Voicemeeter or Virtual Audio Cable, select its virtual input under Output Device. VB-CABLE by VB-Audio is donationware. <a href="https://vb-audio.com/Services/licensing.htm">Licensing and donations</a>.',
'Perekaman lokal dan monitor headphone bisa berjalan tanpa driver tambahan. Untuk aplikasi lain, gunakan perangkat virtual yang didukung. Jika sudah memakai Voicemeeter atau Virtual Audio Cable, pilih input virtualnya di Output Device. VB-CABLE dari VB-Audio adalah donationware. <a href="https://vb-audio.com/Services/licensing.htm">Lisensi dan donasi</a>.'],
['Why do I see CABLE In 16ch?','Kenapa ada CABLE In 16ch?',
'VB-CABLE adds a second playback device for multichannel audio. MicFX uses the standard CABLE Input. Keep your usual speakers as the Windows playback default.',
'VB-CABLE menambahkan perangkat pemutaran multikanal. MicFX memakai CABLE Input standar. Tetap gunakan speaker biasa sebagai output utama Windows.'],
['What gets recorded when I switch FX off?','Apa yang direkam saat FX mati?',
'Record follows FX Power. With effects on, it saves the processed voice. With effects off, it saves the original mic. Muting records silence while the timer continues. Use Ctrl + Alt + M to mute in Native Preview 9 or Ctrl + Shift + M in Beta 0.7.2.',
'Record mengikuti FX Power. Saat efek aktif, rekaman berisi suara hasil olahan. Saat efek mati, suara asli yang direkam. Mute merekam hening tanpa menghentikan durasi. Untuk mute, tekan Ctrl + Alt + M di Native Preview 9 atau Ctrl + Shift + M di Beta 0.7.2.'],
['Can I use MicFX for paid work?','Bolehkah MicFX dipakai untuk pekerjaan berbayar?',
'Yes. The <a href="https://github.com/newbeeta/MicFX/blob/main/LICENSE">MicFX Freeware License</a> allows professional use and monetized recordings. Third-party drivers have their own terms.',
'Boleh. <a href="https://github.com/newbeeta/MicFX/blob/main/LICENSE">Lisensi MicFX</a> mengizinkan penggunaan profesional dan monetisasi rekaman. Driver pihak ketiga punya ketentuan sendiri.']]
let bars=''
for(let i=0;i<96;i++){
 const h=4+(13+180*Math.sin(i*.057)**6+68*Math.sin(i*.109)**4)*(0.36+0.64*Math.cos(i*2.32)**2)
 bars+='<rect x="'+i*5+'" y="'+(180-h/2)+'" width="2.8" height="'+h+'" rx="1.4" fill="hsl('+(210+14*Math.sin(i/10))+' 98% 59%)"/>'
}
$('waves').innerHTML=('<svg viewBox="0 0 480 360" preserveAspectRatio="none">'+bars+'</svg>').repeat(2)
const elements=Array.from(document.querySelectorAll('[data-id]'),el=>[el,el.innerHTML])
let lang=0,active=0
try{lang=+(localStorage.getItem('micfx-language')==='id')}catch{}
const requestedLanguage=new URLSearchParams(location.search).get('lang')
if(requestedLanguage==='id'||requestedLanguage==='en') lang=+(requestedLanguage==='id')
function show(i){
 active=i
 const tab=tabs[i]
 $('screen').src=tab[0]==='ultra'?'app-ultra.svg':'app-'+tab[0]+'.webp'
 $('full').href=$('screen').src
 $('screen').alt='MicFX · '+tab[1]
 $('caption').textContent=tab[2+lang]
 Array.from($('tabs').children).forEach((b,k)=>b.setAttribute('aria-pressed',String(k===i)))
}
tabs.forEach(([file,label],i)=>{const b=document.createElement('button');b.textContent=label;b.onclick=()=>show(i);$('tabs').append(b)})
function render(){
 document.documentElement.lang=lang?'id':'en'
 $('lang').innerHTML=lang?'EN / <b>ID</b>':'<b>EN</b> / ID'
 elements.forEach(([el,en])=>el.innerHTML=lang?el.dataset.id:en)
 const previous=Array.from($('questions').children,d=>d.open)
 $('questions').innerHTML=faq.map((a,i)=>'<details'+((previous[i]??(i===0&&location.hash==='#faq'))?' open':'')+'><summary>'+a[lang]+'</summary><p>'+a[lang+2]+'</p></details>').join('')
 show(active)
}
$('lang').onclick=()=>{lang=1-lang;render();try{localStorage.setItem('micfx-language',document.documentElement.lang)}catch{}}
render()
