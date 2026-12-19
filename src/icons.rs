//! Toolbar and panel icons: one outline set, drawn on a 24×24 grid with
//! rounded ends, in the colour of the text (or the accent when a tool is
//! on). Original drawings that echo the familiar meaning (page, folder,
//! disk, printer...), not copies of any product's artwork.
//!
//! Each icon is rendered at the screen's real pixel size with tiny-skia and
//! kept as a white texture, then tinted when painted, so it stays crisp at
//! any zoom and follows light, dark and the accent.

use std::collections::HashMap;
use std::sync::Mutex;

use eframe::egui::{self, Color32, Painter, Rect, pos2};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    New,
    Open,
    Save,
    Print,
    Preview,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
    FillColor,
    LineColor,
    Help,
    Sun,
    Moon,
    // panel sections
    Sparkle,
    Picture,
    Letter,
    Wand,
    Seal,
    Camera,
    Pencil,
    Contacts,
    Flag,
    Cloud,
    ZoomIn,
    ZoomOut,
    // the formatting bar
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    AlignTop,
    AlignMiddle,
    AlignBottom,
    Fit,
    Settings,
    // window buttons and small marks
    Minimize,
    Maximize,
    Close,
    ChevronDown,
    ChevronUp,
    Plus,
    Minus,
    Search,
}

