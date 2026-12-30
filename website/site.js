const $=id=>document.getElementById(id)
const tabs=[
['equalizer','Equalizer','Choose Vocal, Graphic or Parametric EQ. Drag a point to shape the frequencies you hear.','Pilih Vocal, Graphic, atau Parametric EQ. Geser titik untuk mengatur frekuensi suara.'],
['tab1','Dynamics','Use the gate to quiet gaps between phrases and compression to even out loud and soft words.','Gunakan Gate untuk meredam jeda antarkalimat dan Compression untuk meratakan volume suara.'],
['profiles','Calibration','Pick a voice profile, then spend 20 seconds measuring room noise and two speaking levels.','Pilih profil suara, lalu ukur derau ruangan dan dua tingkat volume bicara selama 20 detik.'],
['outputs','Output','Send your voice to a virtual input and listen on separate headphones. Device names shown are examples.','Kirim suara ke input virtual dan dengarkan lewat headphone terpisah. Nama perangkat di sini hanya contoh.']]
const faq=[
['Do I need VB-CABLE?','Apakah harus memakai VB-CABLE?',
'Local recording and headphone monitoring work without a driver. To use MicFX in another app, choose a supported virtual device. If you already use Voicemeeter or Virtual Audio Cable, select its virtual input under Output Device. VB-CABLE by VB-Audio is donationware. <a href="https://vb-audio.com/Services/licensing.htm">Licensing and donations</a>.',
'Perekaman lokal dan monitor headphone bisa berjalan tanpa driver tambahan. Untuk aplikasi lain, gunakan perangkat virtual yang didukung. Jika sudah memakai Voicemeeter atau Virtual Audio Cable, pilih input virtualnya di Output Device. VB-CABLE dari VB-Audio adalah donationware. <a href="https://vb-audio.com/Services/licensing.htm">Lisensi dan donasi</a>.'],
['Why do I see CABLE In 16ch?','Kenapa ada CABLE In 16ch?',
'VB-CABLE adds a second playback device for multichannel audio. MicFX uses the standard CABLE Input. Keep your usual speakers as the Windows playback default.',
'VB-CABLE menambahkan perangkat pemutaran multikanal. MicFX memakai CABLE Input standar. Tetap gunakan speaker biasa sebagai output utama Windows.'],
['What gets recorded when I switch FX off?','Apa yang direkam saat FX mati?',
'Record follows FX Power. With effects on, it saves the processed voice. With effects off, it saves the original mic. Muting records silence while the timer continues. The default mute shortcut is Ctrl + Shift + M.',
'Record mengikuti FX Power. Saat efek aktif, rekaman berisi suara hasil olahan. Saat efek mati, suara asli yang direkam. Mute merekam hening tanpa menghentikan durasi. Shortcut awal untuk mute adalah Ctrl + Shift + M.'],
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
function show(i){
 active=i
 const tab=tabs[i]
 $('screen').src=tab[0]+'.png'
 $('screen').alt='MicFX · '+tab[1]
 $('caption').textContent=tab[2+lang]
 Array.from($('tabs').children).forEach((b,k)=>b.setAttribute('aria-pressed',String(k===i)))
}
tabs.forEach(([file,label],i)=>{const b=document.createElement('button');b.textContent=label;b.onclick=()=>show(i);$('tabs').append(b)})
function render(){
 document.documentElement.lang=lang?'id':'en'
 $('lang').innerHTML=lang?'EN / <b>ID</b>':'<b>EN</b> / ID'
 elements.forEach(([el,en])=>el.innerHTML=lang?el.dataset.id:en)
 $('questions').innerHTML=faq.map(a=>'<details><summary>'+a[lang]+'</summary><p>'+a[lang+2]+'</p></details>').join('')
 show(active)
}
$('lang').onclick=()=>{lang=1-lang;render();try{localStorage.setItem('micfx-language',document.documentElement.lang)}catch{}}
render()
