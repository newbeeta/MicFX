use serde_json::{json, Value};
use std::{cell::Cell, fs, path::PathBuf, sync::mpsc};
const VOICE_DIVIDER: f32 = 918.;
fn voice_knob_x(dx: f32, count: usize, index: usize) -> f32 {
    let left = 495. + dx;
    let step = ((VOICE_DIVIDER - left) / count as f32).min(164.);
    ((left + VOICE_DIVIDER) * 0.5 + (index as f32 - (count - 1) as f32 * 0.5) * step).round()
}
const SHORTCUTS: [(&str, &str, &str); 3] = [
    ("hot", "mods", "key"),
    ("fxHot", "fxMods", "fxKey"),
    ("monHot", "monMods", "monKey"),
];
fn migrate_controls(o: &mut Value) {
    if o["controls7"] != true {
        o["vis"] = json!(0);
        if (o["mods"] == 6 && o["key"] == 77) || (o["mods"] == 3 && o["key"] == 77) {
            o["mods"] = json!(3);
            o["hot"] = json!("Ctrl + Alt + M");
        }
        o["controls7"] = json!(true);
    }
}
#[cfg(windows)]
unsafe fn round_window(h: HWND) {
    use windows::Win32::Graphics::Gdi::*;
    let mut bounds = RECT::default();
    if IsIconic(h).as_bool() || GetWindowRect(h, &mut bounds).is_err() {
        return;
    }
    let (w, hgt) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    if w < 100 || hgt < 100 {
        return;
    }
    let diameter = (w * 32 / 1250).max(12);
    let region = CreateRoundRectRgn(0, 0, w + 1, hgt + 1, diameter, diameter);
    if !region.is_invalid() && SetWindowRgn(h, region, true) == 0 {
        let _ = DeleteObject(region);
    }
}
// Hidden windows may not receive a redraw. Send the latest complete config
// from the window message loop, then reconcile it on the next UI frame.
struct TrayControls {
    tx: mpsc::Sender<Command>,
    cfg: Value,
    ic: HICON,
    muted_notifications: bool,
    changed: bool,
}
fn dispatch_background(h: HWND, slot: usize) -> bool {
    let Some(key) = ["mute", "fx", "listen"].get(slot).copied() else {
        return false;
    };
    let mut message = None;
    let sent = BACKGROUND.with(|state| {
        let mut state = state.borrow_mut();
        let Some(tray) = state.as_mut() else {
            return false;
        };
        let on = tray.cfg[key] != true;
        let mut next = tray.cfg.clone();
        next[key] = json!(on);
        if tray.tx.send(Command::Config(next.clone())).is_err() {
            return false;
        }
        tray.cfg = next;
        tray.changed = true;
        if slot == 0 && !tray.muted_notifications {
            message = Some((tray.ic, on));
        }
        true
    });
    if let Some((ic, on)) = message {
        mute_notice(h, ic, on);
    }
    sent
}
fn mute_notice(h: HWND, ic: HICON, mute: bool) {
    unsafe {
        notify(
            h,
            ic,
            if mute {
                "Microphone muted"
            } else {
                "Microphone unmuted"
            },
            NIM_MODIFY,
        );
    }
}
#[cfg(windows)]
unsafe fn dispatch_key(h: HWND, slot: usize) {
    if (IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool()) || !dispatch_background(h, slot) {
        HOT.set(HOT.get() ^ (1 << slot));
    }
    WAKE.with(|ctx| {
        if let Some(ctx) = ctx.borrow().as_ref() {
            ctx.request_repaint()
        }
    });
}
thread_local! {
static BACKGROUND:std::cell::RefCell<Option<TrayControls>>=const{std::cell::RefCell::new(None)};
#[cfg(windows)]
static WAKE:std::cell::RefCell<Option<Context>>=const{std::cell::RefCell::new(None)};
static HOT:Cell<u8>=const{Cell::new(0)};
static ACTION:Cell<i32>=const{Cell::new(0)};
static TRAY:Cell<bool>=const{Cell::new(false)};
}
#[cfg(windows)]
use crate::audio::Command;
use crate::{model::*, skin::*};
use eframe::egui::{Key as EKey, *};
#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(windows)]
use std::mem::size_of;
use std::time::{Duration, Instant};
#[cfg(windows)]
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
#[cfg(windows)]
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[cfg(windows)]
const WM_TRAY: u32 = WM_APP + 12;
#[cfg(windows)]
fn u16copy(out: &mut [u16], s: &str) {
    for (d, v) in out.iter_mut().zip(s.encode_utf16()) {
        *d = v
    }
}
#[cfg(windows)]
unsafe fn notify(h: HWND, ic: HICON, body: &str, op: NOTIFY_ICON_MESSAGE) -> bool {
    let mut d = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: WM_TRAY,
        hIcon: ic,
        ..Default::default()
    };
    u16copy(&mut d.szTip, "MicFX • Click to restore");
    if !body.is_empty() {
        d.uFlags |= NIF_INFO;
        d.dwInfoFlags = NIIF_INFO;
        u16copy(&mut d.szInfoTitle, "MicFX");
        u16copy(&mut d.szInfo, body)
    }
    Shell_NotifyIconW(op, &d).as_bool()
}
#[cfg(windows)]
fn base() -> PathBuf {
    let bin = std::env::current_exe().unwrap_or_default();
    let dir = bin.parent().unwrap_or_else(|| std::path::Path::new("."));
    if dir.join("portable.flag").exists() {
        return dir.join("Data");
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("MicFX")
}
#[cfg(windows)]
unsafe fn pick(h: HWND, kind: &str) -> Result<PathBuf> {
    let d: IFileDialog = CoCreateInstance(
        if kind == "export" {
            &FileSaveDialog
        } else {
            &FileOpenDialog
        },
        None,
        CLSCTX_ALL,
    )?;
    let mut flags = d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR;
    if kind == "folder" {
        flags |= FOS_PICKFOLDERS;
    } else {
        d.SetDefaultExtension(w!("micfx"))?;
        if kind == "export" {
            d.SetFileName(w!("My preset.micfx"))?;
            flags |= FOS_OVERWRITEPROMPT;
        }
    }
    d.SetOptions(flags)?;
    d.Show(h)?;
    let f = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
    let path = PathBuf::from(f.to_string()?);
    CoTaskMemFree(Some(f.0.cast()));
    Ok(path)
}
#[cfg(windows)]
unsafe fn startonlogin(value: bool) -> Result<()> {
    use windows::Win32::System::Registry::*;
    let mut k = HKEY::default();
    RegCreateKeyExW(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
        0,
        None,
        REG_OPTION_NON_VOLATILE,
        KEY_SET_VALUE,
        None,
        &mut k,
        None,
    )
    .ok()?;
    let op = if value {
        let arg: Vec<u8> = format!("\"{}\"\0", std::env::current_exe()?.display())
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        RegSetValueExW(k, w!("MicFX Native Preview"), 0, REG_SZ, Some(&arg))
    } else {
        RegDeleteValueW(k, w!("MicFX Native Preview"))
    };
    let _ = RegCloseKey(k);
    if op != ERROR_FILE_NOT_FOUND {
        op.ok()?
    }
    Ok(())
}
#[cfg(windows)]
unsafe extern "system" fn hook(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_HOTKEY if (1..=3).contains(&wp.0) => {
            dispatch_key(h, wp.0 - 1);
        }
        WM_SIZE | WM_DPICHANGED => {
            let result = DefSubclassProc(h, msg, wp, lp);
            round_window(h);
            return result;
        }
        WM_TRAY => {
            if lp.0 as u32 == WM_RBUTTONUP {
                if let Ok(menu) = CreatePopupMenu() {
                    for (j, name) in ["Open MicFX", "Mute / Unmute", "FX On / Off", "Exit MicFX"]
                        .iter()
                        .enumerate()
                    {
                        let _ = AppendMenuW(menu, MF_STRING, j + 1, &HSTRING::from(*name));
                    }
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = SetForegroundWindow(h);
                    let choice = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON,
                        pt.x,
                        pt.y,
                        0,
                        h,
                        None,
                    )
                    .0;
                    match choice {
                        1 => {
                            let _ = ShowWindow(h, SW_RESTORE);
                            let _ = SetForegroundWindow(h);
                        }
                        2 | 3 => dispatch_key(h, (choice - 2) as usize),
                        4 => {
                            ACTION.set(4);
                            WAKE.with(|ctx| {
                                if let Some(ctx) = ctx.borrow().as_ref() {
                                    ctx.request_repaint()
                                }
                            });
                        }
                        _ => {}
                    }
                    let _ = DestroyMenu(menu);
                }
            } else if [WM_LBUTTONUP, WM_LBUTTONDBLCLK].contains(&(lp.0 as u32)) {
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
            }
        }
        _ => return DefSubclassProc(h, msg, wp, lp),
    }
    LRESULT(0)
}
#[cfg_attr(not(windows), allow(dead_code))]
struct App {
    h: HWND,
    ic: HICON,
    skin: Skin,
    d: Value,
    o: Value,
    f: Value,
    base: Value,
    custom: Vec<Value>,
    name: String,
    alt: Value,
    side: bool,
    history: Vec<Value>,
    redo: Vec<Value>,
    tab: usize,
    setting: Option<usize>,
    sel: [usize; 6],
    band: usize,
    mb: usize,
    fx: bool,
    mute: bool,
    listen: bool,
    dev: Value,
    meter: Value,
    rec: Option<Instant>,
    tx: mpsc::Sender<Command>,
    rx: mpsc::Receiver<Value>,
    join: Option<std::thread::JoinHandle<()>>,
    path: PathBuf,
    last: Value,
    saved: Value,
    menu: String,
    pos: Pos2,
    entry: String,
    search: String,
    channels: usize,
    tip: String,
    until: Instant,
    clip_until: Instant,
    held: bool,
    quit: bool,
    cal: Calibration,
    hot: [(u32, u32); 3],
    updater: crate::updates::Updater,
    dragging: bool,
    pending: Value,
    save_as: Option<String>,
    delete: Option<usize>,
}
#[derive(Default)]
struct Calibration {
    open: bool,
    levels: Vec<f32>,
    retry: Option<f32>,
    voice: f32,
    play: &'static str,
    profile: usize,
    room: Vec<f32>,
    normal: Vec<f32>,
    peak: f32,
    result: Value,
    started: Option<Instant>,
}
impl App {
    #[cfg(windows)]
    unsafe fn new(cc: &eframe::CreationContext) -> Self {
        let RawWindowHandle::Win32(win) = cc.window_handle().unwrap().as_raw() else {
            unreachable!()
        };
        let h = HWND(win.hwnd.get() as _);
        let ic = LoadIconW(
            LibraryLoader::GetModuleHandleW(None).unwrap(),
            PCWSTR(101 as *const u16),
        )
        .unwrap_or_default();
        WAKE.with(|ctx| ctx.replace(Some(cc.egui_ctx.clone())));
        SetWindowSubclass(h, Some(hook), 1, 0).ok().unwrap();
        round_window(h);
        TRAY.set(notify(h, ic, "", NIM_ADD));
        let docs = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None)
            .map(|p| {
                let v = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0.cast()));
                v
            })
            .unwrap_or_default();
        let fallback = PathBuf::from(docs).join("MicFX").join("Recordings");

        let (sender, rx) = mpsc::channel();
        let (tx, join) = crate::audio::spawn(sender);
        let mut app = Self::init(
            &cc.egui_ctx,
            h,
            ic,
            fallback,
            tx,
            rx,
            Some(join),
            base().join("native-state.json"),
        );
        let mut style = (*cc.egui_ctx.style()).clone();
        for font in style.text_styles.values_mut() {
            font.family = FontFamily::Name("regular".into());
            font.size *= 1.05
        }
        style.visuals.widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
        cc.egui_ctx.set_style(style);
        for (i, (_, mods, key)) in SHORTCUTS.iter().copied().enumerate() {
            app.set_hot(i, ix(&app.o[mods]) as _, ix(&app.o[key]) as _);
        }
        if app.o["top"] == true {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop))
        }
        app
    }
    fn init(
        ctx: &Context,
        h: HWND,
        ic: HICON,
        fallback: PathBuf,
        tx: mpsc::Sender<Command>,
        rx: mpsc::Receiver<Value>,
        join: Option<std::thread::JoinHandle<()>>,
        path: PathBuf,
    ) -> Self {
        let d = data();
        let mut o = d["opts0"].clone();
        let _ = fs::create_dir_all(path.parent().unwrap());
        let v: Value = fs::read(&path)
            .or_else(|_| fs::read(path.with_file_name("state.json")))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if let Some(map) = v["opts"].as_object() {
            for (k, x) in map {
                o[k] = x.clone()
            }
        }
        migrate_controls(&mut o);
        o["sampleRate"] = json!(crate::wav::rate_or_default(ix(&o["sampleRate"]) as u32));
        if st(&o["dir"]).is_empty() {
            o["dir"] = json!(fallback)
        }
        if !o["bypass"]
            .as_str()
            .is_some_and(|s| s.len() == 6 && s.bytes().all(|b| matches!(b, b'0' | b'1')))
        {
            o["bypass"] = json!("000000")
        }
        let restore = o["remember"] == true && valid(&d, &v["live"]);
        let app = Self {
            h,
            ic,
            skin: Skin::new(ctx),
            f: if restore {
                v["live"].clone()
            } else {
                d["presets"][1].clone()
            },
            base: if restore {
                v["baseline"].clone()
            } else {
                d["presets"][1].clone()
            },
            custom: list(&v["custom"])
                .iter()
                .filter(|x| valid(&d, &x["state"]))
                .cloned()
                .collect(),
            name: if restore {
                st(&v["preset"])
            } else {
                st(&d["names"][1])
            }
            .into(),
            alt: d["presets"][0].clone(),
            side: false,
            history: vec![],
            redo: vec![],
            tab: ix(&v["tab"]).min(5),
            setting: None,
            sel: [0, 1, 1, 0, 0, 0],
            band: 0,
            mb: 1,
            fx: o["power"] != true || v["enabled"] != false,
            mute: o["silence"] == true && v["mute"] == true,
            listen: o["monitorBoot"] == true,
            dev: Value::Null,
            meter: Value::Null,
            rec: None,
            tx,
            rx,
            join,
            path,
            last: Value::Null,
            saved: Value::Null,
            menu: String::new(),
            pos: Pos2::ZERO,
            entry: String::new(),
            search: String::new(),
            channels: 0,
            tip: String::new(),
            until: Instant::now(),
            clip_until: Instant::now(),
            held: false,
            quit: false,
            cal: Default::default(),
            hot: [(0, 0); 3],
            updater: Default::default(),
            dragging: false,
            pending: Value::Null,
            save_as: None,
            delete: None,
            o,
            d,
        };
        app
    }
    #[cfg(windows)]
    fn set_hot(&mut self, slot: usize, m: u32, k: u32) -> bool {
        let old = self.hot[slot];
        if old == (m, k) && k != 0 {
            return true;
        }
        let id = slot as i32 + 1;
        unsafe {
            if old.1 != 0 {
                let _ = UnregisterHotKey(self.h, id);
            }
            if k == 0
                || m == 0
                || RegisterHotKey(self.h, id, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, k).is_err()
            {
                if old.1 != 0
                    && RegisterHotKey(self.h, id, HOT_KEY_MODIFIERS(old.0) | MOD_NOREPEAT, old.1)
                        .is_err()
                {
                    self.hot[slot] = (0, 0);
                }
                return false;
            }
        }
        self.hot[slot] = (m, k);
        let (_, mods, key) = SHORTCUTS[slot];
        self.o[mods] = json!(m);
        self.o[key] = json!(k);
        true
    }
    fn toast(&mut self, t: &str) {
        self.tip = t.into();
        self.until = Instant::now() + Duration::from_secs(3)
    }
    fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }
    fn bypass(&self) -> [bool; 6] {
        std::array::from_fn(|i| {
            st(&self.o["bypass"]).as_bytes().get(i) == Some(&b'1') || (self.held && self.tab == i)
        })
    }
    fn sync(&mut self) {
        let io = &self.dev;
        let o = &self.o;
        let input = resolve(&io["input"], &o["input"]);
        let mon = resolve(&io["output"], &o["monitor"]);
        let out = if !input.is_empty() && matches!(st(&o["output"]), "on" | "vb" | "micfx") {
            route(io, st(&o["outputDevice"]))
        } else {
            ""
        };
        let bypass = self.bypass();
        let cfg = json!({"input":input,"output":out,"monitor":mon,"fx":self.fx,"listen":self.listen,"mute":self.mute,"channel":o["channel"],"buffer":buffer_samples(o),"volume":num(&o["volume"])/100.,"transition":format!("{:?}{}",bypass,self.f["eq"]),"patch":patch(&self.d,&self.f,bypass)});
        if cfg != self.last {
            self.send(Command::Config(cfg.clone()));
            self.last = cfg;
            BACKGROUND.with(|state| {
                *state.borrow_mut() = Some(TrayControls {
                    tx: self.tx.clone(),
                    cfg: self.last.clone(),
                    ic: self.ic,
                    muted_notifications: self.o["alerts"] == true,
                    changed: false,
                });
            });
        } else {
            BACKGROUND.with(|state| {
                if let Some(t) = state.borrow_mut().as_mut() {
                    t.muted_notifications = self.o["alerts"] == true;
                }
            });
        }
    }
    fn reconcile_tray(&mut self) {
        BACKGROUND.with(|state| {
            if let Some(t) = state.borrow_mut().as_mut() {
                if t.changed {
                    self.mute = t.cfg["mute"] == true;
                    self.fx = t.cfg["fx"] == true;
                    self.listen = t.cfg["listen"] == true;
                    self.last = t.cfg.clone();
                    t.changed = false;
                }
            }
        });
    }
    fn persist(&mut self) {
        let v = json!({"opts":self.o,"tab":self.tab,"custom":self.custom,"preset":self.name,"enabled":self.fx,"mute":self.mute,"live":self.f,"baseline":self.base});
        if v != self.saved {
            let tmp = self.path.with_extension("tmp");
            if fs::write(&tmp, v.to_string())
                .and_then(|_| fs::rename(tmp, &self.path))
                .is_ok()
            {
                self.saved = v
            } else {
                self.toast("Cannot save settings")
            }
        }
    }
    fn open(&mut self, m: &str, x: f32, y: f32) {
        if m == "presets" {
            self.search.clear()
        }
        self.menu = m.into();
        self.pos = pos2(x, y)
    }
    fn close(&mut self) {
        self.menu.clear();
        self.pending = Value::Null;
        self.save_as = None;
        self.delete = None
    }
    fn hide(&mut self, ctx: &Context) {
        if TRAY.get() && self.o["close"] == true {
            unsafe {
                let _ = ShowWindow(self.h, SW_HIDE);
            }
        } else {
            self.quit = true;
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
    }
    fn apply_shortcuts(&mut self) {
        let pressed = HOT.replace(0);
        if pressed == 0 {
            return;
        }
        if SHORTCUTS.iter().any(|x| x.0 == self.menu) {
            self.toast("Shortcut already in use. Choose a different combination.");
            return;
        }
        if pressed & 1 != 0 {
            self.change_mute()
        }
        if pressed & 2 != 0 {
            self.fx = !self.fx;
        }
        if pressed & 4 != 0 {
            self.listen = !self.listen;
        }
    }
    fn change_mute(&mut self) {
        self.mute = !self.mute;
        if self.o["alerts"] != true {
            mute_notice(self.h, self.ic, self.mute);
        }
    }
}
#[cfg(windows)]
impl Drop for App {
    fn drop(&mut self) {
        self.reconcile_tray();
        BACKGROUND.with(|s| s.take());
        self.persist();
        WAKE.with(|ctx| ctx.replace(None));
        self.send(Command::Quit);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        unsafe {
            for id in 1..=3 {
                let _ = UnregisterHotKey(self.h, id);
            }
            notify(self.h, self.ic, "", NIM_DELETE);
            let _ = RemoveWindowSubclass(self.h, Some(hook), 1);
        }
    }
}
#[cfg(windows)]
pub fn run() {
    unsafe {
        if let Ok(h) = FindWindowW(None, w!("MicFX Native Preview")) {
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dpi = GetDpiForSystem() as f32 / 96.;
        let scale = 1f32
            .min((GetSystemMetrics(SM_CXSCREEN) - 40) as f32 / 1250. / dpi)
            .min((GetSystemMetrics(SM_CYSCREEN) - 90) as f32 / 790. / dpi);
        let opts = eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_icon(IconData {
                    rgba: LOGO_RGBA.to_vec(),
                    width: 128,
                    height: 128,
                })
                .with_inner_size([1250. * scale, 790. * scale])
                .with_resizable(false)
                .with_decorations(false)
                .with_maximize_button(false),
            centered: true,
            ..Default::default()
        };
        if let Err(e) = eframe::run_native(
            "MicFX Native Preview",
            opts,
            Box::new(|cc| Ok(Box::new(App::new(cc)))),
        ) {
            MessageBoxW(
                None,
                &HSTRING::from(e.to_string()),
                w!("MicFX Native Preview"),
                MB_ICONERROR,
            );
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let win = ctx.input(|i| i.viewport().inner_rect);
        if let Some(w) = win {
            let scale = (w.width() / 1250.).min(w.height() / 790.);
            if (scale - 1.).abs() > 0.003 {
                ctx.set_zoom_factor(ctx.zoom_factor() * scale)
            }
        }
        ctx.request_repaint_after(Duration::from_millis(33));
        while let Ok(v) = self.rx.try_recv() {
            match st(&v["event"]) {
                "devices" => {
                    if resolve(&self.dev["input"], &self.o["input"])
                        != resolve(&v["input"], &self.o["input"])
                    {
                        self.channels = 0;
                    }
                    self.dev = v;
                    if self.cal.open && self.cal.started.is_some() {
                        self.begin_cal(self.cal.profile);
                        self.toast("Audio devices changed. Please restart calibration.")
                    }
                }
                "channels" => {
                    self.channels = ix(&v["n"]);
                    if ix(&self.o["channel"]) > self.channels {
                        self.o["channel"] = json!(0)
                    }
                }
                "rec" => {
                    self.rec = if v["active"] == true {
                        Some(Instant::now())
                    } else {
                        None
                    };
                    if let Some(e) = v["error"].as_str() {
                        self.toast(e)
                    }
                }
                "meter" => {
                    if num(&v["raw"]) >= 0.999 || num(&v["peak"]) >= 1. {
                        self.clip_until = Instant::now() + Duration::from_millis(850);
                    }
                    self.meter = v;
                    if self.cal.started.is_some() {
                        self.measure()
                    }
                }
                "error" => self.toast(st(&v["text"])),
                _ => (),
            }
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quit
            && self.o["close"] == true
            && TRAY.get()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide(ctx)
        }
        if ACTION.replace(0) == 4 {
            self.quit = true;
        }
        self.reconcile_tray();
        self.apply_shortcuts();
        if self.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
        if ctx.input(|i| i.key_pressed(EKey::Escape)) {
            if self.menu.is_empty() && self.cal.open {
                self.end_cal()
            } else if self.menu.is_empty() {
                self.setting = None
            } else {
                self.close()
            }
        }
        self.held = !self.cal.open
            && self.menu.is_empty()
            && self.setting.is_none()
            && ctx.input(|i| {
                i.focused
                    && i.key_down(
                        EKey::from_name(st(&self.o["holdLabel"])).unwrap_or(EKey::CloseBracket),
                    )
            });
        let old = self.f.clone();
        let skin = self.skin.clone();
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let mut c = Canvas {
                ui,
                skin: &skin,
                disabled: !self.menu.is_empty(),
            };
            self.draw(&mut c);
            if self.menu.is_empty() && !self.cal.open {
                c.footer_hint()
            }
            if self.o["clip"] == true && self.clip_until > Instant::now() {
                c.text(1165., 135., "CLIP", 13., RED)
            }
            if self.until > Instant::now() {
                c.rect(r(300., 118., 650., 44.), 7, K);
                c.mid(625., 145., &self.tip, 14., W)
            }
        });
        if !self.menu.is_empty() {
            self.popup(ctx)
        }
        let down = ctx.input(|i| i.pointer.primary_down());
        if old != self.f && !self.dragging && self.history.last() != Some(&old) {
            if self.history.len() >= 64 {
                self.history.remove(0);
            }
            self.history.push(old);
            self.redo.clear();
            self.dragging = down
        }
        if !down {
            self.dragging = false
        }
        self.sync();
        if !down {
            self.persist()
        }
    }
}
impl App {
    fn draw(&mut self, c: &mut Canvas) {
        let ctx = c.ui.ctx().clone();
        let modal = c.disabled;
        let slim = !self.cal.open && self.o["compact"] == true && self.setting.is_none();
        let w = if slim { 74. } else { 240. };
        let x = w + 39.;
        let hi = if self.fx { B } else { M };
        c.bg();
        c.rect(
            r(0., 0., w, 724.),
            0,
            C::from_rgba_premultiplied(4, 4, 7, 102),
        );
        c.line(w, 0., w, 724., 1., overlay(18));
        if !self.cal.open {
            c.icon("Menu", 36., 35., 23., M);
            if c.click(r(10., 9., 52., 50.), "Toggle sidebar") {
                self.o["compact"] = json!(!slim)
            }
        }
        let shift = if self.cal.open { 35. } else { 0. };
        if !slim {
            c.icon("MicFX", 87. - shift, 34., 32., C::WHITE);
            c.label(
                109. - shift,
                42.,
                "MicFX",
                23.5,
                W,
                true,
                Align2::LEFT_CENTER,
            );
        }
        if !self.cal.open && c.hit(r(225., 0., 802., 35.), "Drag to move").drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag)
        }
        for (i, (n, u, z, color)) in [
            (
                if self.mute { "MicOff" } else { "Mic" },
                1057.,
                24.,
                if self.mute { RED } else { W },
            ),
            ("Power", 1102., 30., hi),
            ("Minus", 1175., 20., W),
            ("X", 1220., 20., W),
        ]
        .iter()
        .enumerate()
        {
            c.icon(n, *u, 33., *z, *color);
            if c.click(
                r(u - 21., 9., 42., 47.),
                [
                    if self.mute { "Unmute" } else { "Mute" },
                    "Toggle all effects",
                    "Minimize",
                    "Close",
                ][i],
            ) {
                if self.cal.open {
                    self.end_cal()
                }
                match i {
                    0 => self.change_mute(),
                    1 => self.fx = !self.fx,
                    2 => {
                        if self.o["tray"] == true && TRAY.get() {
                            unsafe {
                                let _ = ShowWindow(self.h, SW_HIDE);
                            }
                        } else {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true))
                        }
                    }
                    _ => self.hide(&ctx),
                }
            }
        }
        c.line(1143., 21., 1143., 45., 1., L);
        if self.cal.open {
            self.calibration(c);
            return;
        }
        c.label(x, 49., "PRESET", 12., M, true, Align2::LEFT_CENTER);
        let title = format!(
            "{}{}",
            self.name,
            if self.f != self.base { " ★" } else { "" }
        );
        let end = c
            .label(
                x,
                98.,
                title,
                36.,
                if self.fx { W } else { M },
                true,
                Align2::LEFT_CENTER,
            )
            .right()
            + 27.;
        c.icon("ChevronDown", end, 85., 25., W);
        if self.fx && c.click(r(x, 57., end - x + 25., 55.), "Choose or save preset") {
            self.open("presets", x - 10., 110.)
        }
        self.visual(c, x, hi);
        if c.click(r(x, 123., 1210. - x, 136.), "Switch visualizer") {
            self.open("vis", x, 160.)
        }
        c.line(x, 274., 1210., 274., 1., overlay(32));
        if let Some(s) = self.setting {
            c.icon("ArrowLeft", 35., 103., 21., SKY);
            c.text(61., 109., "Back to Effects", 16., SKY);
            if c.click(r(12., 80., 220., 48.), "Back to Effects") {
                self.setting = None
            }
            for (i, k) in list(&self.d["settingsNames"]).iter().enumerate() {
                let y = 185. + 49. * i as f32;
                let a = r(12., y - 20., 215., 40.);
                if i == s {
                    c.rect(a, 9, overlay(21))
                }
                c.icon(
                    [
                        "Headphones",
                        "Gauge",
                        "CircleDot",
                        "Keyboard",
                        "SlidersHorizontal",
                        "Info",
                    ][i],
                    36.,
                    y,
                    20.,
                    if i == s { SKY } else { M },
                );
                c.text(60., y + 6., st(k), 15., W);
                if c.click(a, st(k)) {
                    self.setting = Some(i)
                }
            }
            c.icon("LogOut", 36., 688., 20., RED);
            c.text(61., 693., "Exit MicFX", 16., RED);
            if c.click(r(15., 664., 206., 46.), "Exit MicFX") {
                self.quit = true
            }
            c.label(
                280.,
                335.,
                st(&self.d["settingsNames"][s]),
                26.,
                W,
                true,
                Align2::LEFT_CENTER,
            );
            self.settings(c, s)
        } else {
            for (i, k) in list(&self.d["cats"]).iter().enumerate() {
                let y = 94. + 41. * i as f32;
                let a = r(13., y - 19., w - 26., 38.);
                let on = self.tab == i;
                c.navigation_tab(a, if slim { "" } else { st(k) }, on, self.fx, false);
                c.icon(
                    [
                        "SlidersHorizontal",
                        "Gauge",
                        "RotateCcw",
                        "Star",
                        "CircleDot",
                        "AudioLines",
                    ][i],
                    36.,
                    y,
                    20.,
                    if on && self.fx { SKY } else { M },
                );
                if self.fx && c.click(a, st(k)) {
                    self.tab = i
                }
            }
            for y in [334., 623.] {
                c.line(20., y, w - 20., y, 1., L)
            }
            if slim {
                c.icon("SlidersHorizontal", 36., 375., 20., W);
                if c.click(r(13., 353., 48., 45.), "Basic") {
                    self.o["compact"] = json!(false)
                }
            } else {
                c.label(25., 366., "BASIC", 12., M, true, Align2::LEFT_CENTER);
                for (i, k) in list(&self.d["basic"]).iter().enumerate() {
                    let y = 394. + 39. * i as f32;
                    let v = num(&self.f["b"][i]);
                    let range = &self.d["ranges"][st(k)];
                    let (lo, max, step) = if i < 3 {
                        (num(&range[0]), num(&range[1]), num(&range[2]))
                    } else {
                        (0., 10., 0.1)
                    };
                    c.text(25., y, st(k), 13., if self.fx { W } else { M });
                    c.label(
                        214.,
                        y,
                        format!(
                            "{}{}",
                            if i < 2 {
                                show(v)
                            } else {
                                ((v * 10.).round() / 10.).to_string()
                            },
                            st(&range[3])
                        ),
                        13.,
                        M,
                        false,
                        Align2::RIGHT_CENTER,
                    );
                    let u = 26. + 188. * (v - lo) / (max - lo);
                    c.line(26., y + 13., 214., y + 13., 3., L);
                    c.line(26., y + 13., u, y + 13., 3., hi);
                    c.dot(u, y + 13., 6., if self.fx { W } else { M });
                    if self.fx {
                        let res = c.hit(
                            r(24., y - 12., 192., 37.),
                            st(&self.d["tips"][st(k)][ix(&self.o["lang"])]),
                        );
                        if let Some(p) = res.interact_pointer_pos() {
                            self.f["b"][i] =
                                json!(snap(lo + (p.x - 26.) / 188. * (max - lo), lo, max, step))
                        }
                        if res.double_clicked() {
                            self.f["b"][i] = json!(0)
                        }
                    }
                }
            }
            for (n, y, t, col) in [
                ("Star", 650., "Smart Calibration", hi),
                ("Settings", 694., "Settings", W),
            ] {
                c.icon(n, 36., y, 20., col);
                if !slim {
                    c.text(63., y + 5., t, 15., col)
                }
                if c.click(r(11., y - 20., w - 22., 40.), t) {
                    if n == "Settings" {
                        self.setting = Some(0)
                    } else {
                        self.begin_cal(1)
                    }
                }
            }
            let skip = self.bypass()[self.tab];
            c.label(
                x,
                330.,
                st(&self.d["cats"][self.tab]),
                26.,
                if skip || !self.fx { M } else { W },
                true,
                Align2::LEFT_CENTER,
            );
            if skip {
                c.text(
                    x + 215.,
                    328.,
                    if self.held {
                        "HOLD · BYPASS"
                    } else {
                        "BYPASS"
                    },
                    13.,
                    M,
                )
            }
            if self.fx && c.click(r(x, 292., 208., 53.), "Click to bypass") {
                let mut b = self.bypass();
                b[self.tab] = !skip;
                self.o["bypass"] = json!(b.map(|v| if v { "1" } else { "0" }).concat())
            }
            c.disabled = modal || skip || !self.fx;
            let dx = x - 279.;
            if self.tab == 0 {
                self.eq(c, dx)
            } else {
                self.rack(c, dx)
            }
            if skip || !self.fx {
                c.rect(
                    r(x - 8., 350., 1220. - x, 319.),
                    6,
                    C::from_black_alpha(140),
                )
            }
            c.disabled = modal;
        }
        c.rect(r(0., 724., 1250., 66.), 0, C::from_rgb(8, 9, 12));
        c.line(0., 724., 1250., 724., 1., L);
        let mic = selected(&self.dev["input"], &self.o["input"], "Select microphone");
        c.rect(r(16., 737., 292., 41.), 12, overlay(14));
        c.icon("Mic", 38., 757., 19., SKY);
        c.fit(58., 762., 208., mic, 14., W);
        c.icon("ChevronDown", 286., 757., 18., W);
        if c.click(r(16., 735., 292., 44.), mic) {
            self.open("input", 16., 731.)
        }
        c.dot(556., 757., 21., W);
        if self.rec.is_some() {
            c.rect(r(548., 749., 16., 16.), 3, RED)
        } else {
            c.dot(556., 757., 10., RED)
        }
        if c.click(r(530., 732., 52., 52.), "Record WAV") {
            self.send(if self.rec.is_some() {
                Command::Stop
            } else {
                Command::Record(
                    st(&self.o["dir"]).into(),
                    ix(&self.o["bits"]) as _,
                    ix(&self.o["sampleRate"]) as u32,
                )
            })
        }
        let secs = self.rec.map_or(0, |t| t.elapsed().as_secs());
        c.mid(
            638.,
            764.,
            format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60),
            18.,
            if self.rec.is_some() { RED } else { W },
        );
        c.icon(
            "Headphones",
            719.,
            757.,
            25.,
            if self.listen { B } else { W },
        );
        if c.click(r(693., 732., 52., 52.), "Monitor") {
            self.listen = !self.listen
        }
        if self.setting.is_none() && self.fx && !self.bypass()[self.tab] {
            for (i, n) in ["Undo2", "Redo2", "RotateCcw"].iter().enumerate() {
                let u = 1118. + 48. * i as f32;
                c.icon(
                    n,
                    u,
                    757.,
                    20.,
                    if i == 0 && self.history.is_empty() || i == 1 && self.redo.is_empty() {
                        M
                    } else {
                        W
                    },
                );
                if c.click(
                    r(u - 20., 739., 40., 37.),
                    if self.o["lang"] == 1 {
                        ["Urungkan", "Ulangi", "Atur ulang tab"][i]
                    } else {
                        ["Undo", "Redo", "Reset current tab"][i]
                    },
                ) {
                    match i {
                        0 => {
                            if let Some(f) = self.history.pop() {
                                self.redo.push(std::mem::replace(&mut self.f, f));
                                self.dragging = true
                            }
                        }
                        1 => {
                            if let Some(f) = self.redo.pop() {
                                self.history.push(std::mem::replace(&mut self.f, f));
                                self.dragging = true
                            }
                        }
                        _ => self.reset(),
                    }
                }
            }
        }
    }
    fn reset(&mut self) {
        let z = &self.d["presets"][0];
        let f = &mut self.f;
        if self.tab == 0 {
            let i = ix(&f["eq"]);
            f["bands"][i] = z["bands"][i].clone();
            if i == 2 {
                f["filters"] = z["filters"].clone()
            }
            return;
        }
        for g in list(&self.d["groups"][self.tab]) {
            let k = ix(&g["slot"]).to_string();
            for key in ["on", "types"] {
                f[key][&k] = z[key][&k].clone()
            }
            for item in list(&g["items"]) {
                let id = ix(&item["id"]);
                f["params"][id] = z["params"][id].clone()
            }
        }
        for (i, k) in [(1, "lowBand"), (1, "highBand"), (4, "wet"), (5, "voice")] {
            if self.tab == i {
                f[k] = z[k].clone()
            }
        }
    }
    fn visual(&self, c: &Canvas, x: f32, col: C) {
        let w = 1210. - x;
        let m = ix(&self.o["vis"]);
        let v = &self.meter;
        let a = list(&v["wave"]);
        match m {
            0 => {
                for i in 0..205 {
                    let h =
                        (num(&v["wave"][i * a.len() / 205]).abs() / 2048. * 133.).clamp(1., 59.);
                    c.rect(
                        r(x + 3. + i as f32 * (w - 8.) / 205., 186.5 - h, 2.5, h * 2.),
                        0,
                        col,
                    )
                }
            }
            1 => {
                let fft = list(&v["fft"]);
                let step = (w - 12.) / fft.len().max(1) as f32;
                for (i, q) in fft.iter().enumerate() {
                    let z = ((num(q) + 84.) / 84.).clamp(0., 1.) * 121.;
                    c.rect(r(x + 6. + step * i as f32, 250. - z, step - 2., z), 0, col)
                }
            }
            4 => {
                let mut prev = pos2(x, 186.);
                for (i, q) in a.iter().enumerate() {
                    let p = pos2(
                        x + w * i as f32 / a.len() as f32,
                        186. - num(q) / 2048. * 60.,
                    );
                    c.p().line_segment([prev, p], (1.7, col));
                    prev = p
                }
            }
            _ => {
                for j in 0..2 {
                    let y = 162. + 48. * j as f32;
                    let vu = m == 2;
                    let val = if vu { &v["vu"][j] } else { &v[["m", "i"][j]] }
                        .as_f64()
                        .unwrap_or(-100.) as f32;
                    c.text(
                        x + 3.,
                        y + 5.,
                        if vu {
                            ["Input", "Output"]
                        } else {
                            ["Momentary", "Integrated"]
                        }[j],
                        15.,
                        W,
                    );
                    let step = (w - 234.) / 90.;
                    for i in 0..90 {
                        c.rect(
                            r(x + 116. + i as f32 * step, y - 10., step - 2., 20.),
                            1,
                            if i as f32 / 90. < (val + 60.) / if vu { 66. } else { 60. } {
                                col
                            } else {
                                L
                            },
                        )
                    }
                    c.text(
                        1105.,
                        y + 5.,
                        format!("{val:.1} {}", if vu { "VU" } else { "LUFS" }),
                        15.,
                        W,
                    )
                }
            }
        }
    }
    fn eq(&mut self, c: &mut Canvas, dx: f32) {
        let e = ix(&self.f["eq"]);
        let par = e == 2;
        for (i, name) in ["Vocal EQ", "Graphic", "Parametric"].iter().enumerate() {
            let a = r(
                874. + 108. * i as f32,
                300.,
                if i == 2 { 122. } else { 101. },
                38.,
            );
            c.navigation_tab(a, name, e == i, self.fx, true);
            if c.click(a, name) {
                self.f["eq"] = json!(i)
            }
        }
        for (i, n) in ["A", "B"].iter().enumerate() {
            let x = 1154. + 40. * i as f32;
            c.mid(x, 387., n, 15., if i == self.side as usize { B } else { W });
            if c.click(r(x - 20., 366., 40., 31.), "Compare A and B") && i != self.side as usize {
                std::mem::swap(&mut self.f, &mut self.alt);
                self.side = !self.side;
                return;
            }
        }
        let x = 327. + dx;
        let w = 885. - dx;
        let h = if par { 145. } else { 182. };
        let y = 418.;
        let mid = y + h / 2.;
        let b = self.f["bands"][e].clone();
        let n = list(&b).len();
        self.band = self.band.min(n - 1);
        for i in 0..5 {
            let v = 12 - i * 6;
            let yy = y + h * i as f32 / 4.;
            c.label(
                x - 14.,
                yy + 5.,
                show(v as f32),
                13.,
                W,
                false,
                Align2::RIGHT_CENTER,
            );
            c.line(
                x,
                yy,
                x + w,
                yy,
                1.,
                if i == 2 {
                    C::from_gray(85)
                } else {
                    C::from_gray(44)
                },
            )
        }
        c.text(x - 45., 411., "dB", 11., M);
        let xpos = |hz: f32| x + (hz / 20.).log10() * w / 3.;
        let ypos = |g: f32| mid - h * g.clamp(-12., 12.) / 24.;
        let mut pts = vec![];
        if par {
            let f = self.f["filters"].clone();
            let kind = ix(&f[self.band]);
            if c.field(r(530. + dx, 366., 161., 31.), FILTERS[kind.min(6)]) {
                self.open("filter", 530. + dx, 397.)
            }
            c.text(711. + dx, 387., format!("{n}/16"), 14., M);
            c.text(795. + dx, 387., "Spectrum", 14., W);
            let on = self.o["spectrum"] == true;
            c.rect(r(907. + dx, 371., 37., 20.), 10, if on { B } else { L });
            c.dot(916. + dx + if on { 18. } else { 0. }, 381., 7., W);
            if c.click(r(791. + dx, 364., 165., 37.), "Spectrum") {
                self.o["spectrum"] = json!(!on)
            }
            if on {
                let fft = list(&self.meter["fft"]);
                for (i, v) in fft.iter().enumerate() {
                    let step = w / fft.len() as f32;
                    let z = ((num(v) + 84.) / 84.).clamp(0., 1.) * h;
                    c.rect(r(x + i as f32 * step, y + h - z, step, z), 0, overlay(32))
                }
            }
            for hz in [
                20., 50., 100., 200., 500., 1000., 2000., 5000., 10000., 20000.,
            ] {
                let xx = xpos(hz);
                c.line(xx, y, xx, y + h, 1., L);
                c.mid(xx, 582., hzname(hz), 12., M)
            }
            let total = |hz| {
                list(&b)
                    .iter()
                    .enumerate()
                    .map(|(j, band)| response(hz, band, ix(&f[j])))
                    .sum::<f32>()
            };
            for i in 0..=450 {
                let hz = 20. * 1000f32.powf(i as f32 / 450.);
                pts.push(pos2(xpos(hz), ypos(total(hz))))
            }
            for (i, v) in list(&b).iter().enumerate() {
                let hz = num(&v[0]);
                let p = pos2(xpos(hz), ypos(total(hz)));
                pts.push(p);
                let res = c.hit(
                    Rect::from_center_size(p, vec2(22., 22.)),
                    "Drag frequency and gain",
                );
                if res.clicked() || res.dragged() {
                    self.band = i
                }
                if res.dragged() {
                    let d = res.drag_delta();
                    self.f["bands"][2][i][0] =
                        json!((hz * 1000f32.powf(d.x / w)).round().clamp(20., 20000.));
                    self.f["bands"][2][i][1] = json!((num(&v[1]) - d.y * 24. / h).clamp(-12., 12.))
                }
            }
            pts.sort_by(|a, b| a.x.total_cmp(&b.x));
            c.p().add(Shape::line(pts, (2.3, B)));
            for (i, v) in list(&b).iter().enumerate() {
                let hz = num(&v[0]);
                let xx = xpos(hz);
                let yy = ypos(total(hz));
                c.p().circle(
                    pos2(xx, yy),
                    10.,
                    if self.band == i { B } else { K },
                    (1.5, B),
                );
                c.mid(xx, yy + 4., i + 1, 12., W)
            }
            if c.field(r(x, 597., 135., 32.), &format!("Band {}", self.band + 1)) {
                self.open("bands", x, 592.)
            }
            for (j, (label, unit, lo, high, rate)) in [
                ("Frequency", " Hz", 20., 20000., 10.),
                ("Gain", " dB", -12., 12., 0.1),
                ("Q", "", 0.1, 16., 0.05),
            ]
            .iter()
            .enumerate()
            {
                let a = r(x + 153. + 240. * j as f32, 597., 223., 32.);
                c.rect(a, 5, K);
                let val = num(&b[self.band][j]);
                c.text(
                    a.left() + 10.,
                    618.,
                    format!("{label} {}{unit}", (val * 100.).round() / 100.),
                    14.,
                    W,
                );
                let res = c.hit(a, "Drag left or right");
                if res.dragged() {
                    self.f["bands"][2][self.band][j] =
                        json!((val + rate * res.drag_delta().x).clamp(*lo, *high))
                }
            }
        } else {
            let step = w / n as f32;
            for (i, v) in list(&b).iter().enumerate() {
                let xx = x + (i as f32 + 0.5) * step;
                let yy = ypos(num(v));
                pts.push(pos2(xx, yy));
                for j in 0..22 {
                    let t = y + j as f32 * 8.;
                    c.line(xx, t, xx, t + 4., 1., L)
                }
                let hz = hzname(num(&self.d["freq"][e][i]));
                c.mid(xx, 629., &hz, if e == 0 { 14. } else { 10. }, W);
                let res = c.hit(r(xx - step / 2., y, step, h), &format!("{hz} Hz"));
                if let Some(p) = res.interact_pointer_pos() {
                    self.f["bands"][e][i] = json!(snap((mid - p.y) * 24. / h, -12., 12., 0.5))
                }
                if res.double_clicked() {
                    self.f["bands"][e][i] = json!(0)
                }
            }
            let mut mesh = Mesh::default();
            for (i, p) in pts.iter().enumerate() {
                mesh.colored_vertex(*p, C::from_rgba_premultiplied(6, 52, 86, 86));
                mesh.colored_vertex(pos2(p.x, y + h), C::TRANSPARENT);
                if i > 0 {
                    let t = i as u32 * 2;
                    mesh.add_triangle(t - 2, t - 1, t);
                    mesh.add_triangle(t - 1, t, t + 1)
                }
            }
            c.p().add(mesh);
            c.p().add(Shape::line(pts.clone(), (2.6, B)));
            for (i, p) in pts.iter().enumerate() {
                c.p().circle(*p, if e == 0 { 6. } else { 4. }, K, (2.5, B));
                c.mid(
                    p.x,
                    p.y - 14.,
                    show(num(&b[i])),
                    if e == 0 { 13. } else { 10.5 },
                    W,
                )
            }
        }
    }
    fn rack(&mut self, c: &mut Canvas, dx: f32) {
        let t = self.tab;
        let gs = list(&self.d["groups"][t]);
        let drops = |g: &Value| list(&g["items"]).len() > 1 || g["slot"] == 50;
        let voice = t == 5;
        let gap = if voice { 6. } else { 5. };
        let extra = if voice { 30. } else { 31. };
        let height = if voice { 264. } else { 261. };
        let short = (height
            - gap * (gs.len() - 1) as f32
            - gs.iter().filter(|g| drops(g)).count() as f32 * extra)
            / gs.len() as f32;
        for a in [
            r(274. + dx, 367., 214., 276.),
            r(495. + dx, 367., 732. - dx, 276.),
        ] {
            c.rect(a, 7, K);
            c.p().rect_stroke(a, 7, (1., L), StrokeKind::Inside);
        }
        let mut y = 373.;
        for (i, g) in gs.iter().enumerate() {
            let s = ix(&g["slot"]).to_string();
            let on = self.f["on"][&s] == true;
            let sel = self.sel[t] == i;
            let h = short + if drops(g) { extra } else { 0. };
            let header = if voice && drops(g) { 56. } else { short };
            let cy = y + header / 2.;
            let a = r(280. + dx, y, 202., h);
            if sel {
                c.rect(a, 5, C::from_rgb(7, 31, 59))
            }
            c.p().rect_stroke(
                a,
                5,
                (1., if sel { C::from_rgb(34, 89, 146) } else { L }),
                StrokeKind::Inside,
            );
            c.rect(r(292. + dx, cy - 10., 20., 20.), 3, if on { B } else { L });
            if on {
                c.icon("Check", 302. + dx, cy, 16., W)
            }
            c.label(
                323. + dx,
                cy + 5.,
                st(&g["name"]),
                15.,
                W,
                sel,
                Align2::LEFT_CENTER,
            );
            if c.click(r(282. + dx, y, 36., header), "Toggle effect") {
                self.f["on"][&s] = json!(!on);
                self.sel[t] = i
            }
            if c.click(r(318. + dx, y, 160., header), st(&g["name"])) {
                self.sel[t] = i
            }
            if drops(g) {
                let label = if s == "50" {
                    &self.d["voices"][ix(&self.f["voice"])]
                } else {
                    &self.d["schema"][ix(&self.f["types"][&s])]["choice"]
                };
                let field = if voice {
                    r(a.left() + 12., a.bottom() - 46., a.width() - 24., 34.)
                } else {
                    r(319. + dx, y + short - 2., 155., 28.)
                };
                if c.field(field, st(label)) {
                    self.sel[t] = i;
                    self.menu = "effect".into();
                    self.pos = field.left_bottom() + vec2(0., 5.)
                }
            }
            y += h + gap
        }
        let slot = ix(&gs[self.sel[t]]["slot"]).to_string();
        let id = ix(&self.f["types"][&slot]);
        let params = list(&self.d["schema"][id]["params"]);
        let n = params.len();
        let multi = id == 3;
        let live = self.f["on"][&slot] == true;
        if multi {
            for (i, name) in ["Low", "Mid", "High"].iter().enumerate() {
                let a = r(510. + dx + i as f32 * 113., 373., 103., 24.);
                c.p().rect_stroke(
                    a,
                    4,
                    (1., if i == self.mb { B } else { L }),
                    StrokeKind::Inside,
                );
                c.mid(a.center().x, 390., name, 12., W);
                if c.click(a, name) {
                    self.mb = i
                }
            }
        }
        if t == 4 {
            c.text(514. + dx, 390., "Master Wet/Dry", 13., W);
            let v = num(&self.f["wet"]);
            c.line(641. + dx, 385., 811. + dx, 385., 3., L);
            c.dot(641. + dx + 1.7 * v, 385., 6., B);
            c.text(823. + dx, 390., format!("{v}%"), 14., SKY);
            if let Some(p) = c
                .hit(r(641. + dx, 373., 170., 25.), "Wet / dry")
                .interact_pointer_pos()
            {
                self.f["wet"] = json!(((p.x - 641. - dx) / 1.7).round().clamp(0., 100.))
            }
        }
        let (rx, ry) = if voice {
            c.line(VOICE_DIVIDER, 385., VOICE_DIVIDER, 625., 1., L);
            (VOICE_DIVIDER - 28., 391.)
        } else {
            (906. + dx / 2., 385.)
        };
        c.icon("RotateCcw", rx, ry, 18., M);
        let reset = c.click(r(rx - 16., ry - 16., 32., 32.), "Reset effect");
        let cut = if n <= 3 { n } else { n.div_ceil(2) };
        for (i, p) in params.iter().enumerate() {
            let count = if i < cut { cut } else { n - cut };
            let w = 388f32.min(count as f32 * 143.);
            let x = 699. + dx * 0.75 - w / 2.
                + (i % cut) as f32 * w / count as f32
                + w / count as f32 / 2.;
            let y = 99.
                + if n < 4 {
                    if t == 4 {
                        419.
                    } else {
                        405.
                    }
                } else if i >= cut {
                    476.
                } else if multi || t == 4 {
                    366.
                } else {
                    340.
                };
            let x = if voice {
                voice_knob_x(dx, count, i % cut)
            } else {
                x
            };
            let y = if voice && n <= 3 { 505. } else { y };
            let rad = if n <= 3 {
                40.
            } else if multi || t == 4 {
                29.
            } else {
                33.
            };
            let val = if multi && i != 0 && self.mb != 1 {
                &mut self.f[if self.mb == 0 { "lowBand" } else { "highBand" }][i]
            } else {
                &mut self.f["params"][id][i]
            };
            let v = num(val);
            let rg = &p["r"];
            let lo = num(&rg[0]);
            let max = num(&rg[1]);
            let step = num(&rg[2]);
            let name = st(&p["n"]);
            let col = if live { B } else { M };
            c.mid(x, y - rad - 14., name, 14., W);
            c.mid(
                x,
                y + rad + 20.,
                format!("{}{}", (v * 100.).round() / 100., st(&rg[3])),
                14.,
                W,
            );
            let angle = |f: f32| vec2((2.35 + 4.72 * f).cos(), (2.35 + 4.72 * f).sin());
            let center = pos2(x, y);
            let pct = ((v - lo) / (max - lo)).clamp(0., 1.);
            for j in 0..=20 {
                let dir = angle(j as f32 / 20.);
                c.p().line_segment(
                    [center + dir * (rad + 4.), center + dir * (rad + 8.)],
                    (1., M),
                );
            }
            for j in 0..rad as usize {
                c.dot(
                    x,
                    y - j as f32 * 0.24,
                    rad - j as f32,
                    C::from_gray(23 + j as u8),
                )
            }
            let points = (0..=50)
                .map(|i| center + angle(i as f32 / 50. * pct) * rad)
                .collect();
            c.p().add(Shape::line(points, (4., col)));
            let dir = angle(pct);
            c.p().line_segment(
                [center + dir * rad * 0.48, center + dir * (rad - 4.)],
                (2.6, W),
            );
            let tip = st(&self.d["tips"][name][ix(&self.o["lang"])]);
            let res = c.hit(
                r(x - rad - 8., y - rad - 10., rad * 2. + 16., rad * 2. + 20.),
                if tip.is_empty() { name } else { tip },
            );
            if live && res.dragged() {
                let key = res.id.with("start");
                let start = c.ui.data_mut(|d| *d.get_temp_mut_or_insert_with(key, || v));
                let d = c.ui.input(|i| {
                    i.pointer
                        .interact_pos()
                        .zip(i.pointer.press_origin())
                        .map_or(Vec2::ZERO, |(a, b)| a - b)
                });
                *val = json!(snap(start + (d.x - d.y) * (max - lo) / 180., lo, max, step))
            }
            if res.drag_stopped() {
                c.ui.data_mut(|d| d.remove::<f32>(res.id.with("start")))
            }
            if reset || res.double_clicked() {
                *val = p["def"].clone()
            }
        }
        let dynamics = t == 1;
        let space = t == 4;
        let chart_shift = if voice { 0. } else { dx / 2. };
        let x = 959. + chart_shift;
        let w = if dynamics { 188. } else { 241. } - chart_shift;
        let plot = r(x, 406., w, 181.);
        c.rect(plot, 2, C::from_rgb(5, 6, 10));
        let ys: &[i32] = if dynamics || space {
            &[0, -12, -24, -36, -48, -60]
        } else {
            &[12, 6, 0, -6, -12]
        };
        for (i, n) in ys.iter().enumerate() {
            let y = 406. + 181. * i as f32 / (ys.len() - 1) as f32;
            c.label(x - 7., y + 4., n, 12., M, false, Align2::RIGHT_CENTER);
            c.line(x, y, x + w, y, 1., L)
        }
        let xs: &[&str] = if dynamics {
            &["−60", "−48", "−36", "−24", "−12", "0"]
        } else if space {
            &["0", "1", "2", "3", "4"]
        } else {
            &["20", "100", "500", "2k", "10k", "20k"]
        };
        for (i, n) in xs.iter().enumerate() {
            let u = x + w * i as f32 / (xs.len() - 1) as f32;
            c.line(u, 406., u, 587., 1., L);
            c.mid(u, 606., n, 11.5, M)
        }
        c.mid(
            x + w / 2.,
            632.,
            if dynamics {
                "Input (dB)"
            } else if space {
                "Time (s)"
            } else {
                "Frequency (Hz)"
            },
            13.,
            W,
        );
        c.mid(
            x + w / 2.,
            390.,
            if dynamics {
                "Output (dB)"
            } else if space {
                "Level (dB)"
            } else {
                "Gain (dB)"
            },
            12.5,
            M,
        );
        let ar = if multi && self.mb != 1 {
            &self.f[if self.mb == 0 { "lowBand" } else { "highBand" }]
        } else {
            &self.f["params"][id]
        };
        let z = |i: usize| num(&ar[i]);
        let mut pts = vec![];
        for i in 0..245 {
            let u = i as f32 / 244.;
            let value = if dynamics {
                let d = 60. * u - 60.;
                let th = z(multi as usize);
                let ratio = z(1 + multi as usize);
                let out = match id {
                    1 if d < th => d - z(4),
                    2 if d < th => th + (d - th) * ratio,
                    1 | 2 => d,
                    4 => d + (th - d).clamp(-z(3).abs(), z(3).abs()),
                    5 => (d + ratio).min(th),
                    _ => d - (d - th).max(0.) * (1. - 1. / ratio.max(0.01)) + z(5),
                };
                (out + 60.) / 60.
            } else if space {
                match id {
                    19..=22 => {
                        0.001f32.powf(u * 4. / z((id != 20) as usize).max(0.001))
                            * (0.5 + 0.5 * (150. * u).cos())
                    }
                    23..=25 => {
                        let p = u * 4000. / z(0).max(1.);
                        if p < 1. {
                            0.
                        } else {
                            (-30. * p % 30.).exp()
                                * (z(if id == 23 { 2 } else { 1 }) / 100.).powf(p.floor() - 1.)
                        }
                    }
                    _ => 0.5 + 0.32 * (u * 12.).sin(),
                }
            } else if t == 5 {
                0.5 + (40. * u).sin() * 0.18 + 0.13 * (57. * u).sin()
            } else {
                let g = (z(0).max(20.) / 20.).log10() / 3.;
                0.5 + if t == 2 {
                    -0.32
                } else if id == 16 {
                    z(1) / 24.
                } else {
                    0.21
                } * (-((u - g) * 10.).powi(2)).exp()
            };
            pts.push(plot.lerp_inside(vec2(u, 1. - value.clamp(0., 1.))))
        }
        c.p().add(Shape::line(pts, (2.6, B)));
        if dynamics {
            c.mid(1190., 390., "GR (dB)", 12., W);
            c.rect(r(1170., 406., 13., 181.), 1, L);
            c.rect(
                r(
                    1170.,
                    406.,
                    13.,
                    181. * (num(&self.meter["gr"]).abs() / 30.).min(1.),
                ),
                1,
                B,
            );
            for i in 0..6 {
                c.text(1190., 410. + i as f32 * 36., -6 * i, 11., M)
            }
        }
        if !live {
            c.rect(
                r(x - 32., 376., 1252. - x, 265.),
                2,
                C::from_black_alpha(155),
            )
        }
    }
    fn audio_settings(&mut self, c: &mut Canvas) {
        let id = ix(&self.o["lang"]) == 1;
        let route_id = st(&self.o["outputDevice"]);
        let paired = !route(&self.dev, route_id).is_empty();
        let output = match route_id {
            "vb" => "CABLE Input",
            "micfx" => "MicFX Virtual Audio",
            v => list(&self.dev["output"]["virtual"])
                .iter()
                .find(|row| row[0] == v)
                .map_or("Disconnected", |row| st(&row[1])),
        }
        .to_owned();
        let channel = ix(&self.o["channel"]);
        for (x, y, k, title, value) in [
            (
                293.,
                406.,
                "input",
                "Input",
                selected(&self.dev["input"], &self.o["input"], "Select microphone").to_owned(),
            ),
            (293., 466., "outputDevice", "Output Device", output),
            (
                293.,
                528.,
                "channel",
                "Input Channel",
                channel_name(channel),
            ),
            (
                764.,
                406.,
                "monitor",
                "Monitor Device",
                selected(&self.dev["output"], &self.o["monitor"], "Select headphones").to_owned(),
            ),
        ] {
            c.text(x, y + 6., title, 15., W);
            let a = r(x + 177., y - 17., 238., 34.);
            if c.field(a, &value) {
                self.open(k, a.left(), a.bottom() + 5.)
            }
        }
        c.text(764., 472., "Monitor Volume", 15., W);
        let v = ix(&self.o["volume"]).min(100);
        let x = 943. + 1.68 * v as f32;
        c.line(943., 467., 1111., 467., 3., L);
        c.line(943., 467., x, 467., 3., B);
        c.dot(x, 467., 6., W);
        c.label(
            1178.,
            472.,
            format!("{v}%"),
            15.,
            SKY,
            false,
            Align2::RIGHT_CENTER,
        );
        let res = c.hit(
            r(936., 449., 182., 36.),
            if id {
                "Atur volume monitor di headphone"
            } else {
                "Adjust headphone monitoring volume"
            },
        );
        if let Some(p) = res.interact_pointer_pos() {
            self.o["volume"] = json!(((p.x - 943.) / 1.68).round().clamp(0., 100.) as usize)
        }
        if res.double_clicked() {
            self.o["volume"] = json!(75)
        }
        let on = matches!(st(&self.o["output"]), "on" | "vb" | "micfx");
        for (x, y, label, state, help) in [
            (
                293.,
                589.,
                "Virtual Mic",
                on,
                if id {
                    "Kirim suara mikrofon ke perangkat output virtual"
                } else {
                    "Send microphone audio to the selected virtual output"
                },
            ),
            (
                764.,
                528.,
                "Monitor on Startup",
                self.o["monitorBoot"] == true,
                if id {
                    "Aktifkan monitor saat MicFX dibuka"
                } else {
                    "Start monitoring when MicFX opens"
                },
            ),
        ] {
            c.text(x, y + 5., label, 15., W);
            c.rect(
                r(x + 376., y - 10., 37., 20.),
                10,
                if state { B } else { L },
            );
            c.dot(x + 386. + if state { 17. } else { 0. }, y, 7., W);
            if c.click(r(x, y - 18., 415., 36.), help) {
                if label == "Virtual Mic" {
                    if on || paired {
                        self.o["output"] = json!(if on { "" } else { "on" })
                    } else {
                        self.toast("Choose an available virtual output")
                    }
                } else {
                    self.o["monitorBoot"] = json!(!state)
                }
            }
        }
        c.line(293., 631., 1177., 631., 1., L);
        c.icon("Info", 305., 660., 20., SKY);
        let status = if !paired {
            "Output unavailable. Choose a virtual device or install VB-CABLE."
        } else if !on {
            "Virtual microphone off"
        } else if self.o["outputDevice"] == "vb" {
            "Mic input in other apps · CABLE Output"
        } else {
            "Choose the corresponding microphone in the receiving app."
        };
        c.text(327., 666., status, 15., M);
    }
    fn buffer_control(&mut self, c: &mut Canvas) {
        c.text(292., 451., "Buffer Size", 15., W);
        let current = buffer_samples(&self.o);
        if self.o["mode"] != 4 {
            let label = if current == 0 {
                "Managed by Windows".to_owned()
            } else {
                format!("{current} samples")
            };
            c.text(475., 451., label, 15., M);

            return;
        }
        let id = Id::new("custom-buffer-preview");
        let mut value = c.ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(current);
        let track = c.hit(r(469., 429., 190., 34.), "Drag to adjust buffer size");
        if !c.disabled {
            if let Some(p) = track.interact_pointer_pos() {
                value = (128. + (p.x - 475.) / 178. * 3968.)
                    .round()
                    .clamp(128., 4096.) as usize;
            }
        }
        let x = 475. + 178. * (value - 128) as f32 / 3968.;
        c.line(475., 446., 653., 446., 3., L);
        c.line(475., 446., x, 446., 3., B);
        c.dot(x, 446., 6., W);
        let field = r(668., 429., 107., 34.);
        if c.disabled {
            c.text(676., 451., format!("{value} samples"), 14., M);
        } else {
            c.ui.put(
                field,
                DragValue::new(&mut value)
                    .speed(1.)
                    .range(128..=4096)
                    .update_while_editing(false)
                    .suffix(" samples"),
            );
        }
        c.text(
            475.,
            484.,
            "128–4096 samples · Drag or click the value to type.",
            13.,
            M,
        );
        // Restart the audio stream once on release, never for each drag frame.
        if c.ui.input(|i| i.pointer.primary_down()) {
            if value != current || c.ui.data(|d| d.get_temp::<usize>(id)).is_some() {
                c.ui.data_mut(|d| d.insert_temp(id, value));
            }
        } else {
            c.ui.data_mut(|d| d.remove::<usize>(id));
            if !c.disabled && value != current {
                self.o["buffer"] = json!(value);
            }
        }
    }
    fn settings(&mut self, c: &mut Canvas, s: usize) {
        if s == 5 {
            let id = ix(&self.o["lang"]) == 1;
            let url = if id {
                "https://micfx.pages.dev/?lang=id#faq"
            } else {
                "https://micfx.pages.dev/?lang=en#faq"
            };
            c.label(
                292.,
                397.,
                if id { "Panduan MicFX" } else { "Using MicFX" },
                19.,
                W,
                true,
                Align2::LEFT_CENTER,
            );
            c.text(292.,432.,if id {"Pelajari cara mengatur mikrofon, menyimpan preset, dan memakai MicFX di Discord atau OBS."} else {"Learn how to set up your microphone, save presets and use MicFX in Discord or OBS."},15.,M);
            let button = r(292., 463., 146., 40.);
            c.rect(button, 9, W);
            c.button_text(button, if id { "Buka FAQ" } else { "Open FAQ" });
            c.text(456., 489., "micfx.pages.dev", 14., M);
            if c.click(button, url) {
                c.ui.ctx().open_url(OpenUrl::new_tab(url));
            }
            self.updater
                .show(c, self.rec.is_some() || self.cal.open, &mut self.quit);
            return;
        }
        if s == 0 {
            self.audio_settings(c);
            return;
        }
        let rows: &[(&str, &str)] = match s {
            1 => &[("Buffer Mode", "mode")],
            2 => &[("Recording Format", "bits"), ("Recording Location", "dir")],
            3 => &[
                ("Global Mute", "hot"),
                ("FX Power", "fxHot"),
                ("Monitor", "monHot"),
                ("Hold to Bypass", "holdLabel"),
            ],
            _ => &[("Tooltip Language", "lang")],
        };
        for (i, (label, k)) in rows.iter().copied().enumerate() {
            let y = 395. + i as f32 * 51.;
            c.text(292., y + 5., label, 15., W);
            if s == 3 && i < 3 && self.hot[i].1 == 0 {
                c.text(
                    476.,
                    y + 30.,
                    "Unavailable · Choose a different shortcut",
                    11.,
                    RED,
                );
            }
            let v = &self.o[k];
            let t = match k {
                "lang" => if ix(v) == 0 {
                    "English"
                } else {
                    "Bahasa Indonesia"
                }
                .into(),
                "bits" => format!("WAV · {v}-bit"),
                "mode" => MODES[ix(v).min(4)].into(),
                _ => st(v).into(),
            };
            if c.field(
                r(475., y - 17., if k == "dir" { 680. } else { 300. }, 34.),
                &clip(&t, if k == "dir" { 77 } else { 32 }),
            ) {
                if k == "dir" {
                    if let Ok(path) = unsafe { pick(self.h, "folder") } {
                        self.o[k] = json!(path)
                    }
                } else {
                    self.open(k, 475., y + 22.)
                }
            }
        }
        let checks: &[(&str, &str, usize, usize)] = match s {
            3 => &[
                ("Mute Notifications", "alerts", 1, 0),
                ("Clipping Alerts", "clip", 1, 1),
            ],
            4 => &[
                ("Start with Windows", "startup", 0, 1),
                ("Minimize to System Tray", "tray", 0, 2),
                ("Close to Tray", "close", 0, 3),
                ("Always on Top", "top", 0, 4),
                ("Remember Last Preset", "remember", 1, 0),
                ("Remember Last FX State", "power", 1, 1),
                ("Remember Mute State", "silence", 1, 2),
                ("Confirm Delete Preset", "confirmDelete", 1, 3),
                ("Confirm Unsaved Changes", "confirmChange", 1, 4),
            ],
            _ => &[],
        };
        for &(label, k, col, row) in checks {
            let on = if k == "output" {
                !st(&self.o[k]).is_empty()
            } else {
                self.o[k] == true
            };
            if c.toggle(
                if col == 0 { 292. } else { 801. },
                395. + 51. * row as f32,
                label,
                on,
            ) {
                if k == "startup" && unsafe { startonlogin(!on) }.is_err() {
                    self.toast("Unable to change startup");
                    continue;
                }
                if k == "top" {
                    c.ui.ctx()
                        .send_viewport_cmd(ViewportCommand::WindowLevel(if on {
                            WindowLevel::Normal
                        } else {
                            WindowLevel::AlwaysOnTop
                        }))
                }
                self.o[k] = if k == "output" {
                    json!(if on { "" } else { "on" })
                } else {
                    json!(!on)
                }
            }
        }
        if s == 2 {
            c.text(820., 400., "Sample Rate", 15., W);
            let label = crate::wav::label(ix(&self.o["sampleRate"]) as u32);
            if self.rec.is_some() {
                c.text(1005., 400., &label, 14., M);
                c.hit(
                    r(990., 378., 165., 34.),
                    "Stop recording to change sample rate",
                );
            } else if c.field(r(990., 378., 165., 34.), &label) {
                self.open("sampleRate", 990., 417.)
            }
        }
        if s == 1 {
            self.buffer_control(c);
            c.text(
                830.,
                400.,
                format!("Latency   {:.1} ms", num(&self.meter["lat"])),
                15.,
                SKY,
            );
            c.text(
                830.,
                451.,
                format!("DSP load   {:.1}%", num(&self.meter["busy"])),
                15.,
                SKY,
            )
        }
    }
    fn popup(&mut self, ctx: &Context) {
        if self.menu == "unsaved" {
            self.unsaved_dialog(ctx);
            return;
        }
        let m = self.menu.clone();
        let above = m == "bands" || (m == "input" && self.pos.y > 700.);
        let height = if above {
            self.pos.y - 28.
        } else {
            755. - self.pos.y
        };
        let width = match m.as_str() {
            "sampleRate" => 149.,
            "presets" => 504.,
            "effect" => 221.,
            "monitor" | "input" if self.pos.x > 300. => 310.,
            "input" if above => 320.,
            "channel" | "outputDevice" => 222.,
            _ => 284.,
        };
        let area = Area::new(Id::new((&m, self.pos.x as i32, self.pos.y as i32)))
            .pivot(if above {
                Align2::LEFT_BOTTOM
            } else {
                Align2::LEFT_TOP
            })
            .default_size(vec2(width + 16., height.min(555.) + 16.))
            .order(Order::Foreground)
            .fixed_pos(self.pos)
            .movable(false)
            .show(ctx, |ui| {
                Frame::popup(ui.style())
                    .fill(C::from_rgb(17, 18, 20))
                    .corner_radius(9)
                    .stroke((1., C::from_rgb(85, 89, 101)))
                    .inner_margin(7.)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        // The area remembers its last measured height, even when the
                        // previous menu had fewer items or a filtered preset list.
                        ui.set_max_height(height);
                        ui.spacing_mut().item_spacing = vec2(4., 2.);
                        ScrollArea::vertical()
                            .min_scrolled_height(10.)
                            .auto_shrink([false, true])
                            .max_height(height.min(if m == "presets" { 555. } else { 440. }))
                            .show(ui, |ui| match m.as_str() {
                                "presets" => self.presets(ui),

                                "hot" | "fxHot" | "monHot" | "holdLabel" => {
                                    ui.label("Press a shortcut · Esc to cancel");
                                    let events = ctx.input(|i| i.events.clone());
                                    for ev in events {
                                        if let Event::Key {
                                            key,
                                            pressed: true,
                                            modifiers: a,
                                            ..
                                        } = ev
                                        {
                                            let k = key.name();
                                            if key == EKey::Escape {
                                                continue;
                                            }
                                            if m == "holdLabel" {
                                                self.o["holdLabel"] = json!(k);
                                                self.close();
                                                break;
                                            }
                                            let mods = a.alt as u32
                                                + 2 * a.ctrl as u32
                                                + 4 * a.shift as u32;
                                            let slot=SHORTCUTS.iter().position(|x|x.0==m).unwrap();
                                            if mods > 0
                                                && k.len() == 1
                                                && k.as_bytes()[0].is_ascii_alphanumeric()

                                            {
                                                if !self.set_hot(slot,mods,k.as_bytes()[0].to_ascii_uppercase() as u32){
                                                    self.toast("Shortcut already in use. Choose another combination.");
                                                    break;
                                                }
                                                self.o[&m] = json!(format!(
                                                    "{}{}{}{}",
                                                    if a.ctrl { "Ctrl + " } else { "" },
                                                    if a.shift { "Shift + " } else { "" },
                                                    if a.alt { "Alt + " } else { "" },
                                                    k
                                                ));
                                                self.close();
                                                break;
                                            }
                                        }
                                    }
                                }
                                _ => {
                                    let mut choices: Vec<(Value, String)> = vec![];
                                    let slot =
                                        ix(&self.d["groups"][self.tab][self.sel[self.tab]]["slot"])
                                            .to_string();
                                    match m.as_str() {
                                        "input" | "monitor" => {
                                            choices.push((
                                                json!(""),
                                                "Default communications device".into(),
                                            ));
                                            for v in list(
                                                &self.dev
                                                    [if m == "input" { "input" } else { "output" }]
                                                    ["list"],
                                            ) {
                                                choices.push((v[0].clone(), st(&v[1]).into()))
                                            }
                                        }
                                        "outputDevice" => {
                                            choices.push((json!("vb"), "CABLE Input".into()));
                                            if !route(&self.dev, "micfx").is_empty() {
                                                choices.push((
                                                    json!("micfx"),
                                                    "MicFX Virtual Audio".into(),
                                                ))
                                            }
                                            for v in list(&self.dev["output"]["virtual"]) {
                                                choices.push((v[0].clone(), st(&v[1]).into()))
                                            }
                                        }
                                        "filter" => {
                                            for j in [0, 5, 6, 1, 2, 4] {
                                                choices.push((json!(j), FILTERS[j].into()))
                                            }
                                        }
                                        "bands" => {
                                            let n = list(&self.f["bands"][2]).len();
                                            for i in 0..n {
                                                choices.push((json!(i), format!("Band {}", i + 1)))
                                            }
                                            if n < 16 && ui.button("+ Add band").clicked() {
                                                self.f["bands"][2]
                                                    .as_array_mut()
                                                    .unwrap()
                                                    .push(json!([1000, 0, 1.2]));
                                                self.f["filters"]
                                                    .as_array_mut()
                                                    .unwrap()
                                                    .push(json!(0));
                                                self.band = n;
                                                self.close()
                                            }
                                            if n > 1 && ui.button("Remove band").clicked() {
                                                self.f["bands"][2]
                                                    .as_array_mut()
                                                    .unwrap()
                                                    .remove(self.band);
                                                self.f["filters"]
                                                    .as_array_mut()
                                                    .unwrap()
                                                    .remove(self.band);
                                                self.band = self.band.saturating_sub(1);
                                                self.close()
                                            }
                                        }
                                        "effect" if slot != "50" => {
                                            for v in list(
                                                &self.d["groups"][self.tab][self.sel[self.tab]]
                                                    ["items"],
                                            ) {
                                                choices.push((
                                                    v["id"].clone(),
                                                    st(&v["choice"]).into(),
                                                ))
                                            }
                                        }
                                        "vis" | "effect" => {
                                            for (i, v) in list(
                                                &self.d
                                                    [if m == "vis" { "visuals" } else { "voices" }],
                                            )
                                            .iter()
                                            .enumerate()
                                            {
                                                choices.push((json!(i), st(v).into()))
                                            }
                                        }
                                        "sampleRate" => {
                                            for rate in crate::wav::RATES {
                                                choices.push((json!(rate), crate::wav::label(rate)))
                                            }
                                        }
                                        "bits" => {
                                            for i in [16, 24, 32] {
                                                choices.push((json!(i), format!("WAV · {i}-bit")))
                                            }
                                        }
                                        "channel" => {
                                            for i in 0..=self.channels {
                                                choices.push((json!(i), channel_name(i)))
                                            }
                                        }
                                        _ => {
                                            for (i, k) in if m == "lang" {
                                                &["English", "Bahasa Indonesia"][..]
                                            } else {
                                                &MODES[..]
                                            }
                                            .iter()
                                            .enumerate()
                                            {
                                                choices.push((json!(i), k.to_string()))
                                            }
                                        }
                                    }
                                    // Finish measuring every row before committing a selection.
                                    let current = match m.as_str() {
                                        "bands" => json!(self.band),
                                        "filter" => self.f["filters"][self.band].clone(),
                                        "effect" if slot == "50" => self.f["voice"].clone(),
                                        "effect" => self.f["types"][&slot].clone(),
                                        _ => self.o[&m].clone(),
                                    };
                                    let mut picked = None;
                                    for (v, n) in choices {
                                        if menu_row(
                                            ui,
                                            &self.skin,
                                            &n,
                                            current == v,
                                            ui.available_width(),
                                        ) {
                                            picked = Some(v);
                                        }
                                    }
                                    if let Some(v) = picked {
                                        if m == "input" && self.o["input"] != v {
                                            self.channels = 0;
                                            self.o["channel"] = json!(0)
                                        }
                                        match m.as_str() {
                                            "bands" => self.band = ix(&v),
                                            "filter" => self.f["filters"][self.band] = v,
                                            "effect" if slot == "50" => self.f["voice"] = v,
                                            "effect" => self.f["types"][&slot] = v,
                                            _ => self.o[&m] = v,
                                        }
                                        self.close();
                                    }
                                }
                            });
                    });
            });
        if ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !area.response.rect.contains(p))
        }) {
            self.close()
        }
    }
    fn load_preset(&mut self, v: Value) {
        self.name = st(&v["name"]).into();
        self.f = v["state"].clone();
        self.base = self.f.clone();
        self.close();
        self.history.clear();
        self.redo.clear();
        self.dragging = true
    }
    fn select_preset(&mut self, next: Value) {
        if self.o["confirmChange"] == true && self.f != self.base {
            self.close();
            self.pending = next;
            self.menu = "unsaved".into();
        } else {
            self.load_preset(next)
        }
    }
    fn personal_index(&self) -> Option<usize> {
        self.custom.iter().position(|p| st(&p["name"]) == self.name)
    }
    fn save_and_switch(&mut self) {
        if let Some(i) = self.personal_index() {
            self.custom[i]["state"] = self.f.clone();
            if self.pending["name"] == self.name {
                self.pending = self.custom[i].clone();
            }
        } else if let Some(input) = &self.save_as {
            let name = input.trim();
            if !self.unique(name) {
                return;
            }
            self.custom.push(json!({"name":name,"state":self.f}));
        } else {
            self.save_as = Some(String::new());
            return;
        }
        let next = self.pending.take();
        self.load_preset(next);
    }
    fn unsaved_dialog(&mut self, ctx: &Context) {
        let naming = self.save_as.is_some();
        let personal = self.personal_index().is_some();
        let response = Modal::new(Id::new("unsaved_dialog"))
            .backdrop_color(C::from_black_alpha(148))
            .frame(
                Frame::new()
                    .fill(C::from_rgb(25, 27, 35))
                    .corner_radius(16)
                    .inner_margin(24)
                    .stroke((1., L)),
            )
            .show(ctx, |ui| {
                ui.set_width(390.);
                ui.label(
                    RichText::new(if naming { "Save As" } else { "Unsaved Changes" })
                        .family(FontFamily::Name("bold".into()))
                        .size(20.)
                        .color(W),
                );
                ui.add_space(8.);
                let mut enter = false;
                let mut valid = true;
                if let Some(input) = self.save_as.as_mut() {
                    let edit = ui.add_sized(
                        [390., 36.],
                        TextEdit::singleline(input)
                            .char_limit(30)
                            .hint_text("Preset name")
                            .font(FontId::new(15., FontFamily::Name("regular".into()))),
                    );
                    if input.is_empty() {
                        edit.request_focus();
                    }
                    enter = edit.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                    let name = input.trim().to_owned();
                    valid = self.unique(&name);
                    if !name.is_empty() && !valid {
                        ui.colored_label(RED, "Choose a different preset name.");
                    }
                } else {
                    ui.label(
                        RichText::new(format!("Save changes to “{}”?", self.name))
                            .size(15.)
                            .color(W),
                    );
                }
                ui.add_space(20.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 20.;
                    let cancel = ui
                        .add_sized(
                            [88., 36.],
                            Button::new(RichText::new("Cancel").color(M).size(15.)).frame(false),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked();
                    let discard = if naming {
                        ui.add_space(144.);
                        false
                    } else {
                        ui.add_sized(
                            [124., 36.],
                            Button::new(RichText::new("Discard").color(RED).size(15.)).frame(false),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    };
                    let save = ui
                        .add_enabled(
                            valid,
                            Button::new(
                                RichText::new(if personal || naming {
                                    "Save"
                                } else {
                                    "Save As"
                                })
                                .color(K)
                                .size(15.),
                            )
                            .fill(W)
                            .corner_radius(9)
                            .min_size(vec2(118., 36.)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked();
                    if cancel {
                        self.close();
                    } else if discard {
                        let next = self.pending.take();
                        self.load_preset(next);
                    } else if valid && (save || enter) {
                        self.save_and_switch();
                    }
                });
            });
        if response.backdrop_response.clicked() {
            self.close();
        }
    }
    fn presets(&mut self, ui: &mut Ui) {
        if let Some(i) = self.delete {
            ui.label("Delete this preset?");
            if action(ui, "Delete") {
                self.custom.remove(i);
                self.delete = None
            }
            if action(ui, "Cancel") {
                self.delete = None
            }
            return;
        }
        let mut next = Value::Null;
        let filter = self.search.to_lowercase();
        ui.add_sized(
            [ui.available_width(), 34.],
            TextEdit::singleline(&mut self.search)
                .hint_text("Search presets")
                .font(FontId::new(14., FontFamily::Name("regular".into()))),
        );
        ui.add_space(12.);
        ui.label(
            RichText::new(format!("My Presets  {}", self.custom.len()))
                .color(M)
                .size(14.),
        );
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.;
            ui.add_sized(
                [190., 34.],
                TextEdit::singleline(&mut self.entry)
                    .char_limit(30)
                    .desired_width(176.)
                    .hint_text("Preset name"),
            );
            if action(ui, "+ Save New") {
                let name = self.entry.trim().to_owned();
                if self.unique(&name) {
                    self.custom.push(json!({"name":name,"state":self.f}));
                    self.name = name;
                    self.base = self.f.clone();
                    self.entry.clear();
                } else {
                    self.toast("Choose a unique name")
                }
            }
            if action(ui, "Export") {
                if let Ok(path) = unsafe { pick(self.h, "export") } {
                    if path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("micfx"))
                        && fs::write(path, json!({"name":self.name,"state":self.f}).to_string())
                            .is_ok()
                    {
                        self.toast("Preset exported")
                    } else {
                        self.toast("Use a .micfx file")
                    }
                }
            }
            if action(ui, "Import") {
                if let Ok(path) = unsafe { pick(self.h, "import") } {
                    let item: Value = fs::metadata(&path)
                        .ok()
                        .filter(|m| m.len() < 131072)
                        .and_then(|_| fs::read(path).ok())
                        .and_then(|b| serde_json::from_slice(&b).ok())
                        .unwrap_or_default();
                    if valid(&self.d, &item["state"]) && self.unique(st(&item["name"])) {
                        self.custom.push(item)
                    } else {
                        self.toast("Invalid or duplicate preset")
                    }
                }
            }
        });
        ui.add_space(8.);
        for i in 0..self.custom.len() {
            let name = st(&self.custom[i]["name"]).to_owned();
            if !name.to_lowercase().contains(&filter) {
                continue;
            }
            let mut remove = false;
            ui.horizontal(|ui| {
                if menu_row(ui, &self.skin, &name, self.name == name, 345.) {
                    next = self.custom[i].clone()
                }
                if name == self.name && glyph(ui, &self.skin, "Save") {
                    self.custom[i]["state"] = self.f.clone();
                    self.base = self.f.clone();
                }
                if glyph(ui, &self.skin, "Pencil") {
                    let new = self.entry.trim().to_owned();
                    if self.unique(&new) {
                        self.custom[i]["name"] = json!(new);
                        if name == self.name {
                            self.name = new
                        }
                        self.entry.clear()
                    } else {
                        self.toast("Enter a unique name above")
                    }
                }
                if glyph(ui, &self.skin, "Trash2") {
                    remove = true
                }
            });
            if remove {
                if self.o["confirmDelete"] == true {
                    self.delete = Some(i)
                } else {
                    self.custom.remove(i);
                }
                break;
            }
        }
        ui.add_space(10.);
        ui.separator();
        ui.add_space(10.);
        ui.label(RichText::new("Factory Presets").color(M).size(14.));
        ui.add_space(5.);
        let mut names = vec!["Neutral"];
        names.extend(list(&self.d["names"]).iter().map(st));
        let visible: Vec<_> = names
            .iter()
            .enumerate()
            .filter(|(_, n)| n.to_lowercase().contains(&filter))
            .collect();
        for pair in visible.chunks(2) {
            let width = (ui.available_width() - 6.) / 2.;
            ui.horizontal(|ui| {
                for &(i, name) in pair {
                    if menu_row(ui, &self.skin, name, self.name == **name, width) {
                        next = json!({"name":name,"state":self.d["presets"][i.saturating_sub(1)]})
                    }
                }
            });
        }
        if !next.is_null() {
            self.select_preset(next);
        }
    }
    fn unique(&self, name: &str) -> bool {
        !name.trim().is_empty()
            && name.chars().count() <= 30
            && !name.eq_ignore_ascii_case("Neutral")
            && !list(&self.d["names"])
                .iter()
                .any(|k| name.eq_ignore_ascii_case(st(k)))
            && !self
                .custom
                .iter()
                .any(|k| name.eq_ignore_ascii_case(st(&k["name"])))
    }
    fn calibration(&mut self, c: &mut Canvas) {
        let s = num(&self.meter["frames"]) / 48000.;
        let n = if !self.cal.result.is_null() {
            4
        } else if self.cal.started.is_none() {
            0
        } else if s < 5. {
            1
        } else if s < 15. {
            2
        } else {
            3
        };
        let names = [
            "Natural",
            "Deep & Clear",
            "Broadcast",
            "Voice Over",
            "Live Vocal",
            "Streaming",
        ];
        let j = self.cal.profile;
        let bold = |c: &Canvas, x, y, t: &str, z, col| {
            c.label(x, y, t, z, col, true, Align2::LEFT_CENTER);
        };
        let btn = |c: &mut Canvas, x, w, t: &str, on: bool, y| {
            let a = r(x, y, w, 42.);
            c.rect(
                a,
                11,
                if on {
                    C::from_rgb(35, 123, 228)
                } else {
                    overlay(18)
                },
            );
            c.label(
                a.center().x,
                y + 26.,
                t,
                14.,
                W,
                true,
                Align2::CENTER_CENTER,
            );
            c.click(a, t)
        };
        c.icon("ArrowLeft", 34., 101., 20., SKY);
        bold(c, 58., 107., "Back to Effects", 15., SKY);
        if c.click(r(15., 80., 210., 43.), "Back to Effects") {
            self.end_cal();
            return;
        }
        c.rect(r(14., 145., 212., 45.), 11, overlay(20));
        c.icon("Star", 36., 167., 20., SKY);
        bold(c, 57., 173., "Smart Calibration", 15., W);
        bold(c, 26., 239., "SESSION", 12., M);
        for (i, t) in [
            "Voice Profile",
            "Room Noise",
            "Normal Voice",
            "Loud Voice",
            "Results",
        ]
        .iter()
        .enumerate()
        {
            let y = 277. + i as f32 * 54.;
            if i < 4 {
                c.line(39., y + 14., 39., y + 40., 1., if i < n { B } else { L })
            }
            c.dot(
                39.,
                y,
                13.,
                if i < n {
                    C::from_rgb(7, 31, 59)
                } else if i == n {
                    SKY
                } else {
                    L
                },
            );
            if i < n {
                c.icon("Check", 39., y, 16., SKY)
            } else {
                c.mid(39., y + 5., i + 1, 13., if i == n { K } else { M })
            }
            c.label(
                63.,
                y + 5.,
                t,
                14.,
                if i == n { W } else { M },
                i == n,
                Align2::LEFT_CENTER,
            );
            if i > 0 && i < 4 {
                c.label(
                    219.,
                    y + 5.,
                    if i == 2 { "10s" } else { "5s" },
                    12.,
                    M,
                    false,
                    Align2::RIGHT_CENTER,
                );
            }
        }
        for (i, k) in ["input", "monitor"].iter().enumerate() {
            let x = 279. + i as f32 * 315.;
            let a = r(x, 17., 299., 41.);
            let label = selected(
                &self.dev[if i == 0 { "input" } else { "output" }],
                &self.o[*k],
                "Default Communications",
            );
            c.rect(a, 21, overlay(16));
            c.icon(
                if i == 0 { "Mic" } else { "Headphones" },
                x + 26.,
                37.,
                19.,
                M,
            );
            c.fit(x + 47., 42., 211., label, 14., W);
            if n == 0 {
                c.icon("ChevronDown", x + 275., 37., 17., M);
                if c.click(a, label) {
                    self.open(k, x, 62.)
                }
            }
        }
        bold(
            c,
            280.,
            113.,
            &format!("SMART CALIBRATION     /     0{}   OF   05", n + 1),
            13.,
            SKY,
        );
        bold(
            c,
            278.,
            170.,
            [
                "Choose your sound",
                "Stay quiet for 5 seconds",
                "Speak at your normal volume",
                "Project your voice",
                "Your voice profile is ready",
            ][n],
            37.,
            W,
        );
        c.text(
            280.,
            208.,
            [
                "Choose a starting point. We’ll listen to your room and voice for 20 seconds.",
                "Keep your usual setup. We’ll measure the background noise around your microphone.",
                "Read the line below at your usual pace. Keep the microphone at the same distance.",
                "Speak a little louder than usual for 5 seconds. There’s no need to shout.",
                "Compare the same recording with and without the suggested settings.",
            ][n],
            16.,
            M,
        );
        c.rect(r(0., 724., 1250., 66.), 0, C::from_rgb(7, 8, 11));
        c.line(0., 724., 1250., 724., 1., L);
        c.text(
            26.,
            762.,
            if n > 0 && n < 4 {
                "Calibration in progress"
            } else {
                "Processed on this device"
            },
            14.,
            M,
        );
        if n == 0 {
            for (i, name) in names.iter().enumerate() {
                let x = 280. + (i % 3) as f32 * 315.;
                let y = 258. + (i / 3) as f32 * 159.;
                let a = r(x, y, 297., 141.);
                let on = i == j;
                c.rect(
                    a,
                    15,
                    if on {
                        C::from_rgb(26, 48, 76)
                    } else {
                        C::from_rgb(28, 31, 40)
                    },
                );
                c.p().rect_stroke(
                    a,
                    15,
                    (1., if on { SKY } else { overlay(16) }),
                    StrokeKind::Inside,
                );
                c.icon(
                    [
                        "AudioLines",
                        "SlidersHorizontal",
                        "Mic",
                        "Headphones",
                        "Star",
                        "Gauge",
                    ][i],
                    x + 33.,
                    y + 31.,
                    24.,
                    if on { SKY } else { M },
                );
                if on {
                    c.icon("Check", x + 264., y + 29., 22., SKY)
                }
                bold(c, x + 21., y + 79., name, 20., W);
                c.text(
                    x + 21.,
                    y + 110.,
                    [
                        "Keep your natural tone",
                        "Warm lows and crisp detail",
                        "Full, even speech",
                        "Clean, focused narration",
                        "Preserve vocal dynamics",
                        "Clear speech over game audio",
                    ][i],
                    14.,
                    M,
                );
                if c.click(a, name) {
                    self.cal.profile = i
                }
            }
            c.icon("Info", 292., 616., 20., M);
            c.text(
                315.,
                621.,
                "Your original preset stays unchanged. Samples are kept in memory only.",
                15.,
                M,
            );
            if btn(c, 1010., 197., "Start Calibration", true, 736.) {
                if resolve(&self.dev["input"], &self.o["input"]).is_empty() {
                    self.toast("Connect a microphone first")
                } else if self.mute || self.rec.is_some() || self.listen {
                    self.toast("Stop recording, turn off Monitor and unmute first.")
                } else if !self.fx || self.bypass().contains(&true) {
                    self.toast("Enable effects and restore bypassed tabs before calibrating.")
                } else {
                    self.cal.started = Some(Instant::now());
                    self.send(Command::Sample(json!("start")))
                }
            }
        } else if n < 4 {
            let start = [0, 0, 5, 15][n];
            let end = [0., 5., 15., 20.][n];
            let p = ((s - start as f32) / (end - start as f32)).clamp(0., 1.);
            bold(c, 280., 289., names[j], 18., W);
            c.label(
                1204.,
                289.,
                format!("00:{:02} left", (end - s).ceil() as i32),
                17.,
                SKY,
                true,
                Align2::RIGHT_CENTER,
            );
            for k in 0..230 {
                let u = k as f32 / 230.;
                let index = (20. * (start as f32 + u * (end - start as f32))) as usize;
                let h = (self.cal.levels.get(index).copied().unwrap_or_default() * 345.)
                    .clamp(1.2, 67.);
                c.rect(
                    r(281. + k as f32 * 4., 386. - h, 2.5, 2. * h),
                    1,
                    if u < p { SKY } else { L },
                )
            }
            c.line(280., 482., 1204., 482., 4., L);
            c.line(280., 482., 280. + 924. * p, 482., 4., SKY);
            c.dot(280. + 924. * p, 482., 6., W);
            bold(
                c,
                280.,
                540.,
                if n == 1 { "ROOM LEVEL" } else { "READ ALOUD" },
                12.,
                M,
            );
            bold(
                c,
                280.,
                585.,
                &match n {
                    1 => format!(
                        "{:.1} dB",
                        20. * num(&self.meter["rms"]).max(0.00001).log10()
                    ),
                    2 => "“I’m testing my microphone at a steady, comfortable speaking volume.”"
                        .into(),
                    _ => "“Hello everyone, and welcome to the show!”".into(),
                },
                22.,
                W,
            );
            c.text(
                280.,
                648.,
                [
                    "",
                    "Listening for steady noise from fans, AC and other devices.",
                    "Keep talking until the timer ends.",
                    "We’re checking the level of your louder words.",
                ][n],
                15.,
                M,
            );
            if btn(c, 909., 136., "Cancel", false, 736.) {
                self.end_cal();
                return;
            }
            if btn(c, 1058., 151., "Retry Step", false, 736.) {
                let a = &mut self.cal;
                a.levels.truncate(start * 20);
                if n == 1 {
                    a.room.clear()
                }
                if n <= 2 {
                    a.normal.clear();
                    a.voice = 0.
                }
                a.peak = a.voice;
                a.started = Some(Instant::now());
                a.retry = Some(start as f32);
                self.send(Command::Sample(json!({"retry":start*48000})))
            }
        } else {
            let f = &self.cal.result;
            c.rect(r(280., 244., 928., 105.), 15, overlay(12));
            for (x, w, t) in [
                (300., 114., "Original"),
                (424., 128., "Enhanced"),
                (563., 82., "Stop"),
            ] {
                if btn(c, x, w, t, self.cal.play == t, 275.) {
                    self.cal.play = t;
                    self.send(Command::Sample(match t {
                        "Original" => json!({}),
                        "Enhanced" => json!({"patch":patch(&self.d,f,[false;6])}),
                        _ => json!("stop"),
                    }))
                }
            }
            for (i, v) in self.cal.levels.iter().skip(100).enumerate() {
                let h = (v * 185.).clamp(1., 34.);
                c.rect(r(675. + i as f32 * 1.38, 296. - h, 1., h * 2.), 0, SKY)
            }
            c.text(1140., 302., "0:15", 15., W);
            bold(c, 280., 398., names[j], 22., W);
            let values = [
                format!("{} dB", num(&f["b"][0])),
                "0 dB".into(),
                format!("{} Hz", f["b"][2]),
                format!("{}%", num(&f["params"][6][0])),
                format!("{} dB", num(&f["params"][1][0])),
                format!("{} dB", num(&f["params"][0][0])),
                format!("{}:1", f["params"][0][1]),
                "6.5 kHz".into(),
                "Vocal EQ".into(),
                "−1 dB".into(),
            ];
            for (i, t) in [
                "Input Gain",
                "Output Gain",
                "Low Cut",
                "Noise Reduction",
                "Gate Threshold",
                "Compressor Threshold",
                "Compressor Ratio",
                "De-Esser",
                "Equalizer",
                "Limiter Ceiling",
            ]
            .iter()
            .enumerate()
            {
                let x = if i < 5 { 280. } else { 767. };
                let y = 450. + (i % 5) as f32 * 46.;
                c.line(x, y - 29., x + 438., y - 29., 1., L);
                c.text(x, y, t, 15., M);
                c.label(x + 438., y, &values[i], 15., W, true, Align2::RIGHT_CENTER);
            }
            c.text(
                280.,
                684.,
                "Preview plays through Monitor Device. Use headphones.",
                14.,
                M,
            );
            if btn(c, 690., 150., "Recalibrate", false, 736.) {
                self.begin_cal(j);
                return;
            }
            let save = btn(c, 852., 165., "Save as Preset", false, 736.);
            if btn(c, 1029., 181., "Apply Settings", true, 736.) || save {
                self.f = f.clone();
                self.band = 0;
                self.end_cal();
                if save {
                    self.open("presets", 279., 107.)
                }
            }
        }
    }
    fn begin_cal(&mut self, j: usize) {
        self.end_cal();
        self.cal.open = true;
        self.cal.profile = j;
    }
    fn end_cal(&mut self) {
        self.send(Command::Sample(json!("clear")));
        self.cal = Default::default();
        self.close()
    }
    fn measure(&mut self) {
        let s = num(&self.meter["frames"]) / 48000.;
        if self.mute || !self.fx || self.cal.started.unwrap().elapsed().as_secs() > 30 {
            self.begin_cal(self.cal.profile);
            self.toast("Calibration interrupted");
            return;
        }
        let a = &mut self.cal;
        if a.retry.is_some_and(|v| s > v + 1.) {
            return;
        }
        a.retry = None;
        let rms = num(&self.meter["rms"]);
        let i = (s * 20.) as usize;
        if i <= 400 {
            a.levels.resize(i + 1, rms);
            a.levels[i] = rms;
        }
        if s < 5. {
            a.room.push(rms)
        } else {
            a.peak = a.peak.max(num(&self.meter["raw"]));
            if s < 15. {
                a.voice = a.peak;
                a.normal.push(rms)
            }
        }
        if s < 20. {
            return;
        }
        let db = |v: f32| 20. * v.max(0.00001).log10();
        let pct = |x: &mut Vec<f32>, p: f32| {
            x.sort_by(f32::total_cmp);
            db(*x.get((x.len() as f32 * p) as usize).unwrap_or(&0.))
        };
        let floor = pct(&mut a.room, 0.75);
        let talk = pct(&mut a.normal, 0.82);
        if a.room.is_empty()
            || a.normal.is_empty()
            || talk - floor < 6.
            || a.voice < 0.004
            || a.peak >= 0.999
        {
            self.begin_cal(self.cal.profile);
            self.toast("Check input level and room noise. Try again.");
            return;
        }
        let j = a.profile;
        let mut f = self.d["presets"][[0usize, 1, 16, 2, 8, 19][j]].clone();
        let g = (-9. - db(a.peak)).round().clamp(-18., 18.);
        f["b"][0] = json!(g);
        f["b"][1] = json!(0);
        f["b"][2] = json!(([55, 70, 80, 75, 65, 85][j]));
        for (k, id) in [("10", 1), ("11", 0), ("13", 5), ("20", 6), ("21", 8)] {
            f["on"][k] = json!(true);
            f["types"][k] = json!(id)
        }
        let p = &mut f["params"];
        p[1][0] = json!((floor + g + 7.).round().clamp(-65., -30.));
        p[0][0] = json!((talk + g).round().clamp(-38., -12.));
        p[0][1] = json!(if j == 4 {
            2
        } else if db(a.peak) - talk > 16. {
            4
        } else {
            3
        });
        p[6][0] = json!((65. - talk + floor).round().clamp(5., 55.));
        p[8][0] = json!(6500);
        p[5][0] = json!(-1);
        a.result = f;
        a.started = None;
    }
}
fn glyph(ui: &mut Ui, skin: &Skin, n: &str) -> bool {
    let (a, res) = ui.allocate_exact_size(vec2(34., 32.), Sense::click());
    let res = res.on_hover_cursor(CursorIcon::PointingHand);
    Canvas {
        skin,
        ui,
        disabled: false,
    }
    .icon(
        n,
        a.center().x,
        a.center().y,
        17.,
        if res.hovered() {
            if n == "Trash2" {
                RED
            } else {
                SKY
            }
        } else {
            M
        },
    );
    res.clicked()
}
fn channel_name(i: usize) -> String {
    if i == 0 {
        "Auto".into()
    } else {
        format!("Channel {i}")
    }
}
fn menu_row(ui: &mut Ui, skin: &Skin, t: &str, selected: bool, width: f32) -> bool {
    let (a, res) = ui.allocate_exact_size(vec2(width, 35.), Sense::click());
    let res = res.on_hover_cursor(CursorIcon::PointingHand);
    let c = Canvas {
        skin,
        ui,
        disabled: false,
    };
    if selected {
        c.rect(a, 6, C::from_rgb(7, 42, 78));
        c.icon("Check", a.left() + 14., a.center().y, 15., SKY)
    }
    c.fit(
        a.left() + 28.,
        a.center().y + 5.,
        width - 34.,
        t,
        14.,
        if selected || res.hovered() { SKY } else { W },
    );
    res.clicked()
}
fn action(ui: &mut Ui, t: &str) -> bool {
    ui.add(Button::new(RichText::new(t).size(15.)).frame(false))
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}
const FILTERS: [&str; 7] = [
    "Bell",
    "High Pass",
    "Low Pass",
    "Bell",
    "Notch",
    "Low Shelf",
    "High Shelf",
];
fn buffer_samples(opts: &Value) -> usize {
    match ix(&opts["mode"]) {
        1 => 256,
        2 => 768,
        3 => 2048,
        4 => ix(&opts["buffer"]).clamp(128, 4096),
        _ => 0,
    }
}
const MODES: [&str; 5] = ["Automatic", "Low Latency", "Balanced", "Stable", "Custom"];
fn snap(v: f32, a: f32, b: f32, s: f32) -> f32 {
    ((v / s).round() * s).clamp(a, b)
}
fn hzname(v: f32) -> String {
    if v >= 1000. {
        format!("{}k", v / 1000.)
    } else {
        v.to_string()
    }
}
fn clip(t: &str, n: usize) -> String {
    if t.chars().count() > n {
        t.chars().take(n - 1).collect::<String>() + "…"
    } else {
        t.into()
    }
}
fn show(v: f32) -> String {
    format!(
        "{}{}",
        if v > 0. { "+" } else { "" },
        (v * 10.).round() / 10.
    )
}
fn selected<'a>(d: &'a Value, k: &Value, alt: &'a str) -> &'a str {
    let id = resolve(d, k);
    list(&d["list"])
        .iter()
        .find(|x| x[0] == id)
        .map_or(alt, |x| st(&x[1]))
}
fn response(h: f32, b: &Value, k: usize) -> f32 {
    let z = num(&b[0]);
    let a = 10f32.powf(num(&b[1]) / 40.);
    let q = num(&b[2]);
    let m = std::f32::consts::PI / 48000.;
    let t = ((m * h).tan() / (m * z).tan()).powi(2);
    let l = (1. - t).powi(2);
    let v = t / q.powi(2);
    let ratio = match k {
        1 => t * t / (l + v),
        2 => 1. / (l + v),
        4 => l / (l + v),
        5 | 6 => {
            let u = if k == 5 { t } else { 1. / t };
            let v = a * u / q.min(1.5).powi(2);
            a * a * ((a - u).powi(2) + v) / ((1. - a * u).powi(2) + v)
        }
        _ => (l + v * a * a) / (l + v / (a * a)),
    };
    10. * ratio.max(1e-10).log10()
}