/// One piece of a drawing, in grid units (0–24).
enum Part {
    /// An outline in a small path language: M L H V Q C Z, absolute only.
    Line(&'static str),
    /// A circle outline: centre and radius.
    Ring(f32, f32, f32),
    /// A filled dot: centre and radius.
    Dot(f32, f32, f32),
    /// A rounded rectangle outline: left, top, width, height, corner.
    Box(f32, f32, f32, f32, f32),
}

use Part::*;

/// The line width, in grid units.
const WEIGHT: f32 = 1.8;

/// What to draw, and whether to mirror it left to right.
fn drawing(icon: Icon) -> (Vec<Part>, bool) {
    let page = "M7 3 H14 L19 8 V19 Q19 21 17 21 H7 Q5 21 5 19 V5 Q5 3 7 3 Z";
    let fold = "M14 3 V7 Q14 8 15 8 H19";
    let parts = match icon {
        Icon::New => vec![Line(page), Line(fold), Line("M12 11.5 V17.5 M9 14.5 H15")],
        Icon::Open => vec![Line("M3 7 Q3 5 5 5 H9 L11 7 H19 Q21 7 21 9 V17 Q21 19 19 19 H5 Q3 19 3 17 Z"), Line("M3 10 H21")],
        Icon::Save => vec![Line("M5 3 H16 L21 8 V19 Q21 21 19 21 H5 Q3 21 3 19 V5 Q3 3 5 3 Z"), Line("M7.5 3 V7.5 H14.5 V3"), Line("M7 21 V14.5 Q7 13.5 8 13.5 H16 Q17 13.5 17 14.5 V21")],
        Icon::Print => vec![
            Line("M7 9 V4 Q7 3 8 3 H16 Q17 3 17 4 V9"),
            Line("M7 17.5 H5 Q3 17.5 3 15.5 V11 Q3 9 5 9 H19 Q21 9 21 11 V15.5 Q21 17.5 19 17.5 H17"),
            Box(7.0, 14.0, 10.0, 7.0, 1.0),
            Dot(17.5, 12.0, 0.9),
        ],
        Icon::Preview => vec![Line("M12 21 H7 Q5 21 5 19 V5 Q5 3 7 3 H14 L19 8 V10"), Line(fold), Ring(15.5, 15.5, 3.5), Line("M18 18 L21 21")],
        Icon::Cut => vec![Ring(6.5, 17.5, 3.0), Ring(17.5, 17.5, 3.0), Line("M8.6 15.4 L18 3.5"), Line("M15.4 15.4 L6 3.5")],
        Icon::Copy => vec![Box(9.0, 9.0, 12.0, 12.0, 2.0), Line("M5 15 Q3 15 3 13 V5 Q3 3 5 3 H13 Q15 3 15 5")],
        Icon::Paste => vec![Line("M9 4.5 H7 Q5 4.5 5 6.5 V19 Q5 21 7 21 H17 Q19 21 19 19 V6.5 Q19 4.5 17 4.5 H15"), Box(9.0, 2.5, 6.0, 4.0, 1.0), Line("M9 12 H15 M9 16 H13")],
        Icon::Undo | Icon::Redo => vec![Line("M9 14 L4 9 L9 4"), Line("M4 9 H14.5 Q20 9 20 14.5 Q20 20 14.5 20 H11")],
        Icon::FillColor => vec![Line("M11 3.5 L19 11.5 L12 18.5 Q11 19.5 10 18.5 L4 12.5 Q3 11.5 4 10.5 Z"), Line("M3.6 11.5 H18.5"), Line("M20.5 15 Q22.5 18 20.5 19.5 Q18.5 18 20.5 15 Z")],
        Icon::LineColor => vec![Line("M4 20 L20 4"), Dot(4.0, 20.0, 2.0), Dot(20.0, 4.0, 2.0)],
        Icon::Help => vec![Ring(12.0, 12.0, 9.0), Line("M9.5 9.5 Q9.5 7 12 7 Q14.5 7 14.5 9.5 Q14.5 11.2 12 12.2 V13.5"), Dot(12.0, 16.8, 1.1)],
        Icon::Sun => vec![
            Ring(12.0, 12.0, 4.0),
            Line("M12 2.5 V4.5 M12 19.5 V21.5 M2.5 12 H4.5 M19.5 12 H21.5 M5.3 5.3 L6.7 6.7 M17.3 17.3 L18.7 18.7 M5.3 18.7 L6.7 17.3 M17.3 6.7 L18.7 5.3"),
        ],
        Icon::Moon => vec![Line("M20 14.5 Q18.5 15.3 16.5 15.3 Q8.7 15.3 8.7 7.5 Q8.7 5.5 9.5 4 Q4 5.8 4 12 Q4 20 12 20 Q17.8 20 20 14.5 Z")],
        Icon::Sparkle => vec![Line("M11 4 Q12 10.5 18 12 Q12 13.5 11 20 Q10 13.5 4 12 Q10 10.5 11 4 Z"), Line("M19 2.5 V6.5 M17 4.5 H21")],
        Icon::Picture => vec![Box(3.0, 4.0, 18.0, 16.0, 2.0), Ring(8.5, 9.5, 1.8), Line("M3 17 L8.5 12 L13 16 L16 13.5 L21 18")],
        Icon::Letter => vec![Line("M5 7 V4.5 H19 V7"), Line("M12 4.5 V19.5"), Line("M9 19.5 H15")],
        Icon::Wand => vec![Line("M3.5 20.5 L14 10"), Line("M12.5 8.5 L15.5 11.5"), Line("M17 3 V6 M15.5 4.5 H18.5"), Line("M20 9.5 V11.5 M19 10.5 H21"), Line("M10 3 V5 M9 4 H11")],
        Icon::Seal => vec![Ring(12.0, 9.0, 6.0), Ring(12.0, 9.0, 2.5), Line("M8.5 13.8 L7 21 L12 18.5 L17 21 L15.5 13.8")],
        Icon::Camera => vec![Line("M5 8 Q3 8 3 10 V18 Q3 20 5 20 H19 Q21 20 21 18 V10 Q21 8 19 8 H16.5 L15 5 H9 L7.5 8 Z"), Ring(12.0, 13.5, 3.5)],
        Icon::Pencil => vec![Line("M15 4 L20 9 L9 20 H4 V15 Z"), Line("M12.5 6.5 L17.5 11.5")],
        Icon::Contacts => vec![Ring(12.0, 8.0, 4.0), Line("M4.5 20.5 Q4.5 14 12 14 Q19.5 14 19.5 20.5")],
        Icon::Flag => vec![Line("M5 21.5 V4"), Line("M5 4.5 Q8 2.8 11.5 4.5 Q15 6.2 19 4.5 V13.5 Q15 15.2 11.5 13.5 Q8 11.8 5 13.5")],
        Icon::Cloud => vec![Line("M7 19 Q2.5 19 2.5 14.8 Q2.5 10.8 6.6 10.4 Q7.6 5 12.5 5 Q17.4 5 18.1 10.4 Q21.5 11 21.5 14.8 Q21.5 19 17 19 Z")],
        Icon::ZoomIn => vec![Ring(10.5, 10.5, 6.5), Line("M15.3 15.3 L21 21"), Line("M7.5 10.5 H13.5 M10.5 7.5 V13.5")],
        Icon::ZoomOut => vec![Ring(10.5, 10.5, 6.5), Line("M15.3 15.3 L21 21"), Line("M7.5 10.5 H13.5")],
        Icon::AlignLeft => vec![Line("M4 6 H20 M4 10 H14 M4 14 H20 M4 18 H14")],
        Icon::AlignCenter => vec![Line("M4 6 H20 M7 10 H17 M4 14 H20 M7 18 H17")],
        Icon::AlignRight => vec![Line("M4 6 H20 M10 10 H20 M4 14 H20 M10 18 H20")],
        Icon::AlignJustify => vec![Line("M4 6 H20 M4 10 H20 M4 14 H20 M4 18 H20")],
        Icon::AlignTop => vec![Line("M4 4 H20"), Box(9.0, 7.5, 6.0, 12.5, 1.5)],
        Icon::AlignMiddle => vec![Line("M4 12 H8 M16 12 H20"), Box(9.0, 5.0, 6.0, 14.0, 1.5)],
        Icon::AlignBottom => vec![Line("M4 20 H20"), Box(9.0, 4.0, 6.0, 12.5, 1.5)],
        Icon::Fit => vec![Line("M14 4 H20 V10 M20 4 L13.5 10.5"), Line("M10 20 H4 V14 M4 20 L10.5 13.5")],
        Icon::Minimize => vec![Line("M6 12 H18")],
        Icon::Maximize => vec![Box(6.0, 6.0, 12.0, 12.0, 1.5)],
        Icon::Close => vec![Line("M6.5 6.5 L17.5 17.5 M17.5 6.5 L6.5 17.5")],
        Icon::ChevronDown => vec![Line("M6.5 9.5 L12 15 L17.5 9.5")],
        Icon::ChevronUp => vec![Line("M6.5 14.5 L12 9 L17.5 14.5")],
        Icon::Plus => vec![Line("M12 5.5 V18.5 M5.5 12 H18.5")],
        Icon::Minus => vec![Line("M5.5 12 H18.5")],
        Icon::Search => vec![Ring(10.5, 10.5, 6.5), Line("M15.3 15.3 L20 20")],
        Icon::Settings => vec![Line("M4 7 H6.6 M11.4 7 H20"), Ring(9.0, 7.0, 2.4), Line("M4 17 H12.6 M17.4 17 H20"), Ring(15.0, 17.0, 2.4)],
    };
    (parts, icon == Icon::Redo)
}

/// Adds a path written in the small path language to `pb`.
fn trace(pb: &mut tiny_skia::PathBuilder, d: &str) {
    // split "M7 3 H14" into commands and numbers
    let mut tokens: Vec<String> = Vec::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            tokens.push(ch.to_string());
            tokens.push(String::new());
        } else if ch == ' ' || ch == ',' {
            tokens.push(String::new());
        } else if let Some(last) = tokens.last_mut() {
            last.push(ch);
        }
    }
    let mut cmd = 'M';
    let mut nums: Vec<f32> = Vec::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let flush = |cmd: char, nums: &mut Vec<f32>, pb: &mut tiny_skia::PathBuilder, x: &mut f32, y: &mut f32| {
        let need = match cmd {
            'M' | 'L' => 2,
            'H' | 'V' => 1,
            'Q' => 4,
            'C' => 6,
            _ => 0,
        };
        while need > 0 && nums.len() >= need {
            let n: Vec<f32> = nums.drain(..need).collect();
            match cmd {
                'M' => pb.move_to(n[0], n[1]),
                'L' => pb.line_to(n[0], n[1]),
                'H' => pb.line_to(n[0], *y),
                'V' => pb.line_to(*x, n[0]),
                'Q' => pb.quad_to(n[0], n[1], n[2], n[3]),
                _ => pb.cubic_to(n[0], n[1], n[2], n[3], n[4], n[5]),
            }
            match cmd {
                'H' => *x = n[0],
                'V' => *y = n[0],
                _ => (*x, *y) = (n[need - 2], n[need - 1]),
            }
        }
    };
    for t in tokens.into_iter().filter(|t| !t.is_empty()) {
        if let Some(c) = t.chars().next().filter(|c| c.is_ascii_alphabetic()) {
            flush(cmd, &mut nums, pb, &mut x, &mut y);
            cmd = c;
            if c == 'Z' {
                pb.close();
            }
        } else if let Ok(v) = t.parse() {
            nums.push(v);
        }
    }
    flush(cmd, &mut nums, pb, &mut x, &mut y);
}

