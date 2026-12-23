//! One color chooser used everywhere: swatches, recent colors, an
//! eyedropper, simple Hue / Saturation / Lightness sliders, a color code
//! you can copy and paste, and color families (lighter, darker, matching
//! and complementary colors).

use crate::fonts::Bold as _;
use eframe::egui::{self, Color32, Rect, Sense, Stroke, pos2, vec2};

use crate::model::Rgba;
use crate::settings::Settings;

pub const BASIC: [&str; 24] = [
    "#000000", "#4a4e69", "#9a8c98", "#ffffff", "#d1495b", "#ef476f", "#f78c6b", "#f2b631", "#ffd166", "#06d6a0", "#2a9d8f", "#118ab2",
    "#2f8fd8", "#073b4c", "#7b2cbf", "#c77dff", "#8d5524", "#c68642", "#e0ac69", "#a7c957", "#386641", "#fde2e4", "#e2ece9", "#cddafd",
];

pub enum Picked {
    /// A color, and whether the person settled on it (a click on a swatch
    /// or OK) rather than passing through it while sliding.
    Color(Rgba, bool),
    Eyedropper,
}

pub fn c32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

pub fn to_hsl(c: Rgba) -> (f32, f32, f32) {
    let (r, g, b) = (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

pub fn from_hsl(h: f32, s: f32, l: f32) -> Rgba {
    let h = h.rem_euclid(360.0) / 360.0;
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    Rgba(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0), 255)
}

pub fn hex(c: Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

fn parse_hex(s: &str) -> Option<Rgba> {
    let t = s.trim().trim_start_matches('#');
    if let Some(rest) = s.trim().strip_prefix("rgb(") {
        let v: Vec<u8> = rest.trim_end_matches(')').split(',').filter_map(|p| p.trim().parse().ok()).collect();
        return (v.len() == 3).then(|| Rgba(v[0], v[1], v[2], 255));
    }
    let t = if t.len() == 3 { t.chars().flat_map(|c| [c, c]).collect::<String>() } else { t.to_string() };
    (t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit())).then(|| Rgba::hex(&t))
}

pub fn to_hsv(c: Rgba) -> (f32, f32, f32) {
    let (r, g, b) = (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d < 1e-6 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if max > 0.0 { d / max } else { 0.0 }, max)
}

pub fn from_hsv(h: f32, s: f32, v: f32) -> Rgba {
    let c = v * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let f = |t: f32| ((t + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    Rgba(f(r), f(g), f(b), 255)
}

/// A round swatch, ringed in the text color when it's the current color.
/// "No color" shows as white with a red slash.
fn dot(ui: &mut egui::Ui, c: Rgba, size: f32, on: bool, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let rad = size / 2.0 - if on { 4.0 } else { 1.0 };
    let pos = r.center();
    if c.is_clear() {
        ui.painter().circle_filled(pos, rad, Color32::WHITE);
        let d = rad * 0.7;
        ui.painter().line_segment([pos + vec2(-d, d), pos + vec2(d, -d)], Stroke::new(2.0, Color32::from_rgb(0xD1, 0x2B, 0x2B)));
    } else {
        ui.painter().circle_filled(pos, rad, c32(c));
    }
    ui.painter().circle_stroke(pos, rad, Stroke::new(1.0, edge_on(ui, if c.is_clear() { Color32::WHITE } else { c32(c) })));
    if on {
        ui.painter().circle_stroke(pos, size / 2.0 - 1.0, Stroke::new(2.0, ui.visuals().text_color()));
    } else if resp.hovered() {
        ui.painter().circle_stroke(pos, size / 2.0 - 0.5, Stroke::new(1.0, ui.visuals().weak_text_color()));
    }
    let name = if c.is_clear() { "No color".to_string() } else if tip.is_empty() { hex(c) } else { format!("{tip} ({})", hex(c)) };
    crate::widgets::named(&resp, egui::WidgetType::Button, Some(on), &name);
    let resp = resp.on_hover_text(name);
    resp.clicked()
}

/// The edge for a swatch of color `c`: faint when the swatch stands out
/// from the window anyway, a clear gray when it nearly matches it (black
/// in the dark look, white in the light one).
fn edge_on(ui: &egui::Ui, c: Color32) -> Color32 {
    let bg = ui.visuals().window_fill;
    if crate::theme::contrast(c, bg) < 1.6 { ui.visuals().weak_text_color() } else { Color32::from_rgba_unmultiplied(128, 128, 128, 90) }
}

fn same(a: Rgba, b: Rgba) -> bool {
    (a.is_clear() && b.is_clear()) || (a.0 == b.0 && a.1 == b.1 && a.2 == b.2 && !a.is_clear() && !b.is_clear())
}

/// A small gray heading inside the chooser.
fn label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(text).size(12.5).color(ui.visuals().weak_text_color()));
}

/// The shade square: across is strength (saturation), down is light to
/// dark (value), for the hue `h`.
fn shade_square(ui: &mut egui::Ui, h: f32, s: &mut f32, v: &mut f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::click_and_drag());
    let n = 16;
    let mut mesh = egui::Mesh::default();
    for j in 0..=n {
        for i in 0..=n {
            let (x, y) = (i as f32 / n as f32, j as f32 / n as f32);
            mesh.colored_vertex(pos2(r.left() + r.width() * x, r.top() + r.height() * y), c32(from_hsv(h, x, 1.0 - y)));
        }
    }
    for j in 0..n {
        for i in 0..n {
            let k = (j * (n + 1) + i) as u32;
            mesh.add_triangle(k, k + 1, k + n as u32 + 1);
            mesh.add_triangle(k + 1, k + n as u32 + 2, k + n as u32 + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(r, 6.0, Stroke::new(1.0, Color32::from_black_alpha(50)), egui::StrokeKind::Inside);
    let mut changed = false;
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked())
    {
        *s = ((p.x - r.left()) / r.width()).clamp(0.0, 1.0);
        *v = 1.0 - ((p.y - r.top()) / r.height()).clamp(0.0, 1.0);
        changed = true;
    }
    let at = pos2(r.left() + r.width() * *s, r.top() + r.height() * (1.0 - *v));
    ui.painter().circle(at, 8.0, c32(from_hsv(h, *s, *v)), Stroke::new(2.5, Color32::WHITE));
    ui.painter().circle_stroke(at, 9.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
    changed
}

/// The hue strip: a rainbow with a round handle.
fn hue_strip(ui: &mut egui::Ui, h: &mut f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::click_and_drag());
    let n = 36;
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let seg = Rect::from_min_max(pos2(r.left() + r.width() * t0, r.top()), pos2(r.left() + r.width() * (i + 1) as f32 / n as f32 + 0.5, r.bottom()));
        let round = if i == 0 { egui::CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 } } else if i == n - 1 { egui::CornerRadius { nw: 0, sw: 0, ne: 8, se: 8 } } else { egui::CornerRadius::ZERO };
        ui.painter().rect_filled(seg, round, c32(from_hsv((t0 + 0.5 / n as f32) * 360.0, 1.0, 1.0)));
    }
    let mut changed = false;
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked())
    {
        *h = ((p.x - r.left()) / r.width()).clamp(0.0, 0.9999) * 360.0;
        changed = true;
    }
    let at = pos2(r.left() + r.width() * (*h / 360.0), r.center().y);
    ui.painter().circle(at, 9.0, c32(from_hsv(*h, 1.0, 1.0)), Stroke::new(2.5, Color32::WHITE));
    ui.painter().circle_stroke(at, 10.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
    changed
}

