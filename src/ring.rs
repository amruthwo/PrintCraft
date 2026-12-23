//! The phone layout's ring: hold a finger on something and its tools appear
//! in a circle. Slide to one and let go. Some open a second ring farther
//! out. Letting go in the middle leaves the ring up, to tap instead.
//! Everything here is also in the buttons along the bottom.

use eframe::egui::{self, Color32, Pos2, Stroke, Vec2, vec2};

use crate::app::{Act, App};
use crate::icons::{self, Icon};
use crate::chrome::Ink;
use crate::model::{Align, Content, Rgba};
use crate::phone_tools::Tool;
use crate::theme;

const HOLE: f32 = 40.0;
const INNER: f32 = 112.0;
const OUTER: f32 = 174.0;
/// How far a finger must slide before letting go chooses something.
const SLIDE: f32 = 16.0;

/// The open ring.
#[derive(Clone, Debug)]
pub struct Ring {
    pub center: Pos2,
    /// Smaller than usual, on a phone held sideways.
    pub scale: f32,
    press: Pos2,
    /// Where the finger is, while it's down.
    finger: Option<Pos2>,
    slid: bool,
    /// The inner choice whose second ring is showing.
    open: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Act(Act),
    Edit,
    Paint(Ink, Rgba),
    /// Open a panel at the bottom.
    Tool(Tool),
    Ring(Vec<Choice>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    icon: Icon,
    pub word: &'static str,
    pub does: Does,
}

fn act(icon: Icon, word: &'static str, a: Act) -> Choice {
    Choice { icon, word, does: Does::Act(a) }
}

/// What the ring offers for what's selected (or for an empty spot).
pub fn choices(app: &App) -> Vec<Choice> {
    let ring = |icon, word, list: Vec<Choice>| Choice { icon, word, does: Does::Ring(list) };
    let Some(first) = app.first_selected() else {
        return vec![
            act(Icon::Paste, "Paste", Act::Paste),
            act(Icon::TextBox, "Text", Act::TextBox),
            act(Icon::Letter, "Headline", Act::Headline),
            act(Icon::Picture, "Picture", Act::PictureFromFile),
            act(Icon::Shapes, "Shape", Act::MoreShapes),
            act(Icon::Table, "Table", Act::InsertTable),
            act(Icon::Palette, "Page color", Act::BackgroundColor),
            act(Icon::SelectAll, "Select all", Act::SelectAll),
        ];
    };
    let layers = ring(Icon::Elements, "Layer", vec![act(Icon::ChevronUp, "Front", Act::ToFront), act(Icon::Plus, "Forward", Act::Forward), act(Icon::Minus, "Backward", Act::Backward), act(Icon::ChevronDown, "Back", Act::ToBack)]);
    let effects = ring(Icon::Wand, "Effects", vec![act(Icon::Shadow, "Shadow", Act::Shadow), act(Icon::Glow, "Glow", Act::Glow), act(Icon::Frame, "Frame", Act::Frame), act(Icon::Gradient, "Gradient", Act::Gradient)].into_iter().filter(|c| matches!(&c.does, Does::Act(a) if app.enabled(a))).collect());
    let line_up = if app.selected.len() > 1 {
        ring(Icon::AlignLeft, "Line up", vec![act(Icon::AlignLeft, "Left", Act::AlignItems(0)), act(Icon::AlignCenter, "Center", Act::AlignItems(1)), act(Icon::AlignRight, "Right", Act::AlignItems(2)), act(Icon::AlignTop, "Top", Act::AlignItems(3)), act(Icon::AlignBottom, "Bottom", Act::AlignItems(5))])
    } else if app.enabled(&Act::Align(Align::Left)) {
        ring(Icon::AlignCenter, "Align", vec![act(Icon::AlignLeft, "Left", Act::Align(Align::Left)), act(Icon::AlignCenter, "Center", Act::Align(Align::Center)), act(Icon::AlignRight, "Right", Act::Align(Align::Right)), act(Icon::AlignJustify, "Full", Act::Align(Align::Justify))])
    } else {
        ring(Icon::AlignMiddle, "Center", vec![act(Icon::AlignCenter, "Across", Act::CenterH), act(Icon::Fit, "Middle", Act::CenterPage), act(Icon::AlignMiddle, "Up, down", Act::CenterV)])
    };
    let last = if app.selected.len() > 1 {
        act(Icon::Group, "Group", Act::Group)
    } else {
        match first.content {
            Content::Text { .. } | Content::Headline { .. } | Content::Picture { .. } | Content::Table(_) => Choice { icon: Icon::Pencil, word: "Edit", does: Does::Edit },
            Content::Group { .. } => act(Icon::Ungroup, "Ungroup", Act::Ungroup),
            _ => act(Icon::Lock, if first.locked { "Unlock" } else { "Lock" }, Act::Lock),
        }
    };
    let paint = if matches!(first.content, Content::Picture { .. }) && app.selected.len() == 1 {
        act(Icon::Replace, "Replace", Act::ReplacePicture)
    } else {
        // the colors used lately, then some to start with
        let ink = crate::phone_tools::inks(app)[0];
        let mut colors: Vec<Rgba> = Vec::new();
        for c in app.settings.recent_colors.iter().copied().chain(["#000000", "#d1495b", "#f2b631", "#2a9d8f", "#2f8fd8"].map(Rgba::hex)) {
            if colors.len() < 5 && !c.is_clear() && !colors.contains(&c) {
                colors.push(c);
            }
        }
        let mut list: Vec<Choice> = colors.into_iter().map(|c| Choice { icon: Icon::Drop, word: "", does: Does::Paint(ink, c) }).collect();
        list.push(Choice { icon: Icon::More, word: "More", does: Does::Tool(Tool::Color) });
        ring(Icon::Palette, "Color", list)
    };
    let turn = if app.selected.len() > 1 {
        ring(Icon::Grid, "Space", vec![act(Icon::AlignMiddle, "Down", Act::Distribute(false)), act(Icon::AlignCenter, "Across", Act::Distribute(true))])
    } else {
        ring(Icon::TurnRight, "Turn", vec![act(Icon::TurnRight, "Right", Act::Rotate(90.0)), act(Icon::TurnLeft, "Left", Act::Rotate(-90.0)), act(Icon::FlipV, "Flip over", Act::FlipV), act(Icon::FlipH, "Mirror", Act::FlipH)])
    };
    vec![act(Icon::Duplicate, "Duplicate", Act::Duplicate), layers, line_up, paint, effects, turn, act(Icon::Trash, "Delete", Act::Delete), last]
}

/// Directions run clockwise from straight up, in turns (0 to 1).
fn turn(v: Vec2) -> f32 {
    (v.x.atan2(-v.y) / std::f32::consts::TAU).rem_euclid(1.0)
}
fn toward(t: f32) -> Vec2 {
    let a = t * std::f32::consts::TAU;
    vec2(a.sin(), -a.cos())
}

/// The outer wedges for inner wedge `k` of `n`: where the first starts and
/// how wide each is, in turns.
fn fan(k: usize, n: usize, count: usize) -> (f32, f32) {
    let each = 0.1;
    (k as f32 / n as f32 - each * count as f32 / 2.0, each)
}

/// What's at `v` from the middle: the inner wedge, and the outer one if it's
/// out there. `open` is the inner one whose second ring shows.
fn at(v: Vec2, list: &[Choice], open: Option<usize>) -> Option<(usize, Option<usize>)> {
    let n = list.len();
    let r = v.length();
    if r < HOLE {
        return None;
    }
    let inner = ((turn(v) * n as f32).round() as usize) % n;
    if r > INNER
        && let Some(k) = open
        && let Does::Ring(more) = &list[k].does
    {
        let (from, each) = fan(k, n, more.len());
        let j = ((turn(v) - from).rem_euclid(1.0) / each) as usize;
        // off to the side of the second ring: nothing
        return (j < more.len()).then_some((k, Some(j)));
    }
    Some((inner, None))
}

/// Open it at `p`, kept far enough from the edges of `area` to fit, and
/// a little smaller where it otherwise wouldn't.
pub fn open(app: &mut App, p: Pos2, area: egui::Rect) {
    let scale = ((area.size().min_elem() / 2.0 - 4.0) / OUTER).clamp(0.75, 1.0);
    let room = area.shrink2(vec2((OUTER * scale + 4.0).min(area.width() / 2.0), (OUTER * scale + 4.0).min(area.height() / 2.0)));
    app.ring = Some(Ring { center: p.clamp(room.min, room.max), scale, press: p, finger: Some(p), slid: false, open: None });
}

/// For check pictures (PRINTCRAFT_OPEN=ring): held, and slid to `word`.
pub fn pose(app: &mut App, p: Pos2, area: egui::Rect, word: &str) {
    open(app, p, area);
    let k = choices(app).iter().position(|c| c.word == word);
    let n = choices(app).len() as f32;
    if let (Some(r), Some(k)) = (app.ring.as_mut(), k) {
        (r.open, r.slid) = (Some(k), true);
        r.finger = Some(r.center + toward(k as f32 / n + 0.05) * 140.0 * r.scale);
    }
}

/// Follow the finger, draw the ring and do what's chosen.
pub fn show(ctx: &egui::Context, app: &mut App) -> Option<Act> {
    let mut ring = app.ring.clone()?;
    if app.pinching || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.ring = None;
        return None;
    }
    let list = choices(app);
    let (down, pressed, released, now) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.interact_pos()));
    if pressed && let Some(p) = now {
        // tapping, after the finger that opened it lifted
        (ring.press, ring.finger, ring.slid) = (p, Some(p), true);
    } else if down && let Some(p) = now {
        ring.finger = Some(p);
        ring.slid |= p.distance(ring.press) > SLIDE;
    }
    let under = ring.finger.filter(|_| ring.slid).and_then(|p| at((p - ring.center) / ring.scale, &list, ring.open));
    if let Some((k, None)) = under {
        ring.open = matches!(list[k].does, Does::Ring(_)).then_some(k);
    }
    let mut chosen = None;
    let mut close = false;
    if released && ring.finger.is_some() {
        match under {
            Some((k, j)) => {
                let c = match (&list[k].does, j) {
                    (Does::Ring(more), Some(j)) => Some(&more[j]),
                    // its second ring stays up, to tap
                    (Does::Ring(_), None) => None,
                    _ => Some(&list[k]),
                };
                chosen = c.map(|c| c.does.clone());
            }
            // Let go in the middle without sliding: stay, to tap. Otherwise
            // it was a change of mind.
            None => close = ring.slid,
        }
        ring.finger = None;
    }
    paint(ctx, app, &ring, &list, under);
    app.ring = Some(ring);
    if chosen.is_some() || close {
        app.ring = None;
        ctx.request_repaint();
    }
    match chosen? {
        Does::Act(a) => Some(a),
        Does::Edit => crate::phone_tools::edit(app),
        Does::Paint(ink, c) => {
            crate::chrome::apply_color(app, ink, c);
            app.settings.remember_color(c);
            None
        }
        Does::Tool(t) => {
            app.tool = Some(t);
            None
        }
        Does::Ring(_) => None,
    }
}

