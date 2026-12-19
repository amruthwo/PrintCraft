//! Light and dark looks, in the style of Gestalt 2.0: its warm neutrals
//! (off-white and grays) with one accent color, chosen in Settings > Look.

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

/// The accent color: buttons that matter, the open section, selection.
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
    pub fn colors(self) -> (Color32, Color32) {
        match self {
            Accent::Teal => (hex(0x0F6E6A), hex(0x5CC8BE)),
            Accent::Berry => (hex(0xC2255C), hex(0xF27BA3)),
            Accent::Blue => (hex(0x2E4FD8), hex(0x8EA4FF)),
            Accent::Plum => (hex(0x7A2E8C), hex(0xD08BE0)),
        }
    }
}

pub const fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

/// The sidebar sections' colors (badges, and the chip naming what is
/// selected).
pub const HUES: [Color32; 5] = [hex(0xEB6A5C), hex(0x3A9AD9), hex(0xF2B631), hex(0x4CB68C), hex(0x9670D2)];

/// The chip's fill and ink for a section color.
pub fn chip_colors(look: Look, hue: Color32) -> (Color32, Color32) {
    match look {
        Look::Light => (mix(Color32::WHITE, hue, 0.25), mix(hue, Color32::BLACK, 0.55)),
        Look::Dark => (mix(palette(look).panel, hue, 0.22), mix(hue, Color32::WHITE, 0.45)),
    }
}

/// Mixes `t` of `top` over `base` (for tints of the accent).
pub fn mix(base: Color32, top: Color32, t: f32) -> Color32 {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(m(base.r(), top.r()), m(base.g(), top.g()), m(base.b(), top.b()))
}

pub fn palette(look: Look) -> Palette {
    let (on_light, on_dark) = accent().colors();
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
            muted: hex(0x5D5D5B),
            ruler: hex(0xF5F4ED),
            ruler_text: hex(0x636361),
            page_shadow: Color32::from_black_alpha(40),
            selection: on_light,
        },
        Look::Dark => Palette {
            chrome: hex(0x1C1B1B),
            workspace: hex(0x000000),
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
            // the page is white in both looks, so the light shade shows on it
            selection: on_light,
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
    v.window_corner_radius = CornerRadius::same(RADIUS_CARD);
    v.window_stroke = Stroke::new(1.0, p.muted.gamma_multiply(0.3));
    v.window_shadow = eframe::egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if look == Look::Light { 40 } else { 120 }) };
    v.popup_shadow = eframe::egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if look == Look::Light { 35 } else { 110 }) };
    v.menu_corner_radius = CornerRadius::same(RADIUS_MENU);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = CornerRadius::same(RADIUS);
        w.expansion = 0.0;
    }
    let t = tones(look);
    // Buttons (weak_bg_fill): Gestalt's gray "secondary" button, a shade
    // darker on hover and press, no border (see ButtonTheme).
    v.widgets.inactive.weak_bg_fill = t.button;
    v.widgets.hovered.weak_bg_fill = t.button_hover;
    v.widgets.active.weak_bg_fill = t.button_press;
    // egui fills the front window's title bar with this: the window's own
    // color makes each window one clean card (an open list's button keeps
    // its look through ButtonTheme).
    v.widgets.open.weak_bg_fill = p.panel;
    // Boxes (bg_fill): check boxes, radio buttons, slider rails stay light
    // with a fine edge, like text fields.
    v.widgets.inactive.bg_fill = t.field;
    v.widgets.hovered.bg_fill = t.field;
    v.widgets.active.bg_fill = t.field;
    v.widgets.open.bg_fill = t.field;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.line);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, t.edge);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, t.edge_hover);
    v.widgets.active.bg_stroke = Stroke::new(2.0, p.accent);
    v.widgets.open.bg_stroke = Stroke::new(1.0, t.edge_hover);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.5, p.accent_text);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    ctx.set_visuals(v);
    ctx.add_widget_theme::<egui::widget_style::ButtonStyle>(ButtonTheme { text: p.text, panel: p.panel });
    ctx.add_widget_theme::<egui::widget_style::TextEditStyle>(FieldTheme { accent: p.accent });
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.window_margin = egui::Margin::same(18);
        s.spacing.interact_size.y = 28.0;
        s.spacing.slider_width = 180.0;
        s.spacing.combo_height = 320.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(20.0));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    });
}

