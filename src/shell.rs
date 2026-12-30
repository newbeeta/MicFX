use crate::audio::Command;
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    fs,
    mem::size_of,
    path::PathBuf,
    ptr,
    sync::mpsc,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader, WinRT::EventRegistrationToken},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
thread_local! {
static VIEW:RefCell<Option<ICoreWebView2Controller>>=const{RefCell::new(None)};
static HOT:Cell<bool>=const{Cell::new(false)};
static EXIT:Cell<bool>=const{Cell::new(false)};
static HIDE:Cell<bool>=const{Cell::new(false)};
static ACTION:Cell<i32>=const{Cell::new(0)};
static TRAY:Cell<bool>=const{Cell::new(false)};
}
const WM_TRAY: u32 = WM_APP + 12;
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            if wp.0 == SIZE_MINIMIZED as usize && HIDE.get() && TRAY.get() {
                let _ = ShowWindow(h, SW_HIDE);
            } else {
                VIEW.with(|c| {
                    if let Some(ctrl) = c.borrow().as_ref() {
                        let mut r = RECT::default();
                        let _ = GetClientRect(h, &mut r);
                        let _ = ctrl.SetBounds(r);
                    }
                })
            }
        }
        WM_HOTKEY => HOT.set(true),
        WM_CLOSE => EXIT.set(true),
        WM_DESTROY => PostQuitMessage(0),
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
                    ACTION.set(
                        TrackPopupMenu(
                            menu,
                            TPM_RETURNCMD | TPM_RIGHTBUTTON,
                            pt.x,
                            pt.y,
                            0,
                            h,
                            None,
                        )
                        .0,
                    );
                    let _ = DestroyMenu(menu);
                }
            } else if [WM_LBUTTONUP, WM_LBUTTONDBLCLK].contains(&(lp.0 as u32)) {
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
            }
        }
        WM_DPICHANGED => {
            let r = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(
                h,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER,
            );
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    LRESULT(0)
}
fn u16copy(out: &mut [u16], s: &str) {
    for (d, v) in out.iter_mut().zip(s.encode_utf16()) {
        *d = v
    }
}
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
fn base() -> PathBuf {
    let bin = std::env::current_exe().unwrap_or_default();
    let dir = bin.parent().unwrap_or_else(|| std::path::Path::new("."));
    if dir.join("portable.flag").exists() {
        return dir.join("Data");
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("MicFX")
}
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
        RegSetValueExW(k, w!("MicFX"), 0, REG_SZ, Some(&arg))
    } else {
        RegDeleteValueW(k, w!("MicFX"))
    };
    let _ = RegCloseKey(k);
    if op != ERROR_FILE_NOT_FOUND {
        op.ok()?
    }
    Ok(())
}
unsafe fn web(h: HWND) -> Result<(ICoreWebView2Controller, ICoreWebView2)> {
    let dir = HSTRING::from(base().join("WebView").as_os_str());
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &dir, None, &cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |v, e| {
            v?;
            let _ = tx.send(e);
            Ok(())
        }),
    )
    .map_err(|e| format!("{e:?}"))?;
    let env = rx.recv()?.ok_or("WebView2 Runtime unavailable")?;
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |cb| {
            env.CreateCoreWebView2Controller(h, &cb)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |v, c| {
            v?;
            let _ = tx.send(c);
            Ok(())
        }),
    )
    .map_err(|e| format!("{e:?}"))?;
    let c = rx.recv()?.ok_or("WebView2 initialization failed")?;
    let mut r = RECT::default();
    GetClientRect(h, &mut r)?;
    c.SetBounds(r)?;
    c.SetIsVisible(true)?;
    let view = c.CoreWebView2()?;
    let prefs = view.Settings()?;
    prefs.SetIsScriptEnabled(true)?;
    prefs.SetIsWebMessageEnabled(true)?;
    prefs.SetAreDevToolsEnabled(false)?;
    prefs.SetAreDefaultContextMenusEnabled(false)?;
    prefs.SetIsZoomControlEnabled(false)?;
    prefs.SetIsStatusBarEnabled(false)?;
    if let Ok(options) = prefs.cast::<ICoreWebView2Settings3>() {
        let _ = options.SetAreBrowserAcceleratorKeysEnabled(false);
    }
    if let Ok(ctrl) = c.cast::<ICoreWebView2Controller4>() {
        let _ = ctrl.SetAllowExternalDrop(false);
    }
    Ok((c, view))
}
unsafe fn mainloop() -> Result<()> {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    let dir = base();
    fs::create_dir_all(&dir)?;
    let cfg = dir.join("state.json");
    let instance = LibraryLoader::GetModuleHandleW(None)?;
    let ic = LoadIconW(instance, PCWSTR(101 as *const u16))
        .or_else(|_| LoadIconW(None, IDI_APPLICATION))?;
    let name = w!("MicFXVoiceDesktop");
    if let Ok(prev) = FindWindowW(name, None) {
        let _ = ShowWindow(prev, SW_RESTORE);
        let _ = SetForegroundWindow(prev);
        return Ok(());
    }
    let class = WNDCLASSW {
        hInstance: instance.into(),
        hIcon: ic,
        lpszClassName: name,
        lpfnWndProc: Some(proc),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        ..Default::default()
    };
    RegisterClassW(&class);
    let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    let width = (1250 * GetDpiForSystem() as i32 / 96)
        .min(sw - 40)
        .min((sh - 90) * 1250 / 790)
        .max(600);
    let h = CreateWindowExW(
        WS_EX_APPWINDOW,
        name,
        w!("MicFX"),
        WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
        (sw - width) / 2,
        (sh - width * 790 / 1250) / 2,
        width,
        width * 790 / 1250,
        None,
        None,
        instance,
        None,
    )?;
    let (ctrl, view) = web(h)?;
    VIEW.with(|v| *v.borrow_mut() = Some(ctrl.clone()));
    let (tx, rx) = mpsc::channel::<Value>();
    let mut token = EventRegistrationToken::default();
    view.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut msg = PWSTR(ptr::null_mut());
                a.WebMessageAsJson(&mut msg)?;
                let msg = CoTaskMemPWSTR::from(msg);
                if let Ok(v) = serde_json::from_str(&msg.to_string()) {
                    let _ = tx.send(v);
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    let html = dir.join("interface-060.html");
    fs::write(&html, include_bytes!(concat!(env!("OUT_DIR"), "/ui.html")))?;
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    UrlCreateFromPathW(
        &HSTRING::from(html.as_os_str()),
        PWSTR(buf.as_mut_ptr()),
        &mut len,
        0,
    )?;
    let url = String::from_utf16(&buf[..len as usize])?;
    let target = html.to_string_lossy().into_owned();
    let _ = fs::write(dir.join("startup.log"), "Loading local interface");
    view.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, arg| {
            if let Some(a) = arg {
                let mut src = PWSTR::null();
                a.Uri(&mut src)?;
                let uri = CoTaskMemPWSTR::from(src).to_string();
                let mut path = vec![0u16; 32768];
                let mut count = path.len() as u32;
                if !uri.starts_with("file:///")
                    || PathCreateFromUrlW(
                        &HSTRING::from(&uri),
                        PWSTR(path.as_mut_ptr()),
                        &mut count,
                        0,
                    )
                    .is_err()
                    || !String::from_utf16_lossy(
                        &path[..path.iter().position(|v| *v == 0).unwrap_or(path.len())],
                    )
                    .eq_ignore_ascii_case(&target)
                {
                    let _ = fs::write(base().join("startup.log"), "Local navigation blocked");
                    a.SetCancel(true)?
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    view.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(|_, a| {
            if let Some(a) = a {
                a.SetHandled(true)?
            }
            Ok(())
        })),
        &mut token,
    )?;
    view.Navigate(&HSTRING::from(url))?;
    let _ = ShowWindow(h, SW_SHOW);
    let _ = SetForegroundWindow(h);
    TRAY.set(notify(h, ic, "", NIM_ADD));
    SetTimer(h, 2, 25, None);
    let send = |v: Value| {
        let _ = view.PostWebMessageAsJson(&HSTRING::from(v.to_string()));
    };
    let err = |v: String| send(json!({"event":"error","text":v}));
    let docs = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None)
        .map(|p| {
            let v = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0.cast()));
            v
        })
        .unwrap_or_default();
    let fallback = PathBuf::from(docs).join("MicFX").join("Recordings");
    let mut last_request=None;
    let (mut ready, mut close, mut shortcut) = (false, false, (0u32, 0u32));
    let (ui, events) = mpsc::channel();
    let (audio, join) = crate::audio::spawn(ui);
    let mut msg = MSG::default();
    let boot = Some(std::time::Instant::now());
    'outer: while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
        if !ready && boot.is_some_and(|t| t.elapsed().as_secs() > 25) {
            let _=MessageBoxW(h,w!("MicFX could not connect to the local interface. Check startup.log in the data folder. Click OK to close."),w!("MicFX"),MB_ICONWARNING|MB_OK);
            break;
        }
        match ACTION.replace(0) {
            1 => {
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
            }
            2 => send(json!({"event":"toggleMute"})),
            3 => send(json!({"event":"togglePower"})),
            4 => {
                if ready {
                    send(json!({"event":"exit"}))
                } else {
                    break;
                }
            }
            _ => {}
        }
        if HOT.replace(false) {
            send(json!({"event":"toggleMute"}))
        }
        if EXIT.replace(false) {
            if close && TRAY.get() {
                let _ = ShowWindow(h, SW_HIDE);
            } else if ready {
                send(json!({"event":"exit"}))
            } else {
                break;
            }
        }
        for m in rx.try_iter() {
            let cmd = m["cmd"].as_str().unwrap_or("");
            let data = &m["value"];
            match cmd {
                "uiError" => {
                    let _ = fs::write(
                        dir.join("startup.log"),
                        data.as_str().unwrap_or("Script failed"),
                    );
                }
                "ready" => {
                    let _ = fs::write(dir.join("startup.log"), "UI connected");
                    ready = true;
                    let state = fs::read(&cfg)
                        .ok()
                        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
                    send(json!({"event":"init","state":state,"dir":fallback}));
                }
                "sample" => {
                    let _ = audio.send(Command::Sample(data.clone()));
                }
                "config" => {
                    let _ = audio.send(Command::Config(m["value"].clone()));
                }
                "persist" => {
                    let tmp = cfg.with_extension("tmp");
                    if let Err(e) =
                        fs::write(&tmp, data.to_string()).and_then(|_| fs::rename(&tmp, &cfg))
                    {
                        err(format!("Cannot save settings: {e}"))
                    }
                }
                "window" => {
                    close = data["close"].as_bool().unwrap_or(false);
                    HIDE.set(data["tray"].as_bool().unwrap_or(false));
                    let top = data["top"] == true;
                    let _ = SetWindowPos(
                        h,
                        if top { HWND_TOPMOST } else { HWND_NOTOPMOST },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
                    );
                    let key = (
                        data["mods"].as_u64().unwrap_or(6) as u32,
                        data["key"].as_u64().unwrap_or(77) as u32,
                    );
                    if last_request!=Some(key) || data["retry"]==true {
                        last_request=Some(key);
                        if key==shortcut {send(json!({"event":"hotready"}));continue;}

                        let _ = UnregisterHotKey(h, 1);
                        if RegisterHotKey(h, 1, HOT_KEY_MODIFIERS(key.0) | MOD_NOREPEAT, key.1)
                            .is_err()
                        {
                            if shortcut.1 != 0
                                && RegisterHotKey(
                                    h,
                                    1,
                                    HOT_KEY_MODIFIERS(shortcut.0) | MOD_NOREPEAT,
                                    shortcut.1,
                                )
                                .is_err()
                            {
                                shortcut = (0, 0)
                            }
                            send(json!({"event":"hotfail","mods":shortcut.0,"key":shortcut.1}));
                        } else {
                            send(json!({"event":"hotready"}));shortcut = key
                        }
                    }
                }
                "startup" => {
                    if let Err(e) = startonlogin(data == true) {
                        err(e.to_string())
                    }
                }
                "drag" => {
                    let _ = ReleaseCapture();
                    let _ =
                        PostMessageW(h, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
                }
                "min" => {
                    let _ = ShowWindow(h, SW_MINIMIZE);
                }
                "close" => EXIT.set(true),
                "exit" => break 'outer,
                "notify" => {
                    let _ = notify(
                        h,
                        ic,
                        if data == true {
                            "Microphone muted"
                        } else {
                            "Microphone unmuted"
                        },
                        NIM_MODIFY,
                    );
                }
                "folder" | "import" | "export" => {
                    if let Ok(path) = pick(h, cmd) {
                        if cmd == "folder" {
                            send(json!({"event":"folder","path":path}))
                        } else if path
                            .extension()
                            .and_then(|s| s.to_str())
                            .is_some_and(|s| s.eq_ignore_ascii_case("micfx"))
                        {
                            if cmd == "export" {
                                match fs::write(path, data.to_string()) {
                                    Ok(()) => send(json!({"event":"saved"})),
                                    Err(e) => err(e.to_string()),
                                }
                            } else if fs::metadata(&path)
                                .map(|x| x.len() < 131072)
                                .unwrap_or(false)
                            {
                                match fs::read(path)
                                    .ok()
                                    .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
                                {
                                    Some(p) => send(json!({"event":"import","item":p})),
                                    None => err("Invalid preset".into()),
                                }
                            } else {
                                err("Cannot read preset".into())
                            }
                        } else {
                            err("Choose a .micfx file".into())
                        }
                    }
                }
                "record" => {
                    let path = PathBuf::from(data["dir"].as_str().unwrap_or(""));
                    let _ = audio.send(Command::Record(
                        if path.is_absolute() {
                            path
                        } else {
                            fallback.clone()
                        },
                        data["bits"].as_u64().unwrap_or(24) as u16,
                    ));
                }
                "stop" => {
                    let _ = audio.send(Command::Stop);
                }
                _ => {}
            }
        }
        if ready {
            for v in events.try_iter() {
                send(v)
            }
        }
    }
    let _ = audio.send(Command::Quit);
    let _ = join.join();
    notify(h, ic, "", NIM_DELETE);
    let _ = UnregisterHotKey(h, 1);
    VIEW.with(|v| v.borrow_mut().take());
    let _ = ctrl.Close();
    let _ = DestroyWindow(h);
    Ok(())
}
pub fn run() {
    let report = |s: &str| {
        let _ = fs::create_dir_all(base());
        let _ = fs::write(base().join("startup-error.txt"), s);
        unsafe {
            MessageBoxW(None, &HSTRING::from(s), w!("MicFX"), MB_OK | MB_ICONERROR);
        }
    };
    std::panic::set_hook(Box::new(move |p| report(&format!("MicFX error: {p}"))));
    if let Err(e) = unsafe { mainloop() } {
        report(&format!("MicFX could not start. Check the Microsoft Edge WebView2 Runtime and the data folder.\n\n{e}"))
    }
}