fn paint(ctx: &egui::Context, app: &App, ring: &Ring, list: &[Choice], under: Option<(usize, Option<usize>)>) {
    let pal = theme::palette(app.settings.look);
    let t = theme::tones(app.settings.look);
    // Over everything, and taking every tap while it's up.
    egui::Area::new(egui::Id::new("ring")).order(egui::Order::Foreground).fixed_pos(Pos2::ZERO).constrain(false).show(ctx, |ui| {
        let screen = ctx.content_rect();
        let (r, _) = ui.allocate_exact_size(screen.max.to_vec2(), egui::Sense::click_and_drag());
        let p = ui.painter();
        let z = ring.scale;
        p.rect_filled(r, 0.0, Color32::from_black_alpha(60));
        p.circle_filled(ring.center + vec2(0.0, 4.0), INNER * z + 3.0, Color32::from_black_alpha(40));
        let n = list.len();
        let draw = |c: &Choice, mid: f32, wide: f32, r0: f32, r1: f32, on: bool, strong: bool| {
            let can = match &c.does {
                Does::Act(a) => app.enabled(a),
                _ => true,
            };
            let fill = if on && strong { pal.accent } else if on { pal.text } else { pal.panel };
            let ink = if on && strong { pal.accent_text } else if on { pal.panel } else if can { pal.text } else { pal.muted.gamma_multiply(0.6) };
            wedge(p, ring.center, mid - wide / 2.0, mid + wide / 2.0, r0 * z, r1 * z, fill, Stroke::new(1.5, t.line));
            let at = ring.center + toward(mid) * (r0 + r1) / 2.0 * z;
            if let Does::Paint(_, color) = c.does {
                p.circle(at, if on { 19.0 * z } else { 16.0 * z }, crate::colors::c32(color), Stroke::new(if on { 3.0 } else { 1.5 }, if on { pal.accent_text } else { t.edge }));
                return;
            }
            icons::paint(p, egui::Rect::from_center_size(at - vec2(0.0, 9.0 * z), vec2(20.0, 20.0) * z), c.icon, ink);
            p.text(at + vec2(0.0, 10.0 * z), egui::Align2::CENTER_CENTER, c.word, egui::FontId::proportional((11.5 * z).max(10.0)), ink);
        };
        for (k, c) in list.iter().enumerate() {
            let on = ring.open == Some(k) || under == Some((k, None));
            draw(c, k as f32 / n as f32, 1.0 / n as f32, HOLE, INNER, on, on && !matches!(c.does, Does::Ring(_)));
        }
        if let Some(k) = ring.open
            && let Does::Ring(more) = &list[k].does
        {
            let (from, each) = fan(k, n, more.len());
            for (j, c) in more.iter().enumerate() {
                draw(c, from + each * (j as f32 + 0.5), each, INNER + 4.0, OUTER, under == Some((k, Some(j))), true);
            }
        }
    });
}

