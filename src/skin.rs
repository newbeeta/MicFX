use eframe::egui::*;
use std::collections::HashMap;
pub type C = Color32;
pub const LOGO_RGBA: &[u8; 128 * 128 * 4] = include_bytes!("../assets/taskbar.rgba");
pub const W: C = C::from_rgb(245, 246, 250);
pub const M: C = C::from_rgb(168, 175, 186);
pub const B: C = C::from_rgb(0, 138, 255);
pub const SKY: C = C::from_rgb(77, 170, 255);
pub const K: C = C::from_rgb(10, 10, 11);
pub const L: C = C::from_rgb(56, 60, 68);
pub const RED: C = C::from_rgb(255, 81, 75);
// Match CSS alpha compositing in egui's gamma-space renderer.
pub fn overlay(a: u8) -> C {
    C::from_rgba_premultiplied(a, a, a, a)
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
#[derive(Clone)]
pub struct Skin {
    icons: HashMap<String, TextureHandle>,
    bg: TextureHandle,
}
impl Skin {
    pub fn new(ctx: &Context) -> Self {
        let mut f = FontDefinitions::default();
        for (name, bytes) in [
            ("regular", include_bytes!("../assets/400.ttf").as_slice()),
            ("bold", include_bytes!("../assets/600.ttf").as_slice()),
        ] {
            f.font_data
                .insert(name.into(), FontData::from_static(bytes).into());
            let mut fam = f.families[&FontFamily::Proportional].clone();
            fam.insert(0, name.into());
            f.families.insert(FontFamily::Name(name.into()), fam);
        }
        ctx.set_fonts(f);
        let names: Vec<String> =
            serde_json::from_str(include_str!("../assets/icon-names.json")).unwrap();
        let mut icons: HashMap<String, TextureHandle> = names
            .into_iter()
            .zip(include_bytes!("../assets/icons.alpha").chunks_exact(4096))
            .map(|(n, a)| {
                let img = ColorImage {
                    size: [64, 64],
                    pixels: a.iter().map(|v| overlay(*v)).collect(),
                };
                (n.clone(), ctx.load_texture(n, img, TextureOptions::LINEAR))
            })
            .collect();
        icons.insert(
            "MicFX".into(),
            ctx.load_texture(
                "MicFX",
                ColorImage::from_rgba_unmultiplied([128, 128], LOGO_RGBA),
                TextureOptions::LINEAR,
            ),
        );
        let mut img = ColorImage::new([625, 395], K);
        for (i, p) in img.pixels.iter_mut().enumerate() {
            let t = (((i % 625) as f32 / 625. - 0.2).powi(2) / 1.28
                + ((i / 625) as f32 / 395. - 0.04).powi(2) / 1.8432)
                .sqrt();
            let (a, b, v) = if t < 0.47 {
                ([41., 47., 72.], [25., 28., 39.], t / 0.47)
            } else {
                ([25., 28., 39.], [9., 10., 13.], ((t - 0.47) / 0.43).min(1.))
            };
            let c = |i: usize| (a[i] + (b[i] - a[i]) * v) as u8;
            *p = C::from_rgb(c(0), c(1), c(2));
        }
        Self {
            icons,
            bg: ctx.load_texture("background", img, TextureOptions::LINEAR),
        }
    }
}
#[derive(Clone)]
struct HoverTip {
    control: Id,
    rect: Rect,
    start: f64,
    key: String,
    seen: bool,
}
impl HoverTip {
    fn ready(&self, now: f64) -> bool {
        self.seen && now - self.start >= 0.5
    }
    fn bounds(&self, text: Vec2) -> Rect {
        let size = text + vec2(22., 12.);
        let x = if self.rect.top() >= 724. { self.rect.center().x } else { 625. };
        let x = (x - size.x / 2.).clamp(8., 1242. - size.x);
        Rect::from_min_size(pos2(x, 724. - 8. - size.y), size)
    }
}

pub struct Canvas<'a> {
    pub ui: &'a mut Ui,
    pub skin: &'a Skin,
    pub disabled: bool,
}
impl Canvas<'_> {
    pub fn p(&self) -> &Painter {
        self.ui.painter()
    }
    pub fn bg(&self) {
        self.p().image(
            self.skin.bg.id(),
            r(0., 0., 1250., 790.),
            r(0., 0., 1., 1.),
            WHT,
        );
    }
    pub fn rect(&self, a: Rect, radius: u8, c: C) {
        self.p().rect_filled(a, radius, c);
    }
    pub fn line(&self, x: f32, y: f32, u: f32, v: f32, w: f32, c: C) {
        self.p().line_segment([pos2(x, y), pos2(u, v)], (w, c));
    }
    pub fn dot(&self, x: f32, y: f32, r: f32, c: C) {
        self.p().circle_filled(pos2(x, y), r, c);
    }
    pub fn icon(&self, n: &str, x: f32, y: f32, size: f32, c: C) {
        if let Some(t) = self.skin.icons.get(n) {
            self.p().image(
                t.id(),
                r(x - size / 2., y - size / 2., size, size),
                r(0., 0., 1., 1.),
                c,
            );
        }
    }
    pub fn label(
        &self,
        x: f32,
        y: f32,
        t: impl ToString,
        z: f32,
        c: C,
        bold: bool,
        align: Align2,
    ) -> Rect {
        let t = t.to_string();
        if t.is_empty() {
            return Rect::from_min_size(pos2(x, y), Vec2::ZERO);
        }
        let id = FontId::new(
            z,
            FontFamily::Name(if bold { "bold" } else { "regular" }.into()),
        );
        self.p().text(pos2(x, y - z * 0.37), align, t, id, c)
    }
    pub fn text(&self, x: f32, y: f32, t: impl ToString, z: f32, c: C) {
        self.label(x, y, t, z, c, false, Align2::LEFT_CENTER);
    }
    pub fn button_text(&self, rect: Rect, text: &str) {
        // Button centers are geometric positions, not the baselines used by label().
        self.p().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(15., FontFamily::Name("regular".into())),
            K,
        );
    }
    pub fn navigation_tab(
        &self,
        area: Rect,
        name: &str,
        selected: bool,
        powered: bool,
        centered: bool,
    ) {
        let hover = !self.disabled && self.ui.rect_contains_pointer(area);
        let f = self.ui.ctx().animate_bool_with_time(
            Id::new((
                "tab_hover",
                area.left().round() as i32,
                area.top().round() as i32,
            )),
            hover,
            0.1,
        );
        if selected || f > 0. {
            self.rect(
                area,
                9,
                overlay(if selected { 22 } else { (13. * f) as u8 }),
            );
        }
        let (x, align) = if centered {
            (area.center().x, Align2::CENTER_CENTER)
        } else {
            (area.left() + 52., Align2::LEFT_CENTER)
        };
        self.label(
            x,
            area.center().y + 5.,
            name,
            15.,
            if selected && powered { W } else { M },
            selected,
            align,
        );
    }
    pub fn mid(&self, x: f32, y: f32, t: impl ToString, z: f32, c: C) {
        self.label(x, y, t, z, c, false, Align2::CENTER_CENTER);
    }
    pub fn hit(&mut self, a: Rect, tip: &str) -> Response {
        let id = self.ui.auto_id_with("control");
        self.ui.skip_ahead_auto_ids(1);
        let res = self.ui.interact(
            a,
            id,
            if self.disabled {
                Sense::hover()
            } else {
                Sense::click_and_drag()
            },
        );
        if self.disabled {
            return res;
        }
        if res.hovered() && !tip.is_empty() && !self.ui.input(|i| i.pointer.any_down()) {
            self.track_tip(res.id, a, tip);
        }
        res.on_hover_cursor(CursorIcon::PointingHand)
    }
    pub fn track_tip(&self, control: Id, rect: Rect, key: &str) {
        let now = self.ui.input(|i| i.time);
        self.ui.data_mut(|d| {
            let hint = d.get_temp_mut_or_insert_with(Id::new("footer_hint"), || HoverTip {
                control, rect, start: now, key: key.into(), seen: true,
            });
            if hint.control != control || hint.key != key || hint.rect != rect {
                hint.control = control;
                hint.rect = rect;
                hint.start = now;
                hint.key.clear();
                hint.key.push_str(key);
            }
            hint.seen = true;
        });
    }
    pub fn footer_hint(&self, voice: bool, indonesian: bool, enabled: bool) {
        let id = Id::new("footer_hint");
        let Some(mut hint) = self.ui.data_mut(|d| {let value = d.get_temp::<HoverTip>(id); d.remove::<HoverTip>(id); value}) else { return };
        if !enabled || !hint.seen || self.ui.input(|i| i.pointer.any_down()) { return; }
        if hint.ready(self.ui.input(|i| i.time)) {
            let text = crate::tips::control(&hint.key, indonesian);
            let font = FontId::new(12., FontFamily::Name("regular".into()));
            let floating = voice || hint.rect.top() >= 724.;
            let mut job = epaint::text::LayoutJob::simple(
                text.to_owned(), font, C::from_rgb(211, 218, 232),
                if floating { 350. } else { 288. },
            );
            job.wrap.max_rows = 2;
            job.halign = Align::Center;
            let g = self.p().layout_job(job);
            let at = if floating {
                let a = hint.bounds(g.size());
                self.rect(a, 8, C::from_rgb(24, 27, 36));
                self.p().rect_stroke(a, 8, (1., C::from_gray(65)), StrokeKind::Inside);
                a.center()
            } else {
                pos2(942., 757.)
            };
            self.p().galley(at - vec2(0., g.size().y / 2.), g, W);
        }
        hint.seen = false;
        self.ui.data_mut(|d| d.insert_temp(id, hint));
    }
    pub fn click(&mut self, a: Rect, t: &str) -> bool {
        !self.disabled && self.hit(a, t).clicked()
    }
    pub fn fit(&self, x: f32, y: f32, width: f32, t: &str, z: f32, c: C) -> Rect {
        if t.is_empty() {
            return Rect::from_min_size(pos2(x, y), Vec2::ZERO);
        }
        let font = FontId::new(z, FontFamily::Name("regular".into()));
        let mut job = epaint::text::LayoutJob::simple_singleline(t.to_owned(), font, c);
        job.wrap = epaint::text::TextWrapping::truncate_at_width(width);
        let g = self.p().layout_job(job);
        let pos = pos2(x, y - z * 0.37 - g.size().y / 2.);
        let rect = Rect::from_min_size(pos, g.size());
        self.p()
            .with_clip_rect(r(x, y - z * 1.6, width, z * 2.4))
            .galley(pos, g, c);
        rect
    }
    pub fn field(&mut self, a: Rect, t: &str, tip: &str) -> bool {
        let hover = !self.disabled && self.ui.rect_contains_pointer(a);
        let fade = self.ui.ctx().animate_bool_with_time(
            self.ui.next_auto_id().with("field_hover"),
            hover,
            0.10,
        );
        self.rect(a, 8, K);
        self.p().rect_stroke(
            a,
            8,
            (
                1.,
                C::from_rgb(
                    62 + (26. * fade) as u8,
                    65 + (76. * fade) as u8,
                    78 + (144. * fade) as u8,
                ),
            ),
            StrokeKind::Inside,
        );
        self.fit(
            a.left() + 10.,
            a.center().y + 5.,
            a.width() - 42.,
            t,
            14.,
            W,
        );
        self.icon("ChevronDown", a.right() - 16., a.center().y, 17., W);
        self.click(a, tip)
    }
    pub fn toggle(&mut self, x: f32, y: f32, t: &str, v: bool) -> bool {
        self.text(x, y + 5., t, 15., W);
        self.rect(r(x + 345., y - 10., 37., 20.), 10, if v { B } else { L });
        self.dot(
            x + 355.
                + 17.
                    * self
                        .ui
                        .ctx()
                        .animate_bool_with_time(Id::new(("switch", t)), v, 0.12),
            y,
            7.,
            W,
        );
        self.click(r(x, y - 16., 385., 32.), t)
    }
}
const WHT: C = C::WHITE;

#[test]
fn voice_hints_clear_the_footer() {
    for x in [16., 421., 475., 670., 745., 835., 1214.] {
        let hint = HoverTip {control: Id::new("test"), rect:r(x-20.,737.,40.,40.),
            start: 1., key: "hearDry".into(), seen:true};
        assert!(!hint.ready(1.499));
        assert!(hint.ready(1.5));
        let bounds = hint.bounds(vec2(350.,36.));
        assert!(bounds.left()>=8. && bounds.right()<=1242.);
        assert!(bounds.bottom()<=716.);
        assert!(!bounds.intersects(r(814.,736.,42.,42.)));
    }
}