/// The whole chooser. `title` names what's being colored ("Fill color");
/// `allow_none` adds "No color".
pub fn chooser(ui: &mut egui::Ui, id: &str, title: &str, current: Rgba, settings: &mut Settings, allow_none: bool) -> Option<Picked> {
    choose(ui, id, title, current, settings, allow_none, false)
}

/// `chooser` for fingers: as wide as there's room for, with bigger colors
/// and tabs, and no heading (the phone's Color button shows the color).
pub fn chooser_wide(ui: &mut egui::Ui, id: &str, current: Rgba, settings: &mut Settings) -> Option<Picked> {
    choose(ui, id, "", current, settings, true, true)
}

fn choose(ui: &mut egui::Ui, id: &str, title: &str, current: Rgba, settings: &mut Settings, allow_none: bool, wide: bool) -> Option<Picked> {
    let mut out = None;
    let width = if wide { ui.available_width() } else { 288.0 };
    ui.set_width(width);
    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
    // What's chosen now, and the eyedropper.
    if !wide {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        if current.is_clear() {
            ui.painter().circle_filled(r.center(), 18.0, Color32::WHITE);
            ui.painter().line_segment([r.center() + vec2(-12.0, 12.0), r.center() + vec2(12.0, -12.0)], Stroke::new(2.0, Color32::from_rgb(0xD1, 0x2B, 0x2B)));
        } else {
            ui.painter().circle_filled(r.center(), 18.0, c32(current));
        }
        ui.painter().circle_stroke(r.center(), 18.0, Stroke::new(1.0, Color32::from_black_alpha(50)));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(egui::RichText::new(if title.is_empty() { "Color" } else { title }).bold());
            ui.label(egui::RichText::new(if current.is_clear() { "No color".to_string() } else { hex(current) }).color(ui.visuals().weak_text_color()));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::widgets::icon_button(ui, crate::icons::Icon::Eyedropper, false, "Eyedropper: pick a color from anything on the page").clicked() {
                out = Some(Picked::Eyedropper);
            }
        });
    });
    ui.add_space(4.0);
    }
    // Swatches, Custom or Goes with; the last one used is remembered.
    let tab_key = egui::Id::new("color-chooser-tab");
    let mut tab: usize = ui.ctx().data(|d| d.get_temp(tab_key)).unwrap_or(0);
    let tabs = ["Swatches", "Custom", "Goes with"];
    if if wide { crate::widgets::segmented_wide(ui, &mut tab, &tabs) } else { crate::widgets::segmented(ui, &mut tab, &tabs) } {
        ui.ctx().data_mut(|d| d.insert_temp(tab_key, tab));
    }
    ui.add_space(4.0);
    let per_row = 8;
    let size = ((width - (per_row - 1) as f32 * 6.0) / per_row as f32).floor();
    let row_of = |ui: &mut egui::Ui, list: &[Rgba], tip: &str, out: &mut Option<Picked>| {
        for chunk in list.chunks(per_row) {
            ui.horizontal(|ui| {
                for c in chunk {
                    if dot(ui, *c, size, same(*c, current), tip) {
                        *out = Some(Picked::Color(*c, true));
                    }
                }
            });
        }
    };
    match tab {
        0 => {
            let mut list: Vec<Rgba> = Vec::new();
            if allow_none {
                list.push(Rgba::NONE);
            }
            // With "No color" first, the last pale blue makes way so the rows stay even.
            list.extend(BASIC.iter().take(if allow_none { BASIC.len() - 1 } else { BASIC.len() }).map(|h| Rgba::hex(h)));
            row_of(ui, &list, "", &mut out);
            if !settings.recent_colors.is_empty() {
                label(ui, "Recently used");
                let recent: Vec<Rgba> = settings.recent_colors.iter().copied().take(per_row).collect();
                row_of(ui, &recent, "Recent", &mut out);
            }
        }
        1 => {
            // Kept between frames so gray doesn't lose its hue.
            let key = egui::Id::new(("hsv", id));
            let (mut h, mut s, mut v) = ui.ctx().data(|d| d.get_temp::<(f32, f32, f32, Rgba)>(key)).filter(|x| x.3 == current).map(|x| (x.0, x.1, x.2)).unwrap_or_else(|| to_hsv(if current.is_clear() { Rgba::hex("#2f8fd8") } else { current }));
            let mut changed = shade_square(ui, h, &mut s, &mut v);
            ui.add_space(4.0);
            changed |= hue_strip(ui, &mut h);
            if changed {
                let c = from_hsv(h, s, v);
                ui.ctx().data_mut(|d| d.insert_temp(key, (h, s, v, c)));
                out = Some(Picked::Color(c, false));
            }
            ui.add_space(6.0);
            // The color code, with copy and paste.
            let code_key = egui::Id::new(("code", id));
            let mut code = ui.ctx().data(|d| d.get_temp::<(String, Rgba)>(code_key)).filter(|v| v.1 == current).map(|v| v.0).unwrap_or_else(|| hex(current));
            ui.horizontal(|ui| {
                ui.label("Code");
                let r = ui.add(egui::TextEdit::singleline(&mut code).desired_width(110.0)).on_hover_text("Like #FF8800 or rgb(255, 136, 0)");
                if r.changed()
                    && let Some(c) = parse_hex(&code)
                {
                    out = Some(Picked::Color(c, false));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::icon_button(ui, crate::icons::Icon::Paste, false, "Paste a color code").clicked()
                        && let Some(t) = crate::platform::clipboard_text()
                        && let Some(c) = parse_hex(&t)
                    {
                        code = hex(c);
                        out = Some(Picked::Color(c, true));
                    }
                    if crate::widgets::icon_button(ui, crate::icons::Icon::Copy, false, "Copy the color code").clicked() {
                        ui.ctx().copy_text(hex(current));
                    }
                });
            });
            ui.ctx().data_mut(|d| d.insert_temp(code_key, (code, current)));
        }
        _ => {
            let (h, s, l) = to_hsl(if current.is_clear() { Rgba::hex("#2f8fd8") } else { current });
            let base_s = s.max(0.35);
            label(ui, "Lighter and darker");
            row_of(ui, &[0.92, 0.82, 0.7, 0.58, 0.46, 0.34, 0.22, 0.12].iter().map(|v| from_hsl(h, s, *v)).collect::<Vec<_>>(), "Lighter or darker", &mut out);
            label(ui, "Similar");
            row_of(ui, &[-45.0, -30.0, -15.0, 15.0, 30.0, 45.0].iter().map(|d| from_hsl(h + d, base_s, l.clamp(0.3, 0.7))).collect::<Vec<_>>(), "Similar", &mut out);
            label(ui, "Opposite");
            row_of(ui, &[0.8, 0.65, 0.5, 0.35, 0.2].iter().map(|v| from_hsl(h + 180.0, base_s, *v)).collect::<Vec<_>>(), "Opposite", &mut out);
            label(ui, "Three-way");
            row_of(ui, &[0.0, 120.0, 240.0].iter().map(|d| from_hsl(h + d, base_s, l.clamp(0.35, 0.65))).collect::<Vec<_>>(), "Three-way", &mut out);
        }
    }
    if wide {
        // No Done here: lifting the finger settles a mixed color.
        if tab == 1 && !current.is_clear() && ui.input(|i| i.pointer.primary_released()) {
            settings.remember_color(current);
        }
        return out.inspect(|p| {
            if let Picked::Color(c, true) = p {
                settings.remember_color(*c);
            }
        });
    }
    ui.add_space(8.0);
    ui.separator();
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let pending = match &out {
            Some(Picked::Color(c, _)) => *c,
            _ => current,
        };
        if crate::widgets::primary(ui, "Done").on_hover_text("Use this color (Enter)").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            out = Some(Picked::Color(pending, true));
        }
    });
    // Only colors the person settles on go into Recently Used.
    if let Some(Picked::Color(c, true)) = &out {
        settings.remember_color(*c);
    }
    out
}