/// Corner rounding (Gestalt's scale: 4, 8, 12, 16…): controls, menus, and
/// cards and windows.
pub const RADIUS: u8 = 10;
pub const RADIUS_MENU: u8 = 12;
pub const RADIUS_CARD: u8 = 16;

/// The grays controls are built from.
#[derive(Clone, Copy)]
pub struct Tones {
    pub button: Color32,
    pub button_hover: Color32,
    pub button_press: Color32,
    /// Text fields, check boxes and the like.
    pub field: Color32,
    /// Their edge, and on hover.
    pub edge: Color32,
    pub edge_hover: Color32,
    /// Separators and card outlines.
    pub line: Color32,
}

pub fn tones(look: Look) -> Tones {
    match look {
        Look::Light => Tones {
            button: hex(0xE8E7E1),
            button_hover: hex(0xDAD9D2),
            button_press: hex(0xC7C6C1),
            field: Color32::WHITE,
            edge: hex(0x8C8B86),
            edge_hover: hex(0x636361),
            line: hex(0xE8E7E1),
        },
        Look::Dark => Tones {
            button: hex(0x3A3A38),
            button_hover: hex(0x4C4C4A),
            button_press: hex(0x5E5E5B),
            field: hex(0x141413),
            edge: hex(0x757570),
            edge_hover: hex(0xC7C6C1),
            line: hex(0x3A3A38),
        },
    }
}

/// Buttons: egui's own, without the border (Gestalt buttons are filled).
/// Buttons: egui's own, with no outline, and a chosen (selected) button in
/// the inverse look, text color behind panel-colored words, as the
/// toggles are. The accent stays for the main button of each window.
struct ButtonTheme {
    text: Color32,
    panel: Color32,
}

impl egui::theme::StyleProvider<egui::widget_style::ButtonStyle> for ButtonTheme {
    fn style(&mut self, args: &egui::widget_style::StyleArgs<'_>) -> egui::widget_style::ButtonStyle {
        let mut st = egui::theme::StyleProvider::<egui::widget_style::ButtonStyle>::style(&mut egui::theme::DefaultStyle, args);
        // Keep the width, so nothing shifts, but don't draw it.
        st.atom_layout.frame.stroke.color = Color32::TRANSPARENT;
        use egui::class::HasClasses as _;
        if args.classes.has_class(egui::Button::CLASS_SELECTED.as_ref()) {
            use egui::widget_style::WidgetState as S;
            st.atom_layout.frame.fill = match args.state {
                S::Hovered | S::Active => mix(self.text, self.panel, 0.18),
                _ => self.text,
            };
            st.atom_layout.text_style.color = self.panel;
        }
        st
    }
}

/// Text fields: egui's own, outlined in the accent while typing.
struct FieldTheme {
    accent: Color32,
}

impl egui::theme::StyleProvider<egui::widget_style::TextEditStyle> for FieldTheme {
    fn style(&mut self, args: &egui::widget_style::StyleArgs<'_>) -> egui::widget_style::TextEditStyle {
        let mut st = egui::theme::StyleProvider::<egui::widget_style::TextEditStyle>::style(&mut egui::theme::DefaultStyle, args);
        if args.state == egui::widget_style::WidgetState::Active && st.atom_layout.frame.fill != Color32::TRANSPARENT {
            st.atom_layout.frame.stroke = Stroke::new(st.atom_layout.frame.stroke.width.max(1.0), self.accent);
        }
        st
    }
}

/// How far apart two colors are in brightness, as WCAG measures it
/// (1 = the same, 21 = black on white). Text wants 4.5, outlines 3.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    fn lum(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    let (x, y) = (lum(a) + 0.05, lum(b) + 0.05);
    if x > y { x / y } else { y / x }
}

#[cfg(test)]
mod contrast_tests {
    use super::*;