#[cfg(all(test, not(windows)))]
#[allow(non_snake_case, dead_code)]
mod test_host {
    use super::*;
    pub type HWND = ();
    pub type HICON = ();
    pub enum Command {
        Sample(Value),
        Config(Value),
        Record(PathBuf, u16, u32),
        Stop,
    }
    pub const SW_HIDE: () = ();
    pub const SW_RESTORE: () = ();
    pub const NIM_MODIFY: () = ();
    pub unsafe fn ShowWindow(_: (), _: ()) {}
    thread_local! {static NOTICES:Cell<usize>=const{Cell::new(0)};}
    pub unsafe fn notify(_: (), _: (), _: &str, _: ()) {
        NOTICES.set(NOTICES.get() + 1);
    }
    pub unsafe fn pick(_: (), _: &str) -> Result<PathBuf, ()> {
        Err(())
    }
    pub unsafe fn startonlogin(_: bool) -> Result<(), ()> {
        Err(())
    }
    impl App {
        pub fn set_hot(&mut self, _: usize, _: u32, _: u32) -> bool {
            false
        }
    }
    fn harness(name: &str) -> (Context, App, mpsc::Receiver<Command>) {
        let ctx = Context::default();
        let (tx, rx) = mpsc::channel();
        let app = App::init(
            &ctx,
            (),
            (),
            PathBuf::new(),
            tx,
            mpsc::channel().1,
            None,
            std::env::temp_dir()
                .join(format!("micfx-{name}-{}", std::process::id()))
                .join("state.json"),
        );
        (ctx, app, rx)
    }
    #[test]
    fn tray_dispatch_without_repaint() {
        let (_, mut app, rx) = harness("tray");
        NOTICES.set(0);
        app.o["alerts"] = json!(true);
        app.fx = true;
        app.listen = false;
        app.mute = false;
        app.sync();
        rx.try_recv().unwrap();
        for slot in 0..3 {
            assert!(dispatch_background((), slot));
        }
        let changes: Vec<_> = rx
            .try_iter()
            .filter_map(|v| {
                if let Command::Config(c) = v {
                    Some(c)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(changes.len(), 3);
        assert_eq!(changes[0]["mute"], true);
        assert_eq!(changes[1]["fx"], false);
        assert_eq!(changes[2]["listen"], true);
        assert_eq!(NOTICES.get(), 0);
        app.reconcile_tray();
        assert_eq!((app.mute, app.fx, app.listen), (true, false, true));
        app.sync();
        assert!(rx.try_recv().is_err());
        app.change_mute();
        assert_eq!(NOTICES.get(), 0);
        app.o["alerts"] = json!(false);
        app.sync();
        assert!(dispatch_background((), 0));
        assert_eq!(NOTICES.get(), 1);
        app.reconcile_tray();
        app.change_mute();
        assert_eq!(NOTICES.get(), 2);
        BACKGROUND.with(|s| s.take());
        assert!(!dispatch_background((), 0));
    }
    #[test]
    fn save_personal_and_protect_factory() {
        let (_, mut app, _) = harness("save");
        let factory = app.d["presets"].clone();
        let target = json!({"name":"Neutral","state":factory[0]});
        app.o["confirmChange"] = json!(true);
        app.f["eq"] = json!(2);
        app.base["eq"] = json!(0);
        let edited = app.f.clone();
        app.select_preset(target.clone());
        assert_eq!(app.menu, "unsaved");
        app.save_and_switch();
        assert_eq!(app.save_as.as_deref(), Some(""));
        app.save_as = Some("Neutral".into());
        app.save_and_switch();
        assert!(app.custom.is_empty());
        app.save_as = Some("My own".into());
        app.save_and_switch();
        assert_eq!(app.custom[0]["state"], edited);
        assert_eq!(app.name, "Neutral");
        app.load_preset(app.custom[0].clone());
        app.f["eq"] = json!(1);
        app.select_preset(target);
        app.save_and_switch();
        assert_eq!(app.custom.len(), 1);
        assert_eq!(app.custom[0]["state"]["eq"], 1);
        assert_eq!(app.d["presets"], factory);
        assert_eq!(app.name, "Neutral");
        assert!(app.pending.is_null() && app.menu.is_empty());
    }
    #[test]
    fn unsaved_modal_actions() {
        let (ctx, mut app, _) = harness("modal");
        app.o["confirmChange"] = json!(true);
        app.f["eq"] = json!(2);
        app.base["eq"] = json!(0);
        let edited = app.f.clone();
        let target = json!({"name":"Neutral","state":app.d["presets"][0]});
        for (offset, action) in [(44., "cancel"), (320., "save"), (164., "discard")] {
            app.select_preset(target.clone());
            let frame = |app: &mut App, events: Vec<Event>| {
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(r(0., 0., 1250., 790.)),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        if !app.menu.is_empty() {
                            app.popup(ctx);
                        }
                    },
                );
            };
            for _ in 0..3 {
                frame(&mut app, vec![]);
            }
            let rect = ctx.memory(|m| m.area_rect(Id::new("unsaved_dialog")).unwrap());
            assert!(rect.center().distance(pos2(625., 395.)) < 2., "{rect:?}");
            let pos = pos2(rect.left() + 25. + offset, rect.bottom() - 43.);
            for pressed in [true, false] {
                frame(
                    &mut app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            if action == "save" {
                assert!(app.save_as.is_some());
                app.close();
            }
            assert!(app.menu.is_empty(), "{action} {rect:?}");
            if action == "discard" {
                assert_eq!(app.f, target["state"]);
            } else {
                assert_eq!(app.f, edited);
            }
        }
    }
    #[test]
    fn calibration_and_device_controls() {
        let ctx = Context::default();
        let (tx, rx) = mpsc::channel();
        let mut app = App::init(
            &ctx,
            (),
            (),
            PathBuf::new(),
            tx,
            mpsc::channel().1,
            None,
            std::env::temp_dir().join("micfx-click-qa/state.json"),
        );
        app.fx = true;
        app.dev = json!({"input":{"def":"mic","list":[["mic","Microphone"]]}});
        let skin = app.skin.clone();
        let links = std::cell::RefCell::new(Vec::new());
        let click = |a: &mut App, x, y| {
            let p = pos2(x, y);
            for pressed in [None, Some(true), Some(false), None, None] {
                let mut events = vec![Event::PointerMoved(p)];
                if let Some(pressed) = pressed {
                    events.push(Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    })
                }
                let output = ctx.run(
                    RawInput {
                        screen_rect: Some(r(0., 0., 1250., 790.)),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                            let disabled = !a.menu.is_empty();
                            a.draw(&mut Canvas {
                                ui,
                                skin: &skin,
                                disabled,
                            });
                        });
                        if !a.menu.is_empty() {
                            a.popup(ctx)
                        }
                    },
                );
                for cmd in output.platform_output.commands {
                    if let OutputCommand::OpenUrl(link) = cmd {
                        links.borrow_mut().push(link.url);
                    }
                }
            }
        };
        let initial = (app.mute, app.fx, app.listen);
        for bits in [1, 2, 4, 7] {
            HOT.set(bits);
            let old = (app.mute, app.fx, app.listen);
            app.apply_shortcuts();
            assert_eq!(
                (app.mute, app.fx, app.listen),
                (
                    old.0 ^ (bits & 1 != 0),
                    old.1 ^ (bits & 2 != 0),
                    old.2 ^ (bits & 4 != 0)
                )
            );
            assert_eq!(HOT.get(), 0);
        }
        assert_eq!((app.mute, app.fx, app.listen), initial);
        app.tab = 0;
        for mode in [1, 2, 0] {
            click(&mut app, 925. + mode as f32 * 108., 319.);
            assert_eq!(app.f["eq"], mode);
        }
        click(&mut app, 112., 650.);
        assert!(app.cal.open);
        click(&mut app, 380., 320.);
        assert_eq!(app.cal.profile, 0);
        click(&mut app, 1090., 760.);
        assert!(app.cal.started.is_some());
        assert!(rx
            .try_iter()
            .any(|v| matches!(v,Command::Sample(x) if x=="start")));
        for i in 1..=400 {
            app.meter = json!({"frames":2400*i,"rms":if i<100{0.001}else{0.1},"raw":0.3});
            app.measure();
        }
        assert!(app.cal.result.is_object());
        click(&mut app, 1100., 750.);
        assert!(!app.cal.open);
        assert_ne!(app.f, app.base);
        click(&mut app, 32., 35.);
        click(&mut app, 36., 650.);
        assert!(app.cal.open);
        click(&mut app, 95., 100.);
        assert!(!app.cal.open);
        click(&mut app, 106., 754.);
        assert_eq!(app.menu, "input");
        let menu_rect = |a: &App| {
            ctx.memory(|m| {
                m.area_rect(Id::new((&a.menu, a.pos.x as i32, a.pos.y as i32)))
                    .unwrap()
            })
        };
        let a = menu_rect(&app);
        assert!((a.bottom() - 731.).abs() < 2., "{a:?}");
        app.close();
        app.setting = Some(0);
        app.channels = 2;
        assert_eq!(channel_name(0), "Auto");
        assert_eq!(channel_name(2), "Channel 2");
        click(&mut app, 525., 528.);
        assert_eq!(app.menu, "channel");
        let a = menu_rect(&app);
        assert!((a.top() - 550.).abs() < 2., "{a:?}");
        click(&mut app, a.left() + 60., a.top() + 100.);
        assert_eq!(app.o["channel"], 2);
        click(&mut app, 525., 528.);
        click(&mut app, a.left() + 60., a.top() + 24.);
        assert_eq!(app.o["channel"], 0);
        click(&mut app, 1027., 467.);
        assert_eq!(app.o["volume"], 50);
        app.setting = Some(1);
        for mode in [0, 4, 1, 4] {
            click(&mut app, 520., 395.);
            assert_eq!(app.menu, "mode");
            let a = menu_rect(&app);
            assert!(a.height() >= 190., "Buffer Mode shrank to {a:?}");
            click(&mut app, 520., a.top() + 25. + 37. * mode as f32);
            assert_eq!(app.o["mode"], mode);
            assert!(app.menu.is_empty());
        }
        click(&mut app, 564., 446.);
        assert_eq!(app.o["buffer"], 2112);
        app.sync();
        assert_eq!(app.last["buffer"], 2112);
        click(&mut app, 710., 446.);
        for events in [
            vec![Event::Text("1024".into())],
            vec![Event::Key {
                key: EKey::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            vec![],
        ] {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(r(0., 0., 1250., 790.)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        app.draw(&mut Canvas {
                            ui,
                            skin: &skin,
                            disabled: false,
                        });
                    });
                },
            );
        }
        assert_eq!(app.o["buffer"], 1024);
        click(&mut app, 520., 395.);
        click(&mut app, 520., 442.);
        assert_eq!(app.o["mode"], 0);
        click(&mut app, 620., 446.);
        assert_eq!(app.o["buffer"], 1024);
        app.sync();
        assert_eq!(app.last["buffer"], 0);
        app.setting = Some(2);
        assert_eq!(app.o["sampleRate"], 48000);
        click(&mut app, 1080., 395.);
        assert_eq!(app.menu, "sampleRate");
        let a = menu_rect(&app);
        click(&mut app, a.left() + 45., a.top() + 25. + 4. * 37.);
        assert_eq!(app.o["sampleRate"], 44100);
        click(&mut app, 556., 757.);
        assert!(rx
            .try_iter()
            .any(|cmd| matches!(cmd, Command::Record(_, _, 44100))));
        app.rec = Some(Instant::now());
        click(&mut app, 1080., 395.);
        assert!(app.menu.is_empty());
        app.rec = None;
        app.setting = None;
        click(&mut app, 220., 85.);
        assert_eq!(app.menu, "presets");
        let a = menu_rect(&app);
        assert!(a.width() <= 525., "{a:?}");
        app.close();
        app.o["compact"] = json!(false);
        app.tab = 3;
        for row in [0, 1, 0] {
            click(&mut app, 399., 418.);
            assert_eq!(app.menu, "effect");
            let a = menu_rect(&app);
            assert!(a.height() > 80., "Saturation menu {a:?}");
            click(&mut app, a.left() + 55., a.top() + 25. + row as f32 * 37.);
            assert!(app.menu.is_empty());
        }
        app.tab = 5;
        click(&mut app, 403., 458.);
        assert_eq!(app.menu, "effect");
        let area = menu_rect(&app);
        assert!(area.top() > 460., "{area:?}");
        click(&mut app, area.left() + 70., area.top() + 25.);
        assert!(app.menu.is_empty());
        assert_eq!(app.f["voice"], 0);
        app.setting = Some(0);
        click(&mut app, 96., 430.);
        assert_eq!(app.setting, Some(5));
        assert!(links.borrow().is_empty());
        for lang in [0, 1] {
            app.o["lang"] = json!(lang);
            click(&mut app, 345., 482.);
        }
        assert_eq!(
            links.into_inner(),
            [
                "https://micfx.pages.dev/?lang=en#faq",
                "https://micfx.pages.dev/?lang=id#faq"
            ]
        );
        assert_eq!(
            include_bytes!("../assets/taskbar.rgba").len(),
            128 * 128 * 4
        );
    }
    #[test]
    fn voice_knobs_fit_both_sidebar_widths() {
        for dx in [0., -166.] {
            for n in [2, 3] {
                let xs: Vec<_> = (0..n).map(|i| voice_knob_x(dx, n, i)).collect();
                let left = xs[0] - (495. + dx);
                let right = VOICE_DIVIDER - xs[n - 1];
                assert!((left - right).abs() <= 1. && left >= 65. && right >= 65.);
                for pair in xs.windows(2) {
                    assert!((pair[1] - pair[0] - (xs[1] - xs[0])).abs() <= 1.);
                    assert!(pair[1] - pair[0] >= 130.);
                }
            }
        }
    }
    #[test]
    fn buffer_limits_and_modes() {
        for (mode, expected) in [0, 256, 768, 2048, 1024].into_iter().enumerate() {
            assert_eq!(
                buffer_samples(&json!({"mode":mode,"buffer":1024})),
                expected
            );
        }
        assert_eq!(buffer_samples(&json!({"mode":4,"buffer":0})), 128);
        assert_eq!(buffer_samples(&json!({"mode":4,"buffer":9999})), 4096);
    }
    #[test]
    fn shortcut_defaults_and_migration() {
        let mut opts = data()["opts0"].clone();
        opts["vis"] = json!(1);
        opts["mods"] = json!(6);
        opts["hot"] = json!("Ctrl + Shift + M");
        migrate_controls(&mut opts);
        assert_eq!(opts["vis"], 0);
        for ((label, m, k), key) in SHORTCUTS.into_iter().zip(['M', 'N', 'B']) {
            assert_eq!(opts[label], format!("Ctrl + Alt + {key}"));
            assert_eq!(opts[m], 3);
            assert_eq!(opts[k], key as u32);
        }
        opts["vis"] = json!(3);
        migrate_controls(&mut opts);
        assert_eq!(opts["vis"], 3);
        opts["controls7"] = json!(false);
        opts["key"] = json!(90);
        opts["mods"] = json!(6);
        migrate_controls(&mut opts);
        assert_eq!(opts["key"], 90);
        assert_eq!(opts["mods"], 6);
    }
    #[test]
    fn typography() {
        let ctx = Context::default();
        let skin = Skin::new(&ctx);
        for scale in [1., 1.25, 1.5, 2.] {
            ctx.set_pixels_per_point(scale);
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(r(0., 0., 1250., 790.)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        let c = Canvas {
                            ui,
                            skin: &skin,
                            disabled: false,
                        };
                        for (text, size, bold, limit) in [
                            ("Smart Calibration", 15., false, 162.),
                            ("Shortcuts & Alerts", 15., false, 165.),
                            ("Harmonic Exciter", 15., false, 158.),
                            ("Vocal EQ", 15., true, 85.),
                            ("Graphic", 15., true, 85.),
                            ("Parametric", 15., true, 106.),
                            ("Deep Clear Voice", 36., true, 333.),
                        ] {
                            let a = c.label(0., 60., text, size, W, bold, Align2::LEFT_CENTER);
                            assert!(a.width() <= limit, "{text} {:?} at {scale}", a.width());
                        }
                        for width in [113., 208., 258.] {
                            let a = c.fit(
                                0.,
                                120.,
                                width,
                                "Microphone (6- CX31993 384KHz HIFI AUDIO)",
                                14.,
                                W,
                            );
                            assert!(a.width() <= width + 1.);
                        }
                    });
                },
            );
        }
    }
    #[test]
    fn panels() {
        let ctx = Context::default();
        let path = std::env::temp_dir()
            .join(format!("micfx-qa-{}", std::process::id()))
            .join("test.json");
        let mut app = App::init(
            &ctx,
            (),
            (),
            PathBuf::new(),
            mpsc::channel().0,
            mpsc::channel().1,
            None,
            path,
        );
        for compact in [false, true] {
            app.o["compact"] = json!(compact);
            for page in 0..12 {
                app.setting = (page >= 6).then(|| page - 6);
                app.tab = page.min(5);
                for i in 0..if page == 0 {
                    3
                } else {
                    list(&app.d["groups"][app.tab]).len().max(1)
                } {
                    if page == 0 {
                        app.f["eq"] = json!(i)
                    } else {
                        app.sel[app.tab] = i
                    }
                    let skin = app.skin.clone();
                    let output = ctx.run(
                        RawInput {
                            screen_rect: Some(r(0., 0., 1250., 790.)),
                            ..Default::default()
                        },
                        |ctx| {
                            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                                app.draw(&mut Canvas {
                                    ui,
                                    skin: &skin,
                                    disabled: false,
                                })
                            });
                        },
                    );
                    assert!(output.shapes.len() > 50);
                    for shape in output.shapes {
                        let rect = shape.shape.visual_bounding_rect();
                        assert!(
                            rect == Rect::NOTHING || rect.is_finite(),
                            "{page} {i} {rect:?} {:?}",
                            shape.shape
                        );
                    }
                }
            }
        }
    }
}
#[cfg(all(test, not(windows)))]
use test_host::*;