/// A piece of a ring, as a strip of thin slices with a fine edge.
fn wedge(p: &egui::Painter, c: Pos2, from: f32, to: f32, r0: f32, r1: f32, fill: Color32, edge: Stroke) {
    let steps = 14;
    let mut mesh = egui::Mesh::default();
    let (mut near, mut far) = (Vec::new(), Vec::new());
    for s in 0..=steps {
        let d = toward(from + (to - from) * s as f32 / steps as f32);
        near.push(c + d * r0);
        far.push(c + d * r1);
        mesh.colored_vertex(c + d * r0, fill);
        mesh.colored_vertex(c + d * r1, fill);
        if s > 0 {
            let i = s as u32 * 2;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i, i + 1);
        }
    }
    p.add(egui::Shape::mesh(mesh));
    far.extend(near.into_iter().rev());
    p.add(egui::Shape::closed_line(far, edge));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_pick_the_wedge_under_the_finger() {
        let more = vec![act(Icon::Plus, "a", Act::Undo), act(Icon::Plus, "b", Act::Redo), act(Icon::Plus, "c", Act::Copy)];
        let mut list: Vec<Choice> = (0..6).map(|_| act(Icon::Plus, "x", Act::Paste)).collect();
        list[5].does = Does::Ring(more);
        assert_eq!(at(vec2(0.0, -10.0), &list, None), None, "the middle");
        for k in 0..6 {
            assert_eq!(at(toward(k as f32 / 6.0) * 70.0, &list, None), Some((k, None)));
        }
        // the second ring, across the top where directions start over
        let (from, each) = fan(5, 6, 3);
        for j in 0..3 {
            assert_eq!(at(toward(from + each * (j as f32 + 0.5)) * 140.0, &list, Some(5)), Some((5, Some(j))));
        }
        assert_eq!(at(toward(0.4) * 140.0, &list, Some(5)), None, "beside it");
        assert_eq!(at(toward(0.5) * 140.0, &list, None), Some((3, None)), "past the edge still counts");
    }
}
