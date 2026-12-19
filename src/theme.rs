//! Light and dark looks, in the style of Gestalt 2.0: its warm neutrals
//! (off-white and greys) with one accent colour, chosen in Settings > Look.

use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Look {
    Light,
    Dark,
}

pub struct Palette {
    /// Title bar and the Modern side rail.
    pub chrome: Color32,
    pub workspace: Color32,
    pub panel: Color32,
    pub section: Color32,
    pub section_open: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub ruler: Color32,
    pub ruler_text: Color32,
    pub page_shadow: Color32,
    pub selection: Color32,
}

/// The accent colour: buttons that matter, the open section, selection.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    #[default]
    Teal,
    Berry,
    Blue,
    Plum,
}

static ACCENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn set_accent(a: Accent) {
    ACCENT.store(a as u8, std::sync::atomic::Ordering::Relaxed);
}

pub fn accent() -> Accent {
    match ACCENT.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Accent::Berry,
        2 => Accent::Blue,
        3 => Accent::Plum,
        _ => Accent::Teal,
    }
}

impl Accent {
    pub const ALL: [Accent; 4] = [Accent::Teal, Accent::Berry, Accent::Blue, Accent::Plum];

    pub fn from_name(n: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name().eq_ignore_ascii_case(n))
    }

    pub fn name(self) -> &'static str {
        match self {
            Accent::Teal => "Teal",
            Accent::Berry => "Berry",
            Accent::Blue => "Blue",
            Accent::Plum => "Plum",
        }
    }

    /// (on light, on dark): deep on light, with white text; lighter on
    /// dark, with dark text.
    pub fn colours(self) -> (Color32, Color32) {
        match self {
            Accent::Teal => (hex(0x0F6E6A), hex(0x5CC8BE)),
            Accent::Berry => (hex(0xC2255C), hex(0xF27BA3)),
            Accent::Blue => (hex(0x2E4FD8), hex(0x8EA4FF)),
            Accent::Plum => (hex(0x7A2E8C), hex(0xD08BE0)),
        }
    }
}

const fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

/// Mixes `t` of `top` over `base` (for tints of the accent).
fn mix(base: Color32, top: Color32, t: f32) -> Color32 {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(m(base.r(), top.r()), m(base.g(), top.g()), m(base.b(), top.b()))
}

pub fn palette(look: Look) -> Palette {
    let (on_light, on_dark) = accent().colours();
    match look {
        Look::Light => Palette {
            chrome: hex(0xF5F4ED),
            workspace: hex(0xE8E7E1),
            panel: hex(0xFFFFFF),
            section: hex(0xF5F4ED),
            section_open: mix(hex(0xFFFFFF), on_light, 0.12),
            accent: on_light,
            accent_text: Color32::WHITE,
            text: hex(0x1C1B1B),
            muted: hex(0x636361),
            ruler: hex(0xF5F4ED),
            ruler_text: hex(0x636361),
            page_shadow: Color32::from_black_alpha(40),
            selection: hex(0x2F8FD8),
        },
        Look::Dark => Palette {
            chrome: hex(0x1C1B1B),
            workspace: hex(0x141413),
            panel: hex(0x1C1B1B),
            section: hex(0x2E2E2D),
            section_open: mix(hex(0x2E2E2D), on_dark, 0.22),
            accent: on_dark,
            accent_text: hex(0x1C1B1B),
            text: hex(0xF5F4ED),
            muted: hex(0xC7C6C1),
            ruler: hex(0x262625),
            ruler_text: hex(0xC7C6C1),
            page_shadow: Color32::from_black_alpha(120),
            selection: hex(0x6FB6FF),
        },
    }
}

pub fn apply(ctx: &egui::Context, look: Look) {
    let p = palette(look);
    let mut v = match look {
        Look::Light => Visuals::light(),
        Look::Dark => Visuals::dark(),
    };
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.extreme_bg_color = if look == Look::Light { Color32::WHITE } else { hex(0x141413) };
    v.selection.bg_fill = p.accent.gamma_multiply(0.85);
    v.selection.stroke = Stroke::new(1.0, p.accent_text);
    v.hyperlink_color = p.accent;
    v.window_corner_radius = CornerRadius::same(14);
    v.window_stroke = Stroke::new(1.0, p.muted.gamma_multiply(0.3));
    v.window_shadow = eframe::egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if look == Look::Light { 40 } else { 120 }) };
    v.popup_shadow = eframe::egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if look == Look::Light { 35 } else { 110 }) };
    v.menu_corner_radius = CornerRadius::same(8);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = CornerRadius::same(8);
    }
    v.widgets.inactive.weak_bg_fill = p.section;
    v.widgets.inactive.bg_fill = p.section;
    v.widgets.hovered.weak_bg_fill = p.section_open;
    v.widgets.hovered.bg_fill = p.section_open;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.muted.gamma_multiply(0.35));
    // Visible edges on every button and field, so white controls never
    // melt into the off-white panels; hover and press get the accent.
    let edge = if look == Look::Light { hex(0xC7C6C1) } else { hex(0x4C4C4A) };
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, edge);
    v.widgets.hovered.bg_stroke = Stroke::new(1.5, p.accent);
    v.widgets.active.bg_stroke = Stroke::new(1.5, p.accent);
    v.widgets.active.weak_bg_fill = p.accent.gamma_multiply(0.35);
    v.widgets.open.bg_stroke = Stroke::new(1.5, p.accent);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.5, p.accent_text);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.slider_width = 180.0;
        s.spacing.combo_height = 320.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(20.0));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    });
}