/// The icon as white on clear, `px` pixels square.
fn render(icon: Icon, px: u32) -> egui::ColorImage {
    let px = px.max(8);
    let mut pixmap = tiny_skia::Pixmap::new(px, px).expect("icon size");
    let k = px as f32 / 24.0;
    let (parts, mirror) = drawing(icon);
    let at = if mirror { tiny_skia::Transform::from_row(-k, 0.0, 0.0, k, px as f32, 0.0) } else { tiny_skia::Transform::from_scale(k, k) };
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    let stroke = tiny_skia::Stroke { width: WEIGHT, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
    for part in parts {
        let mut pb = tiny_skia::PathBuilder::new();
        let filled = match part {
            Line(d) => {
                trace(&mut pb, d);
                false
            }
            Ring(cx, cy, r) => {
                pb.push_circle(cx, cy, r);
                false
            }
            Dot(cx, cy, r) => {
                pb.push_circle(cx, cy, r);
                true
            }
            Box(l, t, w, h, c) => {
                let (r, b) = (l + w, t + h);
                pb.move_to(l + c, t);
                pb.line_to(r - c, t);
                pb.quad_to(r, t, r, t + c);
                pb.line_to(r, b - c);
                pb.quad_to(r, b, r - c, b);
                pb.line_to(l + c, b);
                pb.quad_to(l, b, l, b - c);
                pb.line_to(l, t + c);
                pb.quad_to(l, t, l + c, t);
                pb.close();
                false
            }
        };
        let Some(path) = pb.finish() else { continue };
        if filled {
            pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, at, None);
        } else {
            pixmap.stroke_path(&path, &paint, &stroke, at, None);
        }
    }
    egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data())
}

