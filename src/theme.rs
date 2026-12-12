//! Temas de color.

use eframe::egui::{self, Color32, Vec2};
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub panel: Color32,
    pub window: Color32,
    pub faint: Color32,
    pub extreme: Color32,
    pub nav: Color32,
    pub accent: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const THEMES: [Theme; 7] = [
    Theme { id: "oscuro", name: "Oscuro", dark: true, panel: c(24, 27, 33), window: c(30, 34, 41), faint: c(34, 38, 46), extreme: c(18, 20, 25), nav: c(19, 21, 26), accent: c(59, 130, 246) },
    Theme { id: "claro", name: "Claro", dark: false, panel: c(244, 246, 250), window: c(252, 252, 254), faint: c(234, 237, 243), extreme: c(255, 255, 255), nav: c(228, 232, 240), accent: c(37, 99, 235) },
    Theme { id: "noche", name: "Noche azul", dark: true, panel: c(16, 24, 40), window: c(22, 32, 52), faint: c(26, 38, 62), extreme: c(10, 16, 28), nav: c(11, 18, 32), accent: c(56, 189, 248) },
    Theme { id: "bosque", name: "Bosque", dark: true, panel: c(22, 30, 26), window: c(28, 38, 33), faint: c(32, 44, 38), extreme: c(15, 21, 18), nav: c(16, 23, 19), accent: c(52, 190, 120) },
    Theme { id: "grafito", name: "Grafito violeta", dark: true, panel: c(30, 28, 36), window: c(38, 35, 45), faint: c(42, 39, 50), extreme: c(20, 19, 25), nav: c(23, 21, 28), accent: c(167, 112, 245) },
    Theme { id: "sepia", name: "Sepia", dark: false, panel: c(246, 240, 228), window: c(251, 247, 238), faint: c(236, 227, 210), extreme: c(255, 252, 245), nav: c(232, 222, 202), accent: c(184, 98, 40) },
    Theme { id: "contraste", name: "Alto contraste", dark: true, panel: c(0, 0, 0), window: c(10, 10, 10), faint: c(20, 20, 20), extreme: c(0, 0, 0), nav: c(0, 0, 0), accent: c(255, 210, 0) },
];

static ACCENT: AtomicU32 = AtomicU32::new(0x3B82F6);
static NAV: AtomicU32 = AtomicU32::new(0x13151A);

fn pack(c: Color32) -> u32 {
    (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32
}
fn unpack(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Color de acento del tema actual.
pub fn accent() -> Color32 {
    unpack(ACCENT.load(Ordering::Relaxed))
}

/// Color de la barra lateral del tema actual.
pub fn nav() -> Color32 {
    unpack(NAV.load(Ordering::Relaxed))
}

pub fn find(id: &str) -> &'static Theme {
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}

pub fn apply(ctx: &egui::Context, id: &str, scale: f32) {
    let t = find(id);
    ACCENT.store(pack(t.accent), Ordering::Relaxed);
    NAV.store(pack(t.nav), Ordering::Relaxed);
    let mut v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = t.panel;
    v.window_fill = t.window;
    v.faint_bg_color = t.faint;
    v.extreme_bg_color = t.extreme;
    v.selection.bg_fill = t.accent;
    v.selection.stroke.color = if t.id == "contraste" { Color32::BLACK } else { Color32::WHITE };
    v.hyperlink_color = t.accent;
    if t.id == "contraste" {
        v.override_text_color = Some(Color32::WHITE);
        v.widgets.noninteractive.bg_stroke.color = Color32::from_gray(140);
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_gray(200));
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 7.0);
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.scroll = egui::style::ScrollStyle::solid();
    });
    ctx.set_zoom_factor(scale.clamp(0.7, 2.0));
}

/// Color del texto sobre un botón relleno con el color de acento.
pub fn on_accent() -> Color32 {
    let a = accent();
    if (a.r() as u32 * 299 + a.g() as u32 * 587 + a.b() as u32 * 114) / 1000 > 170 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}