    /// Every pairing the app draws, in both looks with every accent.
    fn pairs(look: Look) -> Vec<(&'static str, Color32, Color32, f32)> {
        let p = palette(look);
        let t = tones(look);
        let ctx = egui::Context::default();
        apply(&ctx, look);
        let style = ctx.global_style();
        let weak = style.visuals.weak_text_color();
        let window = style.visuals.window_fill;
        // A highlight over the field, as egui draws it.
        let sel_bg = {
            let b = style.visuals.selection.bg_fill;
            let a = b.a() as f32 / 255.0;
            let over = |x: u8, y: u8| (x as f32 * a + y as f32 * (1.0 - a)).round() as u8;
            if a < 1.0 { Color32::from_rgb(over(b.r(), t.field.r()), over(b.g(), t.field.g()), over(b.b(), t.field.b())) } else { b }
        };
        // egui recolors highlighted words (text_selection/visuals.rs).
        let sel_ink = style.visuals.selection.stroke.color;
        let mut v = vec![
            ("text on panel", p.text, p.panel, 4.5),
            ("text on chrome", p.text, p.chrome, 4.5),
            ("text on workspace", p.text, p.workspace, 4.5),
            ("text on section", p.text, p.section, 4.5),
            ("text on open section", p.text, p.section_open, 4.5),
            ("text on button", p.text, t.button, 4.5),
            ("text on hovered button", p.text, t.button_hover, 4.5),
            ("text on pressed button", p.text, t.button_press, 4.5),
            ("text in a field", p.text, t.field, 4.5),
            ("muted on panel", p.muted, p.panel, 4.5),
            ("muted on chrome", p.muted, p.chrome, 4.5),
            ("muted on section", p.muted, p.section, 4.5),
            ("muted on button", p.muted, t.button, 4.5),
            ("ruler numbers", p.ruler_text, p.ruler, 4.5),
            ("words on the accent", p.accent_text, p.accent, 4.5),
            ("accent text on panel (links)", p.accent, p.panel, 4.5),
            ("unavailable text on panel", weak, p.panel, 3.0),
            ("field edge", t.edge, t.field, 3.0),
            ("field edge on panel", t.edge, p.panel, 3.0),
            ("switch/slider track (off)", t.edge, p.panel, 3.0),
            ("knob on an off switch", Color32::WHITE, t.edge, 1.0),
            ("open-section bar", p.accent, p.section_open, 3.0),
            ("selection on a white page", p.selection, Color32::WHITE, 3.0),
            ("a selected toggle", p.panel, p.text, 4.5),
            ("a hovered selected toggle", p.panel, mix(p.text, p.panel, 0.18), 4.5),
            ("an unavailable selected toggle", p.panel, p.muted, 3.0),
            ("chosen ring on a tile", p.text, t.button, 3.0),
            ("chosen ring on a hovered tile", p.text, t.button_hover, 3.0),
            ("muted on a hovered button", p.muted, t.button_hover, 4.5),
            ("words on Delete", Color32::WHITE, Color32::from_rgb(0xC4, 0x2B, 0x1C), 4.5),
            ("text in a window", p.text, window, 4.5),
            ("muted in a window", p.muted, window, 4.5),
            ("links in a window", p.accent, window, 4.5),
            ("unavailable text in a window", weak, window, 3.0),
            ("selected words in a field", sel_ink, sel_bg, 4.5),
            ("keyboard focus ring", p.text, window, 3.0),
            ("keyboard focus ring on chrome", p.text, p.chrome, 3.0),
        ];
        v
    }

    #[test]
    fn everything_is_readable() {
        let mut bad = Vec::new();
        for look in [Look::Light, Look::Dark] {
            for (i, h) in HUES.iter().enumerate() {
                let (fill, ink) = chip_colors(look, *h);
                let c = contrast(ink, fill);
                if c < 4.5 {
                    bad.push(format!("{look:?}: chip words on section color {i} are {c:.2}, need 4.5"));
                }
            }
        }
        for look in [Look::Light, Look::Dark] {
            for a in Accent::ALL {
                set_accent(a);
                for (what, fg, bg, need) in pairs(look) {
                    let c = contrast(fg, bg);
                    if c < need {
                        bad.push(format!("{look:?} {a:?}: {what} is {c:.2}, needs {need}"));
                    }
                }
            }
        }
        set_accent(Accent::Teal);
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
}