static MADE: Mutex<Option<HashMap<(Icon, u32), egui::TextureHandle>>> = Mutex::new(None);

/// Paints `icon` filling `rect`, in `ink`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, ink: Color32) {
    let ctx = painter.ctx();
    let px = (rect.width().max(rect.height()) * ctx.pixels_per_point()).round() as u32;
    let mut made = MADE.lock().unwrap();
    let tex = made.get_or_insert_with(HashMap::new).entry((icon, px)).or_insert_with(|| ctx.load_texture(format!("icon-{icon:?}-{px}"), render(icon, px), egui::TextureOptions::LINEAR)).id();
    let side = rect.width().min(rect.height());
    let square = Rect::from_center_size(rect.center(), egui::vec2(side, side));
    painter.image(tex, square, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ink);
}

/// A toolbar icon button: a grey wash on hover, faded when unavailable.
pub fn button(ui: &mut egui::Ui, icon: Icon, tip: &str, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let v = ui.visuals();
    if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, 10.0, v.widgets.active.weak_bg_fill);
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, 10.0, v.widgets.hovered.weak_bg_fill);
    }
    let ink = if enabled { v.text_color() } else { v.weak_text_color().gamma_multiply(0.6) };
    paint(ui.painter(), rect.shrink(8.0), icon, ink);
    resp.on_hover_text(tip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_something() {
        let all = [
            Icon::New, Icon::Open, Icon::Save, Icon::Print, Icon::Preview, Icon::Cut, Icon::Copy, Icon::Paste, Icon::Undo, Icon::Redo, Icon::FillColor, Icon::LineColor, Icon::Help, Icon::Sun, Icon::Moon, Icon::Sparkle,
            Icon::Picture, Icon::Letter, Icon::Wand, Icon::Seal, Icon::Camera, Icon::Pencil, Icon::Contacts, Icon::Flag, Icon::Cloud, Icon::ZoomIn, Icon::ZoomOut,
            Icon::AlignLeft, Icon::AlignCenter, Icon::AlignRight, Icon::AlignJustify, Icon::AlignTop, Icon::AlignMiddle, Icon::AlignBottom, Icon::Fit, Icon::Settings,
            Icon::Minimize, Icon::Maximize, Icon::Close, Icon::ChevronDown, Icon::ChevronUp, Icon::Plus, Icon::Minus, Icon::Search,
        ];
        for icon in all {
            let img = render(icon, 48);
            let inked = img.pixels.iter().filter(|p| p.a() > 128).count();
            assert!(inked > 20 && inked < 48 * 48 / 2, "{icon:?}: {inked} pixels");
        }
    }
}