/// A labeled swatch button that opens the chooser.
pub fn button(ui: &mut egui::Ui, id: &str, label: &str, c: &mut Rgba, settings: &mut Settings, eyedrop: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        if !label.is_empty() {
            ui.label(label);
        }
        let (r, resp) = ui.allocate_exact_size(vec2(48.0, 28.0), Sense::click());
        ui.painter().rect_filled(r, 14.0, if c.is_clear() { Color32::WHITE } else { c32(*c) });
        if c.is_clear() {
            ui.painter().line_segment([r.left_bottom() + vec2(10.0, -6.0), r.right_top() + vec2(-10.0, 6.0)], Stroke::new(2.0, Color32::from_rgb(0xD1, 0x2B, 0x2B)));
        }
        let edge = if resp.hovered() { ui.visuals().text_color() } else { edge_on(ui, if c.is_clear() { Color32::WHITE } else { c32(*c) }) };
        ui.painter().rect_stroke(r, 14.0, Stroke::new(if resp.hovered() { 1.5 } else { 1.0 }, edge), egui::StrokeKind::Inside);
        egui::Popup::from_toggle_button_response(&resp.on_hover_text("Choose a color")).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            match chooser(ui, id, label, *c, settings, true) {
                Some(Picked::Color(n, done)) => {
                    *c = n;
                    changed = true;
                    if done {
                        ui.close();
                    }
                }
                Some(Picked::Eyedropper) => *eyedrop = true,
                None => {}
            }
        });
    });
    changed
}
