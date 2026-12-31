use super::*;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Status {
    pub fx: bool,
    pub muted: bool,
    pub monitor: bool,
    pub missing: bool,
    pub recording: bool,
}
impl Status {
    fn mic_on(self) -> bool {
        !self.muted && !self.missing
    }
    fn index(self) -> usize {
        let color = if self.muted {
            2
        } else if self.missing {
            3
        } else if self.fx {
            0
        } else {
            1
        };
        color + if self.recording { 4 } else { 0 }
    }
    fn labels(self) -> [&'static str; 3] {
        [
            if self.muted {
                "Microphone Off"
            } else if self.missing {
                "Microphone disconnected"
            } else {
                "Microphone On"
            },
            if self.fx { "Effects On" } else { "Effects Off" },
            if self.monitor {
                "Monitor On"
            } else {
                "Monitor Off"
            },
        ]
    }
    fn tooltip(self, name: &str) -> String {
        let [mic, fx, mon] = self.labels();
        format!(
            "MicFX{}\nPreset: {}\n{fx}\n{mic}{}\n{mon}",
            if self.recording { " · REC" } else { "" },
            clip(name, 26),
            if self.missing && self.muted {
                " · offline"
            } else {
                ""
            }
        )
    }
}
pub(super) fn select(app: &mut App, id: usize) {
    if app.cal.open {
        return;
    }
    if id == 6 {
        app.close();
        app.setting = Some(0);
        return;
    }
    let Some(i) = id.checked_sub(100) else { return };
    let next = if i < app.custom.len() {
        app.custom[i].clone()
    } else {
        let i = i - app.custom.len();
        let name = if i == 0 {
            "Neutral"
        } else if let Some(v) = list(&app.d["names"]).get(i - 1) {
            st(v)
        } else {
            return;
        };
        json!({"name":name,"state":app.d["presets"][i.saturating_sub(1)]})
    };
    if next["name"] != app.name {
        app.select_preset(next);
    }
}
#[cfg(windows)]
pub(super) use native::*;
#[cfg(windows)]
mod native {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Tray {
        state: Status,
        name: String,
        presets: Vec<String>,
        shortcuts: [String; 3],
        icons: [Option<HICON>; 8],
        tip: String,
    }
    thread_local! {
        static DATA:RefCell<Tray>=RefCell::new(Tray::default());
        pub(in crate::shell) static CHOICE:Cell<usize>=const{Cell::new(0)};
    }
    unsafe fn make_icon(index: usize) -> Option<HICON> {
        let rgb = [
            [255u8, 138, 0],
            [162, 155, 147],
            [78, 70, 251],
            [29, 149, 255],
        ][index % 4];
        let mut xor = [0u8; 32 * 32 * 4];
        let mut mask = [0xffu8; 128];
        for y in 0..32usize {
            for x in 0..32usize {
                let k = (31 - y) * 32 + x;
                let mut alpha = 0u32;
                for dy in 0..4 {
                    for dx in 0..4 {
                        alpha += LOGO_RGBA[((4 * y + dy) * 128 + 4 * x + dx) * 4 + 3] as u32;
                    }
                }
                let distance = (x as i32 - 25).pow(2) + (y as i32 - 25).pow(2);
                let (a, c) = if index >= 4 && distance <= 36 {
                    (
                        255,
                        if distance <= 20 {
                            [70, 65, 255]
                        } else {
                            [30, 23, 19]
                        },
                    )
                } else {
                    (alpha / 16, rgb)
                };
                if a != 0 {
                    mask[k / 8] &= !(128 >> (k % 8));
                }
                for j in 0..3 {
                    xor[4 * k + j] = (c[j] as u32 * a / 255) as u8;
                }
                xor[4 * k + 3] = a as u8;
            }
        }
        CreateIcon(
            HINSTANCE::default(),
            32,
            32,
            1,
            32,
            mask.as_ptr(),
            xor.as_ptr(),
        )
        .ok()
    }
    pub(in crate::shell) fn refresh(app: &App) {
        let status = Status {
            fx: app.fx,
            muted: app.mute,
            monitor: app.listen,
            missing: app.meter["capturing"] == false || app.last["input"] == "",
            recording: app.rec.is_some(),
        };
        let change = DATA.with(|data| {
            let mut d = data.borrow_mut();
            let factory = list(&app.d["names"]);
            if d.presets.len() != app.custom.len() + factory.len() + 1
                || app
                    .custom
                    .iter()
                    .zip(&d.presets)
                    .any(|(a, b)| st(&a["name"]) != b)
            {
                d.presets = app
                    .custom
                    .iter()
                    .map(|p| st(&p["name"]).to_owned())
                    .chain(std::iter::once("Neutral".into()))
                    .chain(factory.iter().map(|n| st(n).to_owned()))
                    .collect();
            }
            for (i, (key, _, _)) in SHORTCUTS.iter().enumerate() {
                let v = if app.hot[i].1 == 0 {
                    ""
                } else {
                    st(&app.o[*key])
                };
                if d.shortcuts[i] != v {
                    d.shortcuts[i] = v.into();
                }
            }
            if d.state == status && d.name == app.name && !d.tip.is_empty() {
                return None;
            }
            d.name.clone_from(&app.name);
            d.state = status;
            d.tip = status.tooltip(&app.name);
            let i = status.index();
            if d.icons[i].is_none() {
                d.icons[i] = unsafe { make_icon(i) };
            }
            Some(d.icons[i].unwrap_or(app.ic))
        });
        if let Some(icon) = change {
            unsafe {
                notify(app.h, icon, "", NIM_MODIFY);
            }
        }
    }
    pub(in crate::shell) fn toggle(h: HWND, fallback: HICON, slot: usize, on: bool) {
        let icon = DATA.with(|data| {
            let mut d = data.borrow_mut();
            match slot {
                0 => d.state.muted = on,
                1 => d.state.fx = on,
                _ => d.state.monitor = on,
            }
            d.tip = d.state.tooltip(&d.name);
            let i = d.state.index();
            if d.icons[i].is_none() {
                d.icons[i] = unsafe { make_icon(i) };
            }
            d.icons[i].unwrap_or(fallback)
        });
        unsafe {
            notify(h, icon, "", NIM_MODIFY);
        }
    }
    pub(in crate::shell) fn fill(d: &mut NOTIFYICONDATAW) {
        DATA.with(|data| {
            let t = data.borrow();
            if let Some(icon) = t.icons[t.state.index()] {
                d.hIcon = icon
            }
            u16copy(
                &mut d.szTip,
                if t.tip.is_empty() { "MicFX" } else { &t.tip },
            );
        })
    }
    pub(in crate::shell) unsafe fn release() {
        let t = DATA.with(|d| d.take());
        for icon in t.icons.into_iter().flatten() {
            let _ = DestroyIcon(icon);
        }
    }
    pub(in crate::shell) unsafe fn populate(menu: HMENU) {
        DATA.with(|data| {
            let d = data.borrow();
            let add = |id: usize, label: &str, checked: bool| {
                let _ = AppendMenuW(
                    menu,
                    if checked {
                        MF_STRING | MF_CHECKED
                    } else {
                        MF_STRING
                    },
                    id,
                    &HSTRING::from(label),
                );
            };
            let sep = || {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            };
            add(1, "Open MicFX", false);
            sep();
            let s = d.state;
            for (slot, id, on) in [(1, 3, s.fx), (0, 2, s.mic_on()), (2, 5, s.monitor)] {
                add(
                    id,
                    &format!("{}\t{}", s.labels()[slot], d.shortcuts[slot]),
                    on,
                )
            }
            sep();
            if let Ok(sub) = CreatePopupMenu() {
                for (i, n) in d.presets.iter().enumerate() {
                    if i > 0 && n == "Neutral" {
                        let _ = AppendMenuW(sub, MF_SEPARATOR, 0, PCWSTR::null());
                    }
                    let flags = if *n == d.name {
                        MF_STRING | MF_CHECKED
                    } else {
                        MF_STRING
                    };
                    let _ = AppendMenuW(sub, flags, 100 + i, &HSTRING::from(n.replace('&', "&&")));
                }
                if AppendMenuW(menu, MF_POPUP, sub.0 as usize, w!("Presets")).is_err() {
                    let _ = DestroyMenu(sub);
                }
            }
            add(6, "Settings", false);
            sep();
            add(4, "Exit MicFX", false);
        })
    }
}
#[test]
fn status_priority() {
    let mut s = Status::default();
    assert_eq!(s.index(), 1);
    s.fx = true;
    assert_eq!(s.index(), 0);
    s.missing = true;
    assert_eq!(s.index(), 3);
    s.muted = true;
    assert_eq!(s.index(), 2);
    s.recording = true;
    assert_eq!(s.index(), 6);
    let tip = s.tooltip("Gaming Clear");
    for text in [
        "Gaming Clear",
        "REC",
        "Effects On",
        "Microphone Off",
        "Monitor Off",
    ] {
        assert!(tip.contains(text));
    }
}

#[test]
fn microphone_check_matches_label() {
    let mut s = Status::default();
    assert!(s.mic_on());
    assert_eq!(s.labels()[0], "Microphone On");
    s.muted = true;
    assert!(!s.mic_on());
    assert_eq!(s.labels()[0], "Microphone Off");
    s.muted = false;
    s.missing = true;
    assert!(!s.mic_on());
    assert_eq!(s.labels()[0], "Microphone disconnected");
}
