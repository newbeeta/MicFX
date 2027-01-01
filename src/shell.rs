#[path = "tray.rs"]
mod tray;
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
        if !tray.muted_notifications {
            message = Some((tray.ic, on));
        }
        true
    });
    #[cfg(windows)]
    if sent {
        let snapshot =
            BACKGROUND.with(|state| state.borrow().as_ref().map(|t| (t.ic, t.cfg[key] == true)));
        if let Some((ic, on)) = snapshot {
            tray::toggle(h, ic, slot, on);
        }
    }
    if let Some((ic, on)) = message {
        shortcut_notice(h, ic, slot, on);
    }
    sent
}
fn shortcut_notice(h: HWND, ic: HICON, slot: usize, on: bool) {
    unsafe {
        notify(
            h,
            ic,
            match (slot, on) {
                (0, true) => "Microphone Off",
                (0, false) => "Microphone On",
                (1, true) => "Effects On",
                (1, false) => "Effects Off",
                (_, true) => "Monitor On",
                (_, false) => "Monitor Off",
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
    let _ = PostMessageW(h, WM_PAINT, WPARAM(0), LPARAM(0));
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
static EXIT_REQUESTED:Cell<bool>=const{Cell::new(false)};
static TRAY:Cell<bool>=const{Cell::new(false)};
}
#[cfg(windows)]
use crate::audio::Command;
use crate::{model::*, skin::*};
use crate::voice_test::Action as VoiceAction;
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
    tray::fill(&mut d);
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
        WM_SIZE | WM_SHOWWINDOW | WM_DPICHANGED => {
            let result = DefSubclassProc(h, msg, wp, lp);
            if msg != WM_SHOWWINDOW { round_window(h); }
            if (msg == WM_SHOWWINDOW && wp.0 != 0) || (msg == WM_SIZE && wp.0 != 1) {
                WAKE.with(|cell| {
                    if let Some(ctx) = cell.borrow().as_ref() { ctx.request_repaint(); }
                });
            }
            return result;
        }
        WM_TRAY => {
            if lp.0 as u32 == WM_RBUTTONUP {
                if let Ok(menu) = CreatePopupMenu() {
                    tray::populate(menu);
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
                        5 => dispatch_key(h, 2),
                        6 | 100.. => {
                            tray::CHOICE.set(choice as usize);
                            let _ = PostMessageW(h, WM_PAINT, WPARAM(0), LPARAM(0));
                        }
                        4 => {
                            // Queue after TrackPopupMenu returns. A hidden window does
                            // not reliably get invalidation-based redraws. Deliver the
                            // native close event, then let eframe process it in order.
                            EXIT_REQUESTED.set(true);
                            let close = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
                            let paint = PostMessageW(h, WM_PAINT, WPARAM(0), LPARAM(0));
                            if close.is_err() || paint.is_err() {
                                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                                WAKE.with(|ctx| {
                                    if let Some(ctx) = ctx.borrow().as_ref() {
                                        ctx.request_repaint()
                                    }
                                });
                            }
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
    voice_open: bool,
    recovery: Option<mpsc::Receiver<String>>,
    recovery_note: String,
    tx: mpsc::Sender<Command>,
    rx: mpsc::Receiver<Value>,
    join: Option<std::thread::JoinHandle<()>>,
    path: PathBuf,
    last: Value,
    saved: Value,
    menu: String,
    pos: Pos2,

    search: String,
    channels: usize,
    deleted: Option<(usize, Value, bool)>,
    record_folder: Option<PathBuf>,
    toast_start: Instant,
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
    target_preset: Option<usize>,
}
#[derive(Default)]
struct Calibration {
    issue: Option<crate::dsp::calibration::Issue>,
    details: bool,
    clipped: bool,
    open: bool,
    levels: Vec<f32>,
    retry: Option<f32>,
    pending: Option<mpsc::Receiver<crate::dsp::calibration::Analysis>>,
    play: &'static str,
    profile: usize,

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
        let (tx, join) = crate::audio::spawn(sender, h.0 as usize);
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
        style.interaction.tooltip_delay = 0.5;
        style.visuals.widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
        cc.egui_ctx.set_style(style);
        for (i, (_, mods, key)) in SHORTCUTS.iter().copied().enumerate() {
            app.set_hot(i, ix(&app.o[mods]) as _, ix(&app.o[key]) as _);
        }
        if app.o["top"] == true {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop))
        }
        app.scan_wav();
        app
    }
    fn scan_wav(&mut self) {
        if self.recovery.is_some() || self.rec.is_some() {
            return;
        }
        let dir = PathBuf::from(st(&self.o["dir"]));
        let (tx, rx) = mpsc::channel();
        self.recovery = Some(rx);
        self.recovery_note = "Checking for interrupted recordings…".into();
        std::thread::spawn(move || {
            let note=match crate::wav::recovery::scan(&dir){
                Ok((0,0))=>"No interrupted recordings found.".to_owned(),
                Ok((n,0))=>format!("Recovered {n} recording(s) · Look for .recovered.wav in the recording folder."),
                Ok((n,f))=>format!("Recovered {n} · Skipped {f}. Check file access, available space and existing copies."),
                Err(_)=>"Cannot check the recording folder. Check its location and permissions.".into()
            };
            let _ = tx.send(note);
        });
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
        o["tooltips"] = json!(true);
        let _ = fs::create_dir_all(path.parent().unwrap());
        let mut v: Value = fs::read(&path)
            .or_else(|_| fs::read(path.with_file_name("state.json")))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if v["opts"]["aiMode"] == 1 {
            for key in ["live", "baseline"] {
                if v[key]["types"]["20"] == 7 {
                    set_noise(&mut v[key], 1);
                }
            }
            if let Some(custom) = v["custom"].as_array_mut() {
                for item in custom {
                    if item["state"]["types"]["20"] == 7 {
                        set_noise(&mut item["state"], 1);
                    }
                }
            }
        }
        if let Some(map) = v["opts"].as_object() {
            for (k, x) in map {
                if k == "apps" || k == "aiMode" {
                    continue;
                }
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
            voice_open: false,
            recovery: None,
            recovery_note: String::new(),
            tx,
            rx,
            join,
            path,
            last: Value::Null,
            saved: Value::Null,
            menu: String::new(),
            pos: Pos2::ZERO,

            search: String::new(),
            channels: 0,
            deleted: None,
            record_folder: None,
            toast_start: Instant::now(),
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
            target_preset: None,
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
        self.tip.clear();
        self.tip.extend(t.chars().take(180));
        self.toast_start = Instant::now();
        self.until = self.toast_start
            + Duration::from_millis(if t == "Preset deleted" || t == "Recording saved" {
                5000
            } else if t.len() > 32 {
                4200
            } else {
                2500
            });
        self.deleted = None;
        self.record_folder = None;
    }
    fn undo_delete(&mut self) {
        if let Some((index, item, active)) = self.deleted.take() {
            let name = st(&item["name"]).to_owned();
            if !self.unique(&name) {
                self.toast("Preset name already in use");
                return;
            }
            if active && self.name == "Neutral" {
                self.name = name;
                self.base = item["state"].clone();
            }
            self.custom.insert(index.min(self.custom.len()), item);
            self.toast("Preset restored");
        }
    }
    fn island(&mut self, c: &mut Canvas) {
        let now = Instant::now();
        if now >= self.until {
            self.deleted = None;
            self.record_folder = None;
            return;
        }
        let t = (now
            .duration_since(self.toast_start)
            .as_secs_f32()
            .min(self.until.duration_since(now).as_secs_f32())
            / 0.15)
            .min(1.);
        let alpha = t * t * (3. - 2. * t);
        if t < 1. {
            c.ui.ctx().request_repaint();
        }
        let action = if self.deleted.is_some() {
            "Undo"
        } else if self.record_folder.is_some() {
            "Open folder"
        } else {
            ""
        };
        let (icon, color) = if self.tip.ends_with("saved")
            || self.tip.ends_with("restored")
            || self.tip.ends_with("connected") && !self.tip.ends_with("disconnected")
            || self.tip.ends_with("exported")
            || self.tip.ends_with("renamed")
        {
            ("Check", C::from_rgb(70, 218, 160))
        } else if self.tip.ends_with("deleted") || self.tip.ends_with("imported") {
            ("Info", SKY)
        } else if self.tip.contains("disconnect") || self.tip.contains("Reconnect") {
            ("Info", C::from_rgb(255, 188, 79))
        } else {
            ("Info", RED)
        };
        let font = FontId::new(14., FontFamily::Name("regular".into()));
        let text = c.p().layout(self.tip.clone(), font, W, 510.);
        let extra = match action {
            "Undo" => 68.,
            "Open folder" => 116.,
            _ => 0.,
        };
        let width = text.size().x + 68. + extra;
        let height = (text.size().y + 20.).max(44.);
        let a = r(625. - width / 2., 8. + 10. * alpha, width, height);
        let mut paint = c.p().clone();
        paint.set_opacity(alpha);
        paint.rect_filled(
            a.translate(vec2(0., 3.)).expand(2.),
            24,
            C::from_black_alpha(46),
        );
        paint.rect_filled(a, 22, C::from_rgb(15, 18, 26));
        paint.rect_stroke(a, 22, (1., C::from_rgb(57, 64, 80)), StrokeKind::Inside);
        let cy = a.center().y;
        paint.circle_filled(pos2(a.left() + 24., cy), 12., color.gamma_multiply(0.16));
        c.icon(icon, a.left() + 24., cy, 16., color.gamma_multiply(alpha));
        paint.galley(pos2(a.left() + 45., cy - text.size().y / 2.), text, W);
        if extra > 0. {
            let button = r(a.right() - extra, cy - 17., extra - 7., 34.);
            paint.text(
                button.center(),
                Align2::CENTER_CENTER,
                action,
                FontId::new(14., FontFamily::Name("bold".into())),
                SKY,
            );
            if c.click(button, action) {
                if self.deleted.is_some() {
                    self.undo_delete();
                } else if let Some(folder) = self.record_folder.take() {
                    #[cfg(windows)]
                    if std::process::Command::new("explorer.exe")
                        .arg(&folder)
                        .spawn()
                        .is_err()
                    {
                        self.toast("Cannot open recording folder");
                        return;
                    }
                    let _ = folder;
                    self.until = now;
                }
            }
        }
    }
    fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }
    fn bypass(&self) -> [bool; 6] {
        std::array::from_fn(|i| {
            st(&self.o["bypass"]).as_bytes().get(i) == Some(&b'1') || (self.held && self.tab == i)
        })
    }
    fn live_patch(&self, f: &Value, bypass: [bool; 6]) -> Value {
        let mut p = patch(&self.d, f, bypass);

        p["ultra"] = json!(self.o["mode"] == 5);
        p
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
        let cfg = json!({"input":input,"output":out,"monitor":mon,"fx":self.fx,"listen":self.listen,"mute":self.mute,"channel":o["channel"],"low_latency":matches!(ix(&o["mode"]),1|5),"buffer":buffer_samples(o),"volume":num(&o["volume"])/100.,"transition":format!("{:?}:{}:{}:{}:{}:{}:{}",bypass,self.f["eq"],self.name,self.side,self.f["on"],self.f["types"],noise(&self.f)),"patch":self.live_patch(&self.f,bypass)});
        if cfg != self.last {
            self.send(Command::Config(cfg.clone()));
            self.last = cfg;
            BACKGROUND.with(|state| {
                *state.borrow_mut() = Some(TrayControls {
                    tx: self.tx.clone(),
                    cfg: self.last.clone(),
                    ic: self.ic,
                    muted_notifications: self.o["alerts"] == true
                        || self.o["shortcutNotices"] != true,
                    changed: false,
                });
            });
        } else {
            BACKGROUND.with(|state| {
                if let Some(t) = state.borrow_mut().as_mut() {
                    t.muted_notifications =
                        self.o["alerts"] == true || self.o["shortcutNotices"] != true;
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
        self.target_preset = None
    }
    fn should_hide_on_close(&mut self, close: bool) -> bool {
        // Explicit exit wins even when close and repaint arrive separately.
        self.quit |= EXIT_REQUESTED.replace(false);
        close && !self.quit && TRAY.get()
    }
    fn hide(&mut self, ctx: &Context) {
        if TRAY.get() {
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
        if self.o["shortcutNotices"] == true && self.o["alerts"] != true {
            for (slot, on) in [self.mute, self.fx, self.listen].into_iter().enumerate() {
                if pressed & (1 << slot) != 0 {
                    shortcut_notice(self.h, self.ic, slot, on);
                }
            }
        }
    }
    fn change_mute(&mut self) {
        self.mute = !self.mute;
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
            tray::release();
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
        #[cfg(windows)]
        let visible = unsafe { crate::render_visuals(IsWindowVisible(self.h).as_bool(), IsIconic(self.h).as_bool()) };
        #[cfg(not(windows))]
        let visible = true;
        let win = ctx.input(|i| i.viewport().inner_rect).filter(|_| visible);
        if let Some(w) = win {
            let scale = (w.width() / 1250.).min(w.height() / 790.);
            if (scale - 1.).abs() > 0.003 {
                ctx.set_zoom_factor(ctx.zoom_factor() * scale)
            }
        }
        if visible { ctx.request_repaint_after(Duration::from_millis(33)); }
        if let Some(rx) = &self.recovery {
            let note = match rx.try_recv() {
                Ok(note) => Some(note),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some("Recovery interrupted. Try again in Recording.".into()),
            };
            if let Some(note) = note {
                self.recovery = None;
                if note.starts_with("Recovered") {
                    self.toast("Recording recovery complete · See Settings → Recording");
                }
                self.recovery_note = note;
            }
        }
        while let Ok(v) = self.rx.try_recv() {
            match st(&v["event"]) {
                "devices" => {
                    let changed = resolve(&self.dev["input"], &self.o["input"])
                        != resolve(&v["input"], &self.o["input"]);
                    let monitor_changed = resolve(&self.dev["output"], &self.o["monitor"])
                        != resolve(&v["output"], &self.o["monitor"]);
                    if changed {
                        self.channels = 0;
                    }
                    self.dev = v;
                    if (changed || monitor_changed) && self.cal.open && (self.cal.started.is_some() || self.cal.issue.is_some()) {
                        self.begin_cal(self.cal.profile);
                        self.toast("Audio devices changed. Please restart calibration.")
                    }
                }
                "voiceExpired" => {
                    self.voice_open = false;
                    self.meter["voice"] = Value::Null;
                    self.toast("Voice Test sample cleared after 5 minutes.");
                }
                "lost" => {
                    self.voice_open = false;
                    self.meter["capturing"] = json!(false);
                    self.channels = 0;
                    if self.cal.open {
                        self.end_cal();
                    }
                    self.toast("Mic disconnected. Reconnecting automatically.");
                }
                "channels" => {
                    if self.meter["capturing"] == false {
                        self.toast("Microphone connected");
                    }
                    self.meter["capturing"] = json!(true);
                    self.channels = ix(&v["n"]);
                    if ix(&self.o["channel"]) > self.channels {
                        self.o["channel"] = json!(0)
                    }
                }
                "rec" => {
                    if v["active"] == false && v["error"].is_null() {
                        if let Some(path) = v["path"].as_str() {
                            self.toast("Recording saved");
                            self.record_folder =
                                std::path::Path::new(path).parent().map(|p| p.to_owned());
                        }
                    }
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
                    #[cfg(windows)]
                    crate::audio::METER_PENDING.store(false, std::sync::atomic::Ordering::Relaxed);
                    if self.meter["capturing"] == false && v["capturing"] == true {
                        self.toast("Microphone connected");
                    }
                    if self.meter["capturing"] == true && v["capturing"] == false {
                        self.toast("Microphone disconnected");
                    }
                    if num(&v["raw"]) >= 0.999 || num(&v["peak"]) >= 1. {
                        self.clip_until = Instant::now() + Duration::from_millis(850);
                    }
                    self.meter = v;
                    if self.cal.issue.is_some() && (self.mute || !self.fx) {
                        self.begin_cal(self.cal.profile);
                        self.toast("Calibration interrupted");
                    } else if self.cal.started.is_some() {
                        self.measure()
                    }
                }
                "error" => self.toast(st(&v["text"])),
                _ => (),
            }
        }
        if self.should_hide_on_close(ctx.input(|i| i.viewport().close_requested())) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide(ctx)
        }
        self.reconcile_tray();
        self.apply_shortcuts();
        #[cfg(windows)]
        {
            let id = tray::CHOICE.replace(0);
            if id != 0 {
                tray::select(self, id);
                if id == 6 || self.menu == "unsaved" || self.cal.open {
                    unsafe {
                        let _ = ShowWindow(self.h, SW_RESTORE);
                        let _ = SetForegroundWindow(self.h);
                    }
                }
            }
        }

        if self.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
        // Service device changes, tray commands and hotkeys without drawing.
        if !visible {
            self.held = false;
            self.dragging = false;
            self.sync();
            #[cfg(windows)]
            tray::refresh(self);
            self.persist();
            return;
        }
        if ctx.input(|i| i.key_pressed(EKey::Escape)) {
            if self.menu.is_empty() && self.voice_open {
                self.exit_voice()
            } else if self.menu.is_empty() && self.cal.open {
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
            c.footer_hint(self.voice_open, self.o["lang"] == 1, self.menu.is_empty() && !self.cal.open && self.o["tooltips"] == true);
            if self.o["clip"] == true && self.clip_until > Instant::now() {
                c.text(1165., 135., "CLIP", 13., RED)
            }
            self.island(&mut c);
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
        #[cfg(windows)]
        tray::refresh(self);
        if !down {
            self.persist()
        }
    }
}
impl App {
    fn draw(&mut self, c: &mut Canvas) {
        let ctx = c.ui.ctx().clone();
        let modal = c.disabled;
        let slim = !self.cal.open && self.o["compact"] == true;
        let collapsed = ctx.animate_bool_with_time(Id::new("sidebar_width"), slim, 0.18);
        let w = 240. - 166. * collapsed;
        let slim = slim || collapsed > 0.01;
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
                self.o["compact"] = json!(self.o["compact"] != true)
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
            c.icon(n, *u, 33., *z, if *n == "MicOff" { RED } else { *color });
            if c.click(
                r(u - 21., 9., 42., 47.),
                [
                    if self.mute { "Unmute" } else { "Mute" },
                    "Toggle all effects",
                    "Minimize",
                    "Close",
                ][i],
            ) {
                if self.cal.open && i < 2 {
                    self.end_cal()
                }
                match i {
                    0 => self.change_mute(),
                    1 => self.fx = !self.fx,
                    2 => {
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(true))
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
            if !slim {
                c.text(61., 109., "Back to Effects", 16., SKY);
            }
            if c.click(r(12., 80., w - 24., 48.), "Back to Effects") {
                self.setting = None
            }
            for (i, k) in list(&self.d["settingsNames"]).iter().enumerate() {
                let y = 185. + 49. * i as f32;
                let a = r(12., y - 20., w - 24., 40.);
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
                if !slim {
                    c.text(60., y + 6., st(k), 15., W);
                }
                if c.click(a, st(k)) {
                    self.setting = Some(i)
                }
            }
            c.icon("LogOut", 36., 688., 20., RED);
            if !slim {
                c.text(61., 693., "Exit MicFX", 16., RED);
            }
            if c.click(r(12., 664., w - 24., 46.), "Exit MicFX") {
                self.quit = true
            }
            c.label(
                x,
                335.,
                st(&self.d["settingsNames"][s]),
                26.,
                W,
                true,
                Align2::LEFT_CENTER,
            );
            self.settings(c, s, x - 279.)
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
                            st(k),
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
                    r(x - 8., 350., 1220. - x, 338.),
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
        if c.click(r(16., 735., 292., 44.), "input") {
            self.open("input", 16., 731.)
        }
        if self.voice_open {
            self.voice_footer(c);
        } else {
            c.dot(517., 757., 21., W);
            if self.rec.is_some() {
                c.rect(r(509., 749., 16., 16.), 3, RED)
            } else {
                c.dot(517., 757., 10., RED)
            }
            if c.click(r(491., 732., 52., 52.), "Record WAV") {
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
                599.,
                764.,
                format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60),
                18.,
                if self.rec.is_some() { RED } else { W },
            );
            c.icon(
                "Headphones",
                680.,
                757.,
                25.,
                if self.listen { B } else { W },
            );
            if c.click(r(654., 732., 52., 52.), "Monitor") {
                self.listen = !self.listen
            }
            c.line(715., 747., 715., 767., 1., L);
            let entry = c.hit(r(724., 733., 64., 48.), "voiceTest");
            let color = if !c.disabled && entry.hovered() { SKY } else { M };
            c.mid(756., 754., "Voice", 13., color);
            c.mid(756., 769., "Test", 13., color);
            if !c.disabled && entry.clicked() {
                if self.rec.is_some() {
                    self.toast("Stop WAV recording before starting Voice Test.");
                } else {
                    self.voice_open = true;
                    self.meter["voice"] = Value::Null;
                }
            }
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
                    ["undo", "redo", "resetTab"][i],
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
    fn exit_voice(&mut self) {
        self.voice_open = false;
        self.meter["voice"] = Value::Null;
        self.send(Command::Voice(VoiceAction::Exit));
    }
    fn voice_footer(&mut self, c: &mut Canvas) {
        let v = &self.meter["voice"];
        let frames = ix(&v["frames"]);
        let recording = v["recording"] == true;
        let action = |a| self.send(Command::Voice(a));
        let stamp = |frames: usize| format!("00:{:02}", frames / 48000);
        let end = if recording || frames == 0 {
            let a = r(474., 739., 168., 36.);
            c.rect(a, 9, overlay(19));
            if recording {
                c.rect(r(511., 751., 12., 12.), 2, RED);
                c.mid(565., 762., "Stop", 14., W);
                if c.click(a, "stopSample") { action(VoiceAction::Stop); }
            } else {
                c.dot(498., 757., 6., RED);
                c.mid(568., 762., "Record Sample", 14., W);
                if c.click(a, "recordSample") { action(VoiceAction::Record); }
            }
            c.mid(708., 762., if recording {
                format!("{} / 00:15", stamp(frames))
            } else { "Max 15s".to_string() }, 13., M);
            782.
        } else {
            let playing = v["playing"] == true;
            c.icon("RotateCcw", 421., 757., 22., W);
            c.dot(421., 757., 3., RED);
            if c.click(r(401., 737., 40., 40.), "redoSample") { action(VoiceAction::Record); }
            c.dot(475., 757., 18., W);
            if playing {
                for x in [469.,477.] { c.rect(r(x, 750., 4., 14.), 1, K); }
            } else {
                c.p().add(Shape::convex_polygon(vec![pos2(470.,749.),pos2(483.,757.),pos2(470.,765.)], K, Stroke::NONE));
            }
            if c.click(r(453., 735., 44., 44.), if playing {"pauseSample"} else {"playSample"}) {
                action(VoiceAction::Play);
            }
            let duration = stamp(frames.div_ceil(48000) * 48000);
            c.mid(572., 762., format!("{} / {}",stamp(ix(&v["position"])), duration), 15., W);
            let color = if v["loop"] == true { B } else { M };
            for d in [1., -1.] {
                let x = 670. + d * 9.;
                let y = 757. - d * 5.;
                c.line(670. - d * 9., y, x, y, 1.8, color);
                c.line(670. - d * 9., y, 670. - d * 9., 757., 1.8, color);
                for dir in [-1.,1.] { c.line(x, y, x-4.*d, y+4.*dir, 1.8, color); }
            }
            if c.click(r(650.,737.,40.,40.), if v["loop"] == true { "endLoop" } else { "loopSample" }) { action(VoiceAction::Loop); }
            let dry = v["bypass"] == true;
            c.mid(745., 762., "Bypass", 14., if dry { B } else { M });
            if c.click(r(703.,737.,84.,40.), if dry { "hearWet" } else { "hearDry" }) {
                action(VoiceAction::Bypass);
            }
            802.
        };
        c.line(end, 747., end, 767., 1., L);
        c.icon("X", end+33., 757., 19., W);
        if c.click(r(end+12.,736.,42.,42.), "exitSample") {
            self.exit_voice();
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
            if k == "20" {
                set_noise(f, noise(z));
            }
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
            0 if a.is_empty() || num(&v["peak"]) < 0.00001 => {
                c.line(x + 3., 186.5, 1207., 186.5, 1.5, col)
            }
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
        let auto = self.f["autoGain"] == true;
        c.text(996., 387., "Auto Gain", 14., M);
        c.rect(r(1078., 372., 33., 18.), 9, if auto { B } else { L });
        c.dot(if auto { 1102. } else { 1087. }, 381., 6.5, W);
        c.line(1129., 372., 1129., 390., 1., L);
        if c.click(r(987., 365., 132., 32.), "autoGain") {
            if auto { self.f.as_object_mut().unwrap().remove("autoGain"); }
            else { self.f["autoGain"] = json!(true); }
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
            let left = x + (w - 372.) * 0.5;
            if c.field(r(left, 645., 161., 32.), FILTERS[kind.min(6)], "filter") {
                self.open("filter", left, 640.)
            }
            c.text(left + 185., 666., format!("{n}/16"), 14., M);
            c.text(left + 252., 666., "Spectrum", 14., W);
            let on = self.o["spectrum"] == true;
            c.rect(r(left + 335., 651., 37., 20.), 10, if on { B } else { L });
            c.dot(left + 345. + if on { 17. } else { 0. }, 661., 7., W);
            if c.click(r(left + 245., 645., 133., 32.), "Spectrum") {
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
                    "eqNode",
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
            if c.field(r(x, 597., 135., 32.), &format!("Band {}", self.band + 1), "band") {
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
                let res = c.hit(a, label);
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
                let res = c.hit(r(xx - step / 2., y, step, h), "eqLevel");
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
            if c.click(r(282. + dx, y, 36., header), "toggleEffect") {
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
                let display = if s == "20" {
                    NOISE[noise(&self.f)]
                } else {
                    st(label)
                };
                let field = if s == "20" {
                    r(290. + dx, field.top(), 184., 28.)
                } else {
                    field
                };
                if c.field(field, display, if s == "20" { display } else { "effectMode" }) {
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
            let tip = crate::tips::knob(id, name, self.o["lang"] == 1);
            let res = c.hit(
                r(x - rad - 8., y - rad - 10., rad * 2. + 16., rad * 2. + 20.),
                tip,
            );
            // Include the caption without changing the knob's drag area.
            let caption = r(x - 46., y - rad - 29., 92., 19.);
            if !c.disabled && c.ui.rect_contains_pointer(caption) {
                c.track_tip(res.id, res.rect, tip);
            }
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
    fn diagnostic(&self) -> (&'static str, bool) {
        if resolve(&self.dev["input"], &self.o["input"]).is_empty() {
            return (
                "Input unavailable · Reconnect your mic or choose another input.",
                false,
            );
        }
        if self.meter["capturing"] != true {
            return (
                "Waiting for microphone · Check Windows microphone access.",
                false,
            );
        }
        if self.listen && self.meter["monitorReady"] != true {
            return (
                "Monitor unavailable · Check your headphones or monitor device.",
                false,
            );
        }
        if !st(&self.o["output"]).is_empty() {
            if route(&self.dev, st(&self.o["outputDevice"])).is_empty() {
                return (
                    "Virtual output unavailable · Check the driver and output device.",
                    false,
                );
            }
            if self.meter["virtualReady"] != true {
                return (
                    "Virtual output disconnected · Retrying automatically.",
                    false,
                );
            }
        }
        if self.mute {
            return ("Microphone Off · Unmute to send audio.", false);
        }
        ("Microphone connected · Selected routes open", true)
    }
    fn audio_settings(&mut self, c: &mut Canvas, dx: f32) {
        let id = ix(&self.o["lang"]) == 1;
        let route_id = st(&self.o["outputDevice"]);
        let paired = !route(&self.dev, route_id).is_empty();
        let output = match route_id {
            "vb" => "CABLE Input (VB-CABLE)",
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
                293. + dx,
                406.,
                "input",
                "Input Device",
                selected(&self.dev["input"], &self.o["input"], "Select microphone").to_owned(),
            ),
            (293. + dx, 466., "outputDevice", "Output Device", output),
            (
                293. + dx,
                528.,
                "channel",
                "Input Channel",
                channel_name(channel),
            ),
            (
                764. + dx * 0.5,
                406.,
                "monitor",
                "Monitor Device",
                selected(&self.dev["output"], &self.o["monitor"], "Select headphones").to_owned(),
            ),
        ] {
            c.text(x, y + 6., title, 15., W);
            let a = r(x + 177., y - 17., 238. - dx * 0.35, 34.);
            if c.field(a, &value, k) {
                self.open(k, a.left(), a.bottom() + 5.)
            }
        }
        c.text(764. + dx * 0.5, 472., "Monitor Volume", 15., W);
        let v = ix(&self.o["volume"]).min(100);
        let x = 943. + dx * 0.5 + 1.68 * v as f32;
        c.line(943. + dx * 0.5, 467., 1111. + dx * 0.5, 467., 3., L);
        c.line(943. + dx * 0.5, 467., x, 467., 3., B);
        c.dot(x, 467., 6., W);
        c.label(
            1178. + dx * 0.5,
            472.,
            format!("{v}%"),
            15.,
            SKY,
            false,
            Align2::RIGHT_CENTER,
        );
        let res = c.hit(
            r(936. + dx * 0.5, 449., 182., 36.),
            "monitorVolume",
        );
        if let Some(p) = res.interact_pointer_pos() {
            self.o["volume"] =
                json!(((p.x - (943. + dx * 0.5)) / 1.68).round().clamp(0., 100.) as usize)
        }
        if res.double_clicked() {
            self.o["volume"] = json!(75)
        }
        let on = matches!(st(&self.o["output"]), "on" | "vb" | "micfx");
        for (x, y, label, state, help) in [
            (
                293. + dx,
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
                764. + dx * 0.5,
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
            c.dot(
                x + 386.
                    + 17.
                        * c.ui.ctx().animate_bool_with_time(
                            Id::new(("audio_toggle", label)),
                            state,
                            0.12,
                        ),
                y,
                7.,
                W,
            );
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
        let (hint, ok) = self.diagnostic();
        c.text(327. + dx, 699., hint, 14., if ok { SKY } else { RED });
        c.line(293. + dx, 631., 1177., 631., 1., L);
        c.icon("Info", 305. + dx, 660., 20., SKY);
        let status = if !paired {
            "Output unavailable. Choose a virtual device or install VB-CABLE."
        } else if !on {
            "Virtual microphone off"
        } else if self.o["outputDevice"] == "vb" {
            "Mic input in other apps · CABLE Output"
        } else {
            "Choose the corresponding microphone in the receiving app."
        };
        c.text(327. + dx, 666., status, 15., M);
    }
    fn buffer_control(&mut self, c: &mut Canvas, dx: f32) {
        c.text(292. + dx, 451., "Buffer Size", 15., W);
        let current = buffer_samples(&self.o);
        if self.o["mode"] != 4 {
            let label = if self.o["mode"] == 5 {
                "Minimum supported period".to_owned()
            } else if self.o["mode"] == 1 {
                "Device period · target 5 ms".to_owned()
            } else if current == 0 {
                "Managed by Windows".to_owned()
            } else {
                format!("{current} samples")
            };
            c.text(475. + dx, 451., label, 15., M);

            return;
        }
        let id = Id::new("custom-buffer-preview");
        let mut value = c.ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(current);
        let track = c.hit(r(469. + dx, 429., 190., 34.), "Drag to adjust buffer size");
        if !c.disabled {
            if let Some(p) = track.interact_pointer_pos() {
                value = (128. + (p.x - (475. + dx)) / 178. * 3968.)
                    .round()
                    .clamp(128., 4096.) as usize;
            }
        }
        let x = 475. + dx + 178. * (value - 128) as f32 / 3968.;
        c.line(475. + dx, 446., 653. + dx, 446., 3., L);
        c.line(475. + dx, 446., x, 446., 3., B);
        c.dot(x, 446., 6., W);
        let field = r(668. + dx, 429., 107., 34.);
        if c.disabled {
            c.text(676. + dx, 451., format!("{value} samples"), 14., M);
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
            475. + dx,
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
    fn settings(&mut self, c: &mut Canvas, s: usize, dx: f32) {
        if s == 5 {
            let id = ix(&self.o["lang"]) == 1;
            let url = if id {
                "https://micfx.pages.dev/?lang=id#faq"
            } else {
                "https://micfx.pages.dev/?lang=en#faq"
            };
            c.label(
                292. + dx,
                397.,
                if id { "Panduan MicFX" } else { "Using MicFX" },
                19.,
                W,
                true,
                Align2::LEFT_CENTER,
            );
            c.text(292.+dx,432.,if id {"Pelajari cara mengatur mikrofon, menyimpan preset, dan memakai MicFX di Discord atau OBS."} else {"Learn how to set up your microphone, save presets and use MicFX in Discord or OBS."},15.,M);
            let button = r(292. + dx, 463., 146., 40.);
            c.rect(button, 9, W);
            c.button_text(button, if id { "Buka FAQ" } else { "Open FAQ" });
            c.text(456. + dx, 489., "micfx.pages.dev", 14., M);
            if c.click(button, url) {
                c.ui.ctx().open_url(OpenUrl::new_tab(url));
            }
            self.updater
                .show(c, self.rec.is_some() || self.cal.open, &mut self.quit, dx);
            return;
        }
        if s == 0 {
            self.audio_settings(c, dx);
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
            c.text(292. + dx, y + 5., label, 15., W);
            if s == 3 && i < 3 && self.hot[i].1 == 0 {
                c.text(
                    476. + dx,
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
                "mode" => MODES[ix(v).min(5)].into(),
                _ => st(v).into(),
            };
            if c.field(
                r(
                    475. + dx,
                    y - 17.,
                    if k == "dir" { 680. - dx } else { 300. },
                    34.,
                ),
                &clip(&t, if k == "dir" { 77 } else { 32 }), k,
            ) {
                if k == "dir" {
                    if let Ok(path) = unsafe { pick(self.h, "folder") } {
                        self.o[k] = json!(path);
                        self.recovery_note.clear()
                    }
                } else {
                    self.open(k, 475. + dx, y + 22.)
                }
            }
        }
        let checks: &[(&str, &str, usize, usize)] = match s {
            3 => &[
                ("Mute Notifications", "alerts", 1, 0),
                ("Clipping Alerts", "clip", 1, 1),
                ("Shortcut Notifications", "shortcutNotices", 1, 2),
            ],
            4 => &[
                ("Show Tooltips", "tooltips", 0, 1),
                ("Start with Windows", "startup", 0, 2),
                ("Always on Top", "top", 0, 3),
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
                if col == 0 { 292. + dx } else { 801. + dx * 0.5 },
                395. + 51. * row as f32,
                label,
                on,
            ) {
                if k == "shortcutNotices" && !on {
                    self.o["alerts"] = json!(false);
                }
                if k == "alerts" && !on {
                    self.o["shortcutNotices"] = json!(false);
                }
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
            c.line(292. + dx, 497., 1177., 497., 1., L);
            c.text(292. + dx, 542., "Recording Recovery", 16., W);
            c.text(292.+dx,578.,"MicFX checks for interrupted recordings at startup and saves recovered copies separately.",14.,M);
            let check = r(292. + dx, 602., 170., 36.);
            let ready = self.rec.is_none() && self.recovery.is_none();
            c.rect(check, 8, if ready { W } else { M });
            c.button_text(check, "Check now");
            if ready && c.click(check, "Check the current recording folder") {
                self.scan_wav();
            }
            c.text(
                292. + dx,
                672.,
                if self.rec.is_some() {
                    "Stop recording to check for interrupted files."
                } else {
                    &self.recovery_note
                },
                14.,
                SKY,
            );
            c.text(820. + dx * 0.5, 400., "Sample Rate", 15., W);
            let label = crate::wav::label(ix(&self.o["sampleRate"]) as u32);
            if self.rec.is_some() {
                c.text(1005. + dx * 0.5, 400., &label, 14., M);
                c.hit(
                    r(990. + dx * 0.5, 378., 165., 34.),
                    "Stop recording to change sample rate",
                );
            } else if c.field(r(990. + dx * 0.5, 378., 165., 34.), &label, "rate") {
                self.open("sampleRate", 990. + dx * 0.5, 417.)
            }
        }
        if s == 1 {
            self.buffer_control(c, dx);
            let ms = num(&self.meter["lat"]);
            let color = if self.meter["capturing"] != true {
                M
            } else if ms < 20. {
                C::from_rgb(70, 212, 161)
            } else if ms < 35. {
                SKY
            } else if ms <= 50. {
                C::from_rgb(255, 192, 85)
            } else {
                RED
            };
            c.dot(815. + dx * 0.5, 395., 4., color);
            c.text(
                830. + dx * 0.5,
                502.,
                format!("Input dropouts   {}", ix(&self.meter["dropouts"])),
                15.,
                M,
            );
            c.text(830. + dx * 0.5, 553., "Processing rate   48 kHz", 15., M);
            if self.meter["capturing"] == true {
                c.text(830. + dx * 0.5, 604.,
                    format!("Effect delay   {:.1} ms", num(&self.meter["effectsMs"])), 15., M);
                if self.meter["virtualMs"].is_number() && self.meter["monitorMs"].is_number() {
                    c.text(830. + dx * 0.5, 655.,
                        format!("Monitor est.   {:.1} ms", num(&self.meter["monitorMs"])), 15., SKY);
                }
            }
            c.text(
                830. + dx * 0.5,
                400.,
                if self.meter["capturing"] == true {
                    let label = if self.meter["virtualMs"].is_number() {
                        "Virtual mic est."
                    } else if self.meter["monitorMs"].is_number() {
                        "Monitor est."
                    } else { "Input + FX est." };
                    format!("{label}   {:.1} ms", num(&self.meter["lat"]))
                } else {
                    "Estimated latency   —".into()
                },
                15.,
                SKY,
            );
            c.text(
                830. + dx * 0.5,
                451.,
                format!("DSP load   {:.1}%", num(&self.meter["busy"])),
                15.,
                SKY,
            )
        }
    }
    fn popup(&mut self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::new("tip_lang"), (self.o["tooltips"] == true).then_some(self.o["lang"] == 1)));
        if matches!(
            self.menu.as_str(),
            "unsaved" | "delete" | "create" | "rename" | "overwrite"
        ) {
            self.preset_modal(ctx);
            return;
        }
        let m = self.menu.clone();
        let above = matches!(m.as_str(), "bands" | "filter") || (m == "input" && self.pos.y > 700.);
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
            .fade_in(true)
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
                                            choices.push((json!("vb"), "CABLE Input (VB-CABLE)".into()));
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
                                        "effect" if slot=="20"=>{for (i,label) in NOISE.iter().enumerate(){choices.push((json!(i),label.to_string()));}}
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
                                        "effect" if slot=="20"=>json!(noise(&self.f)),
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
                                            "effect" if slot=="20"=>set_noise(&mut self.f,ix(&v)),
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
    fn remove_personal(&mut self, i: usize) {
        let removed = self.custom.remove(i);
        let active = self.name == st(&removed["name"]);
        if active {
            self.name = "Neutral".into();
            self.base = self.d["presets"][0].clone();
        }
        self.close();
        self.toast("Preset deleted");
        self.deleted = Some((i, removed, active));
    }
    fn preset_modal(&mut self, ctx: &Context) {
        let mode = self.menu.clone();
        let deleting = mode == "delete";
        let switching = mode == "unsaved" && self.save_as.is_none();
        let renaming = mode == "rename";
        let naming = self.save_as.is_some();
        let name = self
            .target_preset
            .map(|i| st(&self.custom[i]["name"]))
            .unwrap_or(&self.name)
            .to_owned();
        let (icon, title, detail, primary) = match mode.as_str() {
            "delete" => (
                "Trash2",
                "Delete preset?",
                format!("“{name}” will be removed from My Presets. This can’t be undone."),
                "Delete",
            ),
            "rename" => (
                "Pencil",
                "Rename preset",
                format!("Choose a new name for “{name}”."),
                "Rename",
            ),
            "overwrite" => (
                "Save",
                "Save changes?",
                format!("Replace the saved settings for “{name}” with your current settings?"),
                "Save",
            ),
            _ if naming => (
                "Save",
                "Save new preset",
                "Save your current settings to My Presets.".into(),
                "Save",
            ),
            _ => (
                "Save",
                "Unsaved changes",
                format!("Save changes to “{name}” before switching?"),
                if self.personal_index().is_some() {
                    "Save"
                } else {
                    "Save As"
                },
            ),
        };
        let accent = if deleting { RED } else { SKY };
        let response = Modal::new(Id::new("unsaved_dialog"))
            .backdrop_color(C::from_black_alpha(160))
            .frame(
                Frame::new()
                    .fill(C::from_rgb(24, 27, 37))
                    .corner_radius(18)
                    .inner_margin(24)
                    .stroke((1., C::from_rgb(61, 66, 81))),
            )
            .show(ctx, |ui| {
                ui.set_width(400.);
                ui.horizontal(|ui| {
                    let (a, _) = ui.allocate_exact_size(vec2(42., 42.), Sense::hover());
                    let c = Canvas {
                        skin: &self.skin,
                        ui,
                        disabled: false,
                    };
                    c.rect(a, 13, accent.gamma_multiply(0.15));
                    c.icon(icon, a.center().x, a.center().y, 21., accent);
                    ui.add_space(6.);
                    ui.label(
                        RichText::new(title)
                            .family(FontFamily::Name("bold".into()))
                            .size(20.)
                            .color(W),
                    );
                });
                ui.add_space(12.);
                ui.label(
                    RichText::new(detail)
                        .size(15.)
                        .color(C::from_rgb(193, 199, 216)),
                );
                let mut valid = true;
                let mut enter = false;
                if let Some(input) = self.save_as.as_mut() {
                    ui.add_space(14.);
                    let focus = ui.memory(|m| m.focused().is_none());
                    let edit = Frame::new()
                        .fill(C::from_rgb(14, 16, 23))
                        .corner_radius(9)
                        .inner_margin(11)
                        .stroke((1., L))
                        .show(ui, |ui| {
                            ui.add(
                                TextEdit::singleline(input)
                                    .desired_width(376.)
                                    .frame(false)
                                    .char_limit(30)
                                    .hint_text("Preset name")
                                    .text_color(W)
                                    .font(FontId::new(15., FontFamily::Name("regular".into()))),
                            )
                        })
                        .inner;
                    if focus {
                        edit.request_focus();
                    }
                    enter = edit.lost_focus() && ui.input(|i| i.key_pressed(EKey::Enter));
                    let text = input.trim().to_owned();
                    valid = self.unique(&text);
                    if !text.is_empty() && !valid && text != name {
                        ui.colored_label(RED, "That name is already in use.");
                    }
                }
                ui.add_space(22.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.;
                    let btn =
                        |ui: &mut Ui, label: &str, width: f32, bg: C, fg: C, enabled: bool| {
                            ui.add_enabled(
                                enabled,
                                Button::new(
                                    RichText::new(label)
                                        .size(14.)
                                        .color(fg)
                                        .family(FontFamily::Name("bold".into())),
                                )
                                .min_size(vec2(width, 40.))
                                .corner_radius(10)
                                .fill(bg)
                                .stroke(Stroke::NONE),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        };
                    let cancel = btn(ui, "Cancel", 100., C::from_rgb(41, 45, 58), W, true);
                    let discard = if switching {
                        btn(ui, "Discard", 124., C::TRANSPARENT, RED, true)
                    } else {
                        ui.add_space(136.);
                        false
                    };
                    let save = btn(
                        ui,
                        primary,
                        140.,
                        if deleting {
                            C::from_rgb(201, 51, 63)
                        } else {
                            C::from_rgb(0, 106, 210)
                        },
                        C::WHITE,
                        valid,
                    );
                    if cancel {
                        self.close();
                    } else if discard {
                        let next = self.pending.take();
                        self.load_preset(next);
                    } else if valid && (save || enter) {
                        match mode.as_str() {
                            "delete" => self.remove_personal(self.target_preset.unwrap()),
                            "overwrite" => {
                                self.custom[self.target_preset.unwrap()]["state"] = self.f.clone();
                                self.base = self.f.clone();
                                self.close();
                                self.toast("Preset saved");
                            }
                            "rename" | "create" => {
                                let new = self.save_as.take().unwrap().trim().to_owned();
                                if renaming {
                                    self.custom[self.target_preset.unwrap()]["name"] = json!(new);
                                    if name == self.name {
                                        self.name = new;
                                    }
                                } else {
                                    self.custom.push(json!({"name":new,"state":self.f}));
                                    self.name = new;
                                    self.base = self.f.clone();
                                }
                                self.close();
                                self.toast(if renaming {
                                    "Preset renamed"
                                } else {
                                    "Preset saved"
                                });
                            }
                            _ => self.save_and_switch(),
                        }
                    }
                });
            });
        if response.backdrop_response.clicked() {
            self.close();
        }
    }
    fn presets(&mut self, ui: &mut Ui) {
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
            if ui
                .add(
                    Button::new(RichText::new("+ Save New").color(W).size(14.))
                        .min_size(vec2(130., 36.))
                        .corner_radius(9)
                        .fill(C::from_rgb(0, 106, 210)),
                )
                .clicked()
            {
                self.menu = "create".into();
                self.save_as = Some(String::new());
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
                        self.custom.push(item);
                        self.toast("Preset imported")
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
                    self.target_preset = Some(i);
                    self.menu = "overwrite".into();
                }
                if glyph(ui, &self.skin, "Pencil") {
                    self.target_preset = Some(i);
                    self.save_as = Some(name.clone());
                    self.menu = "rename".into();
                }
                if glyph(ui, &self.skin, "Trash2") {
                    remove = true
                }
            });
            if remove {
                if self.o["confirmDelete"] == true {
                    self.target_preset = Some(i);
                    self.menu = "delete".into();
                } else {
                    self.remove_personal(i);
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
        let disabled = c.disabled;
        c.disabled |= self.cal.issue.is_some();
        let s = self.cal.issue.map(|issue| issue.start as f32)
            .or(self.cal.retry).unwrap_or_else(|| num(&self.meter["frames"]) / 48000.);
        let n = if !self.cal.result.is_null() {
            4
        } else if self.cal.started.is_none() && self.cal.issue.is_none() {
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
            if self.cal.pending.is_some() { "Tuning your voice" } else { [
                "Choose your sound",
                "Stay quiet for 5 seconds",
                "Speak at your normal volume",
                "Project your voice",
                "Your sound is ready",
            ][n] },
            37.,
            W,
        );
        c.text(
            280.,
            208.,
            if self.cal.pending.is_some() { "Checking your EQ and output level against the recording." } else { [
                "Choose a starting point. We’ll listen to your room and voice for 20 seconds.",
                "Keep your usual setup. We’ll measure the background noise around your microphone.",
                "Read the line below at your usual pace. Keep the microphone at the same distance.",
                "Speak a little louder than usual for 5 seconds. There’s no need to shout.",
                "Compare both versions before applying your settings.",
            ][n] },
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
                if self.cal.pending.is_some() { "PROCESSING" } else if n == 1 { "ROOM LEVEL" } else { "READ ALOUD" },
                12.,
                M,
            );
            bold(
                c,
                280.,
                585.,
                &match n {
                    _ if self.cal.pending.is_some() => "Analyzing your recording…".into(),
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
            let elapsed = (s - start as f32).max(0.);
            let recent = self.cal.levels.iter().take((s * 20.) as usize + 1)
                .skip(start * 20 + 4).rev().take(32).copied().fold(0f32, f32::max);
            let hint = if self.cal.pending.is_some() || self.cal.issue.is_some() {
                None
            } else if self.cal.clipped {
                Some("Input clipped. Lower the microphone level.")
            } else if n > 1 && elapsed > 1.8 && recent < 0.0003 {
                Some("No voice detected. Check your microphone.")
            } else if n > 1 && elapsed > 1.8 && recent < 0.0035 {
                Some("Move a little closer to the microphone.")
            } else {
                None
            };
            if let Some(hint) = hint {
                c.text(280., 648., hint, 15., C::from_rgb(255, 193, 105));
            } else if self.cal.pending.is_some() {
                c.text(280., 648., "You can stop speaking now.", 15., M);
            }
            if let Some(issue) = self.cal.issue {
                c.disabled = disabled;
                c.rect(r(0., 0., 1250., 790.), 0, C::from_black_alpha(160));
                c.rect(r(395., 303., 460., 184.), 17, C::from_rgb(29, 32, 44));
                bold(c, 420., 348., issue.title, 21., W);
                c.text(420., 383., issue.hint, 15., M);
                if btn(c, 567., 115., "Cancel", false, 421.) {
                    self.end_cal();
                } else if btn(c, 694., 136., "Retry Step", true, 421.) {
                    self.retry_cal(issue.start);
                }
                return;
            }
            if btn(c, 909., 136., "Cancel", false, 736.) {
                self.end_cal();
                return;
            }
            if self.cal.pending.is_some() {
                c.text(1058., 760., "Analyzing…", 15., SKY);
            } else if btn(c, 1058., 151., "Retry Step", false, 736.) {
                self.retry_cal(start);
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
                        "Enhanced" => json!({"patch":self.live_patch(f,[false;6])}),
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
            let toggle = r(986., 370., 222., 42.);
            c.text(1000., 398., "Calibration Details", 15., SKY);
            c.icon(if self.cal.details { "Minus" } else { "ChevronDown" }, 1190., 393., 18., SKY);
            if c.click(toggle, "Calibration Details") {
                self.cal.details = !self.cal.details;
            }
            if self.cal.details {
                let values = [
                    format!("{} dB", num(&f["b"][0])),
                    format!("{} dB", num(&f["b"][1])),
                    format!("{} Hz", f["b"][2]),
                    format!("{}%", num(&f["params"][6][0])),
                    format!("{} dB", num(&f["params"][1][0])),
                    format!("{} dB", num(&f["params"][0][0])),
                    format!("{}:1", f["params"][0][1]),
                    if f["on"]["21"] == true {
                        format!("{:.1} kHz", num(&f["params"][8][0]) / 1000.)
                    } else { "Off".into() },
                    "Adaptive Vocal EQ".into(),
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
            }
            c.text(
                280.,
                684.,
                "Preview plays through Monitor Device. Use headphones.",
                14.,
                M,
            );
            if btn(c, 852., 165., "Recalibrate", false, 736.) {
                self.begin_cal(j);
                return;
            }
            if btn(c, 1029., 181., "Apply Settings", true, 736.) {
                self.f = f.clone();
                self.band = 0;
                self.end_cal();
            }
        }
    }
    fn retry_cal(&mut self, start: usize) {
        let a = &mut self.cal;
        let end = match start { 0 => 100, 5 => 300, _ => 400 };
        for v in a.levels.iter_mut().take(end).skip(start * 20) {
            *v = 0.;
        }
        a.issue = None;
        a.clipped = false;
        a.started = Some(Instant::now());
        a.retry = Some(start as f32);
        self.send(Command::Sample(json!({"retry":start*48000})))
    }
    fn begin_cal(&mut self, j: usize) {
        if self.voice_open { self.exit_voice(); }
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
        a.clipped |= num(&self.meter["raw"]) >= 0.997;
        let i = (s * 20.) as usize;
        if i <= 400 {
            if a.levels.len() <= i {
                a.levels.resize(i + 1, rms);
            }
            a.levels[i] = rms;
        }
        if let Some(rx) = &a.pending {
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(crate::dsp::calibration::Issue::INTERRUPTED),
            };
            a.pending = None;
            a.started = None;
            match result {
                Ok(f) => a.result = f,
                Err(issue) if issue == crate::dsp::calibration::Issue::INTERRUPTED => {
                    self.begin_cal(self.cal.profile);
                    self.toast(issue.hint);
                }
                Err(issue) => a.issue = Some(issue),
            }
        } else if s >= 20. {
            // Keep the capture thread free of spectrum and trial DSP work.
            let (tx, samples) = mpsc::channel::<crate::dsp::calibration::Clip>();
            let (done, result) = mpsc::channel();
            let profile = a.profile;
            let ultra = self.o["mode"] == 5;
            a.pending = Some(result);
            let _ = std::thread::Builder::new().name("MicFX calibration".into()).spawn(move || {
                if let Ok(clip) = samples.recv_timeout(Duration::from_secs(2)) {
                    let _ = done.send(crate::dsp::calibration::calibrate(&clip, profile, ultra));
                }
            });
            self.send(Command::Analyze(tx));
        }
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
    let res = if NOISE.contains(&t) {
        let Some(lang) = ui.data(|d| d.get_temp::<Option<bool>>(Id::new("tip_lang")).flatten()) else { return res.clicked() };
        res.on_hover_text(crate::tips::control(t, lang))
    } else { res };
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
        5 => 128,
        1 => 256,
        2 => 768,
        3 => 2048,
        4 => ix(&opts["buffer"]).clamp(128, 4096),
        _ => 0,
    }
}
const NOISE: [&str; 4] = ["Noise Reduction", "AI Gaming", "AI Quality", "Adaptive"];
const MODES: [&str; 6] = [
    "Automatic",
    "Low Latency",
    "Balanced",
    "Stable",
    "Custom",
    "Ultra Low Latency",
];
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
        Voice(crate::voice_test::Action),
        Sample(Value),
        Analyze(mpsc::Sender<crate::dsp::calibration::Clip>),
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
    fn tooltip_preference_persists() {
        let (ctx, mut app, _rx) = harness("tooltip-toggle");
        assert_eq!(app.o["tooltips"], true);
        let skin = app.skin.clone();
        for enabled in [false, true] {
            let p = pos2(656.,446.);
            for pressed in [None, Some(true), Some(false)] {
                let mut events = vec![Event::PointerMoved(p)];
                if let Some(pressed) = pressed {
                    events.push(Event::PointerButton {pos:p,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE});
                }
                let _ = ctx.run(RawInput { screen_rect: Some(r(0.,0.,1250.,790.)), events, ..Default::default() }, |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        app.settings(&mut Canvas { ui, skin: &skin, disabled:false }, 4, 0.);
                    });
                });
            }
            assert_eq!(app.o["tooltips"], enabled);
            app.persist();
            let (_, loaded, _) = harness("tooltip-toggle");
            assert_eq!(loaded.o["tooltips"], enabled);
        }
        let _ = fs::remove_file(&app.path);
    }
    #[test]
    fn voice_tip_waits_then_clears_on_exit_hover() {
        let (ctx, mut app, _rx) = harness("voice-tip");
        app.voice_open = true;
        app.meter = json!({"voice":{"playing":true,"frames":96000,"position":4000}});
        let skin = app.skin.clone();
        let mut frame = |time, x, enabled| {
            let out = ctx.run(RawInput {
                time: Some(time),
                screen_rect: Some(r(0.,0.,1250.,790.)),
                events: vec![Event::PointerMoved(pos2(x,757.))],
                ..Default::default()
            }, |ctx| {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    let mut c = Canvas { ui, skin: &skin, disabled: false };
                    app.voice_footer(&mut c);
                    c.footer_hint(true, false, enabled);
                });
            });
            out.shapes.into_iter().find_map(|s| match s.shape {
                Shape::Text(t) if t.galley.text() == crate::tips::control("hearDry", false) =>
                    Some(t.pos.y + t.galley.size().y),
                _ => None,
            })
        };
        frame(0.,745.,true);
        frame(0.01,745.,true);
        assert!(frame(0.45,745.,true).is_none());
        assert!(frame(0.6,745.,true).unwrap() < 724.);
        assert!(frame(0.61,835.,true).is_none());
        frame(0.7,745.,false);
        assert!(frame(1.3,745.,false).is_none());
        assert!(frame(1.31,745.,true).is_none());
    }
    #[test]
    fn selected_device_returns_and_auto_gain_survives() {
        let (_, mut app, rx) = harness("reconnect24");
        app.o["input"] = json!("physical");
        app.f["autoGain"] = json!(true);
        let saved = serde_json::to_string(&app.f).unwrap();
        app.f = serde_json::from_str(&saved).unwrap();
        assert!(valid(&app.d, &app.f));
        let mut active = Value::Null;
        for connected in [true, false, true] {
            app.dev["input"] = if connected {
                json!({"def":"other", "list":[["physical","Microphone"]]})
            } else { json!({"def":"other","list":[]}) };
            app.sync();
            let Command::Config(config) = rx.try_recv().unwrap() else { panic!() };
            assert_eq!(config["input"], if connected { "physical" } else { "" });
            assert_eq!(config["patch"]["auto_gain"], true);
            if !active.is_null() { assert_eq!(active, config["patch"]); }
            active = config["patch"].clone();
        }
        let key = app.last["transition"].clone();
        app.name = "Another preset".into();
        app.sync();
        assert_ne!(app.last["transition"], key);
    }
    #[test]
    fn routing_status() {
        let (_, mut app, _) = harness("routing");

        assert!(!app.diagnostic().1);
        app.dev = json!({"input":{"def":"mic"}});
        app.o["input"] = json!("");
        app.o["output"] = json!("");
        app.meter = json!({"capturing":true});
        app.listen = false;
        app.mute = false;
        assert!(app.diagnostic().1);
        app.o["output"] = json!("on");
        assert!(!app.diagnostic().1);
    }
    #[test]
    fn tray_preset_and_settings() {
        let (_, mut app, _) = harness("tray19");
        app.custom.clear();
        app.o["confirmChange"] = json!(true);
        app.f["eq"] = json!(2);
        app.base["eq"] = json!(0);
        tray::select(&mut app, 100);
        assert_eq!(app.menu, "unsaved");
        assert_eq!(app.pending["name"], "Neutral");
        app.close();
        app.f = app.base.clone();
        tray::select(&mut app, 119);
        assert_eq!(app.name, "Gaming Clear");
        tray::select(&mut app, 6);
        assert_eq!(app.setting, Some(0));
    }
    #[test]
    fn tray_exit_overrides_hide_and_survives_redraw_order() {
        let (_, mut app, _) = harness("tray-exit");
        TRAY.set(true);
        app.o["close"] = json!(false); // Ignore legacy preferences.
        assert!(app.should_hide_on_close(true));
        for close_first in [true, false] {
            app.quit = false;
            EXIT_REQUESTED.set(true);
            assert!(!app.should_hide_on_close(close_first));
            assert!(app.quit);
            assert!(!app.should_hide_on_close(true));
            assert!(app.quit);
        }
        TRAY.set(false);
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
        assert!(dispatch_background((), 1));
        assert_eq!(NOTICES.get(), 0);
        app.reconcile_tray();
        app.o["shortcutNotices"] = json!(true);
        app.sync();
        assert!(dispatch_background((), 0));
        assert_eq!(NOTICES.get(), 1);
        app.reconcile_tray();
        HOT.set(1);
        app.apply_shortcuts();
        assert_eq!(NOTICES.get(), 2);
        for slot in [1, 2] {
            assert!(dispatch_background((), slot));
        }
        assert_eq!(NOTICES.get(), 4);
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
    fn undo_restores_saved_preset() {
        let (_, mut app, _) = harness("undo17");
        app.name = "Test preset".into();
        app.custom = vec![json!({"name":app.name,"state":app.f})];
        let before = app.custom.clone();
        app.remove_personal(0);
        assert!(app.custom.is_empty());
        app.undo_delete();
        assert_eq!(app.custom, before);
        assert_eq!(app.name, "Test preset");
    }
    #[test]
    fn preset_modal_actions() {
        let (ctx, mut app, _) = harness("personal_modals");
        app.custom.clear();
        for (mode, offset) in [
            ("create", 320.),
            ("rename", 320.),
            ("overwrite", 320.),
            ("delete", 44.),
            ("delete", 320.),
        ] {
            app.menu = mode.into();
            if mode != "create" {
                app.target_preset = Some(0);
            }
            if mode == "create" {
                app.save_as = Some("First".into());
            }
            if mode == "rename" {
                app.save_as = Some("Second".into());
            }
            if mode == "overwrite" {
                app.f["eq"] = json!(2);
            }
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
            assert!(app.menu.is_empty(), "{mode}");
            match mode {
                "create" => assert_eq!(app.name, "First"),
                "rename" => assert_eq!(app.name, "Second"),
                "overwrite" => assert_eq!(app.custom[0]["state"]["eq"], 2),
                _ => assert_eq!(app.custom.len(), if offset < 100. { 1 } else { 0 }),
            }
        }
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
            for pressed in [None, Some(true), Some(false), None, None]
                .into_iter()
                .chain(std::iter::repeat_n(None, if y == 35. { 14 } else { 0 }))
            {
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
        click(&mut app, 757., 756.);
        assert!(app.voice_open);
        click(&mut app, 560., 756.);
        app.meter = json!({"voice":{"recording":true,"frames":96000}});
        click(&mut app, 560., 756.);
        app.meter = json!({"voice":{"playing":true,"frames":96000,"position":4000}});
        for x in [745.,670.,475.,421.,835.] { click(&mut app, x, 756.); }
        assert!(!app.voice_open);
        let actions: Vec<_> = rx.try_iter().filter_map(|cmd| match cmd {
            Command::Voice(a) => Some(a), _ => None
        }).collect();
        assert_eq!(actions, [VoiceAction::Record,VoiceAction::Stop,VoiceAction::Bypass,
            VoiceAction::Loop,VoiceAction::Play,VoiceAction::Record,VoiceAction::Exit]);
        for mode in [1, 2, 0] {
            click(&mut app, 925. + mode as f32 * 108., 319.);
            assert_eq!(app.f["eq"], mode);
            click(&mut app, 1092., 381.);
            assert_eq!(app.f["autoGain"], true);
            click(&mut app, 1092., 381.);
            assert!(app.f["autoGain"].is_null());
            if mode == 2 {
                let spectrum = app.o["spectrum"] == true;
                click(&mut app, 938., 660.);
                assert_eq!(app.o["spectrum"], !spectrum);
                click(&mut app, 630., 660.);
                assert_eq!(app.menu, "filter");
                app.close();
            }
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
        let Command::Analyze(send) = rx.try_recv().unwrap() else {panic!("expected clip request")};
        let mut bad = crate::dsp::calibration::test_clip();
        bad[240000..720000].fill(0.);
        send.send(bad.into()).unwrap();
        for _ in 0..500 {
            app.measure();
            if app.cal.started.is_none() { break }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(app.cal.issue.unwrap().start, 5);
        click(&mut app, 95., 100.);
        assert!(app.cal.issue.is_some());
        click(&mut app, 760., 441.);
        assert!(app.cal.issue.is_none());
        assert!(matches!(rx.try_recv(), Ok(Command::Sample(x)) if x["retry"] == 240000));
        app.measure(); // stale 20s meter from the first attempt
        assert!(app.cal.pending.is_none());
        app.meter["frames"] = json!(244800);
        app.measure();
        assert_eq!(app.cal.levels[350], 0.1);
        app.meter["frames"] = json!(960000);
        app.measure();
        let Command::Analyze(send) = rx.try_recv().unwrap() else {panic!("expected retry analysis")};
        send.send(crate::dsp::calibration::test_clip().into()).unwrap();
        for _ in 0..500 {
            app.measure();
            if app.cal.started.is_none() {break}
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.cal.result.is_object());
        assert!(!app.cal.details);
        click(&mut app, 1080., 390.);
        assert!(app.cal.details);
        click(&mut app, 1080., 390.);
        assert!(!app.cal.details);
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
        assert_eq!(app.o["compact"], true);
        click(&mut app, 944., 467.);
        assert_eq!(app.o["volume"], 50);
        app.setting = Some(3);
        app.o["alerts"] = json!(true);
        click(&mut app, 1070., 497.);
        assert_eq!(app.o["shortcutNotices"], true);
        assert_eq!(app.o["alerts"], false);
        click(&mut app, 1070., 395.);
        assert_eq!(app.o["shortcutNotices"], false);
        app.setting = Some(1);
        click(&mut app, 36., 35.);
        assert_eq!(app.o["compact"], false);
        click(&mut app, 36., 35.);
        assert_eq!(app.o["compact"], true);
        assert_eq!(app.setting, Some(1));
        click(&mut app, 327., 395.);
        assert_eq!(app.menu, "mode");
        assert!((app.pos.x - 309.).abs() < 1.);
        app.close();
        click(&mut app, 36., 283.);
        assert_eq!(app.setting, Some(2));
        click(&mut app, 36., 234.);
        assert_eq!(app.setting, Some(1));
        click(&mut app, 36., 35.);
        assert_eq!(app.o["compact"], false);
        for mode in [0, 5, 4, 1, 4] {
            click(&mut app, 520., 395.);
            assert_eq!(app.menu, "mode");
            let a = menu_rect(&app);
            assert!(a.height() >= 190., "Buffer Mode shrank to {a:?}");
            click(&mut app, 520., a.top() + 25. + 37. * mode as f32);
            assert_eq!(app.o["mode"], mode);
            app.sync();
            assert_eq!(app.last["patch"]["ultra"], mode == 5);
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
        click(&mut app, 517., 757.);
        assert!(rx
            .try_iter()
            .any(|cmd| matches!(cmd, Command::Record(_, _, 44100))));
        app.rec = Some(Instant::now());
        click(&mut app, 1080., 395.);
        assert!(app.menu.is_empty());
        app.rec = None;
        app.setting = None;
        click(&mut app, 36., 35.);
        assert_eq!(app.o["compact"], true);
        click(&mut app, 220., 85.);
        assert_eq!(app.menu, "presets");
        let a = menu_rect(&app);
        assert!(a.width() <= 525., "{a:?}");
        app.close();
        click(&mut app, 36., 35.);
        assert_eq!(app.o["compact"], false);
        app.tab = 2;
        app.sel[2] = 0;
        for row in [1, 2, 3, 0] {
            click(&mut app, 399., 418.);
            assert_eq!(app.menu, "effect");
            let a = menu_rect(&app);
            click(&mut app, a.left() + 55., a.top() + 25. + row as f32 * 37.);
            assert_eq!(noise(&app.f), row);
        }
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
    fn toast_stress() {
        let (ctx, mut app, _) = harness("toast-memory");
        let skin = app.skin.clone();
        for i in 0..1200 {
            if i % 12 == 0 {
                app.toast("Preset saved");
            }
            app.toast_start = Instant::now() - Duration::from_millis((i % 12) * 20);
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(r(0., 0., 1250., 790.)),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        app.island(&mut Canvas {
                            ui,
                            skin: &skin,
                            disabled: false,
                        });
                    });
                },
            );
            if i == 299 || i == 1199 {
                if let Ok(stats) = fs::read_to_string("/proc/self/status") {
                    println!(
                        "frame {i}: {:?}",
                        stats.lines().find(|l| l.starts_with("VmRSS:"))
                    );
                }
            }
        }
        assert!(app.tip.len() < 64);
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
        // Check both the idle line and an active waveform on every panel.
        for active in [false, true] {
            app.meter = if active {
                json!({"peak":0.2,"wave":[128,-64,28,60]})
            } else {
                Value::Null
            };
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
                        if active {
                            assert!(output.shapes.len() > 205);
                        }
                        assert!(output
                            .shapes
                            .iter()
                            .any(|s| matches!(s.shape, Shape::Text(_))));
                        assert!(output
                            .shapes
                            .iter()
                            .any(|s| matches!(s.shape, Shape::Rect(_))));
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
}
#[cfg(all(test, not(windows)))]
use test_host::*;
