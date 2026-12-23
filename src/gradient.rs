//! Gradients: colors that blend into each other, for shapes, text boxes,
//! headlines and page backgrounds. The math here is shared by the renderer
//! (raster.rs) and the previews, so both show the same colors.

use eframe::egui::{self, Color32, Sense, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::model::{Content, Item, Rgba};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Style {
    /// Straight across, at an angle.
    #[default]
    Straight,
    /// Rings, from a point outward.
    Round,
    /// A mesh: one color in each corner, all blending together.
    Corners,
}

/// A color and where it sits along the gradient (0 to 1). Corners don't
/// use `at`: their order is top left, top right, bottom left, bottom right.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub at: f32,
    pub color: Rgba,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    pub style: Style,
    pub stops: Vec<Stop>,
    /// Straight: which way it runs. 0 is left to right, 90 top to bottom.
    #[serde(default)]
    pub angle: f32,
    /// Round: where it starts. Corners: where the four colors meet evenly.
    /// 0 to 1 across and down.
    #[serde(default = "middle")]
    pub center: (f32, f32),
}

fn middle() -> (f32, f32) {
    (0.5, 0.5)
}

pub const MOST_COLORS: usize = 6;

/// Ready-made blends.
pub const READY: [(&str, &[&str]); 12] = [
    ("Sunrise", &["#f9d976", "#f39f86"]),
    ("Peach", &["#ffecd2", "#fcb69f"]),
    ("Rose", &["#f6d5f7", "#d1495b"]),
    ("Lilac", &["#e0c3fc", "#8ec5fc"]),
    ("Sky", &["#e0f3ff", "#2f8fd8"]),
    ("Ocean", &["#43cea2", "#185a9d"]),
    ("Meadow", &["#d4fc79", "#4caf6d"]),
    ("Gold", &["#a8781c", "#fbe38e", "#a8781c"]),
    ("Silver", &["#8e9aa5", "#f5f7f9", "#8e9aa5"]),
    ("Sunset", &["#fcb045", "#e1456b", "#6a3093"]),
    ("Berry", &["#ff9a9e", "#c2427f", "#4a1d6b"]),
    ("Rainbow", &["#e4572e", "#f3a712", "#6fbf4b", "#2f8fd8", "#7b2cbf"]),
];

impl Gradient {
    /// Straight down through `colors`, spaced evenly.
    pub fn of(colors: &[Rgba]) -> Self {
        let n = colors.len().max(2) - 1;
        let stops = colors.iter().enumerate().map(|(i, c)| Stop { at: i as f32 / n as f32, color: *c }).collect();
        Self { style: Style::Straight, stops, angle: 90.0, center: middle() }
    }

    /// Something to start from: `c` blending into a lighter or darker shade.
    pub fn from_color(c: Rgba) -> Self {
        let c = if c.is_clear() || c == Rgba::WHITE { Rgba::hex("#2f8fd8") } else { c };
        let light = 0.299 * c.0 as f32 + 0.587 * c.1 as f32 + 0.114 * c.2 as f32 > 128.0;
        let toward = if light { Rgba::BLACK } else { Rgba::WHITE };
        let other = mix(c, toward, if light { 0.45 } else { 0.7 });
        Self::of(&if light { [c, other] } else { [other, c] })
    }

    /// Stops in order from 0 to 1, always at least two.
    pub fn ordered(&self) -> Vec<Stop> {
        let mut v: Vec<Stop> = self.stops.iter().map(|s| Stop { at: if s.at.is_finite() { s.at.clamp(0.0, 1.0) } else { 0.0 }, color: s.color }).collect();
        v.sort_by(|a, b| a.at.total_cmp(&b.at));
        while v.len() < 2 {
            v.push(Stop { at: 1.0, color: v.first().map_or(Rgba::WHITE, |s| s.color) });
        }
        v
    }

    /// Evenly spread `n` colors, keeping the look as close as it can be.
    pub fn set_count(&mut self, n: usize) {
        let n = n.clamp(2, MOST_COLORS);
        let old = self.ordered();
        self.stops = (0..n)
            .map(|i| {
                let at = i as f32 / (n - 1) as f32;
                Stop { at, color: along(&old, at) }
            })
            .collect();
    }

    pub fn set_style(&mut self, style: Style) {
        if style == self.style {
            return;
        }
        if style == Style::Corners {
            let old = self.ordered();
            self.stops = [0.0, 0.35, 0.65, 1.0].iter().map(|at| Stop { at: *at, color: along(&old, *at) }).collect();
        } else if self.style == Style::Corners {
            for (i, s) in self.stops.iter_mut().enumerate() {
                s.at = i as f32 / 3.0;
            }
        }
        self.style = style;
        self.center = middle();
    }

    fn corner(&self, i: usize) -> Rgba {
        self.stops.get(i).or(self.stops.last()).map_or(Rgba::WHITE, |s| s.color)
    }

    /// Start and end of a straight blend in a `w` by `h` box: long enough
    /// that the first and last colors just reach the corners.
    pub fn line(&self, w: f32, h: f32) -> ((f32, f32), (f32, f32)) {
        let (s, c) = self.angle.to_radians().sin_cos();
        let half = (w * c).abs() / 2.0 + (h * s).abs() / 2.0;
        ((w / 2.0 - c * half, h / 2.0 - s * half), (w / 2.0 + c * half, h / 2.0 + s * half))
    }

    /// How far a round blend reaches, across and down: to the farther side.
    pub fn reach(&self, w: f32, h: f32) -> (f32, f32) {
        let far = |c: f32| c.clamp(0.0, 1.0).max(1.0 - c.clamp(0.0, 1.0));
        (w * far(self.center.0), h * far(self.center.1))
    }

    /// The color at (`x`, `y`) in a `w` by `h` box.
    pub fn at(&self, x: f32, y: f32, w: f32, h: f32) -> Rgba {
        self.at_with(&self.ordered(), x, y, w, h)
    }

    fn at_with(&self, stops: &[Stop], x: f32, y: f32, w: f32, h: f32) -> Rgba {
        let (w, h) = (w.max(1e-3), h.max(1e-3));
        match self.style {
            Style::Straight => {
                let (a, b) = self.line(w, h);
                let d = (b.0 - a.0, b.1 - a.1);
                let len = (d.0 * d.0 + d.1 * d.1).max(1e-6);
                along(stops, ((x - a.0) * d.0 + (y - a.1) * d.1) / len)
            }
            Style::Round => {
                let (rx, ry) = self.reach(w, h);
                let (dx, dy) = ((x - self.center.0 * w) / rx, (y - self.center.1 * h) / ry);
                along(stops, (dx * dx + dy * dy).sqrt())
            }
            Style::Corners => {
                // Bend each axis so the even mix falls on the center point.
                let bend = |t: f32, c: f32| t.clamp(0.0, 1.0).powf(0.5f32.ln() / c.clamp(0.05, 0.95).ln());
                let (u, v) = (bend(x / w, self.center.0), bend(y / h, self.center.1));
                mix(mix(self.corner(0), self.corner(1), u), mix(self.corner(2), self.corner(3), u), v)
            }
        }
    }

    /// `w` by `h` pixels of the gradient, not premultiplied.
    pub fn pixels(&self, w: usize, h: usize) -> Vec<Rgba> {
        let stops = self.ordered();
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                out.push(self.at_with(&stops, x as f32 + 0.5, y as f32 + 0.5, w as f32, h as f32));
            }
        }
        out
    }
}

pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
    Rgba(f(a.0, b.0), f(a.1, b.1), f(a.2, b.2), f(a.3, b.3))
}

/// The color at `t` along stops that are in order.
fn along(stops: &[Stop], t: f32) -> Rgba {
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else { return Rgba::WHITE };
    if t <= first.at {
        return first.color;
    }
    for p in stops.windows(2) {
        if t <= p[1].at {
            return mix(p[0].color, p[1].color, (t - p[0].at) / (p[1].at - p[0].at).max(1e-6));
        }
    }
    last.color
}

/// Things that can be filled with a gradient.
pub fn takes(it: &Item) -> bool {
    matches!(it.content, Content::Shape { .. } | Content::Text { .. } | Content::Headline { .. })
}

/// Paints the gradient over `r` on screen (previews).
pub fn paint(p: &egui::Painter, r: egui::Rect, g: &Gradient) {
    let stops = g.ordered();
    let n = 24u32;
    let mut mesh = egui::Mesh::default();
    for j in 0..=n {
        for i in 0..=n {
            let (x, y) = (r.width() * i as f32 / n as f32, r.height() * j as f32 / n as f32);
            mesh.colored_vertex(r.min + vec2(x, y), crate::colors::c32(g.at_with(&stops, x, y, r.width(), r.height())));
        }
    }
    for j in 0..n {
        for i in 0..n {
            let k = j * (n + 1) + i;
            mesh.add_triangle(k, k + 1, k + n + 1);
            mesh.add_triangle(k + 1, k + n + 2, k + n + 1);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// The Gradient window.
pub struct State {
    /// The page's background, rather than what's selected.
    pub page: bool,
    pub now: Gradient,
    /// The color being changed.
    stop: usize,
    /// How long the undo list was after this window's own step: its changes
    /// share one step, unless something else was done or undone since.
    mark: Option<usize>,
}

impl State {
    pub fn new(app: &App, page: bool) -> Self {
        let now = if page {
            app.page().blend.clone().unwrap_or_else(|| {
                let c = app.page().background;
                if c == Rgba::WHITE { Gradient::of(&[Rgba::hex("#e0f3ff"), Rgba::hex("#fde2e4")]) } else { Gradient::from_color(c) }
            })
        } else {
            let it = app.first_selected();
            it.and_then(|i| i.blend.clone()).unwrap_or_else(|| match it.map(|i| (&i.content, i.fill)) {
                Some((Content::Headline { look, second, .. }, _)) if !second.is_clear() && *second != look.color => Gradient::of(&[look.color, *second]),
                Some((Content::Headline { look, .. }, _)) => Gradient::from_color(look.color),
                Some((_, fill)) => Gradient::from_color(fill),
                None => Gradient::from_color(Rgba::NONE),
            })
        };
        Self { page, now, stop: 0, mark: None }
    }

    fn put(&mut self, app: &mut App, blend: Option<Gradient>) {
        if self.mark != Some(app.undo.len()) {
            app.checkpoint();
            self.mark = Some(app.undo.len());
        }
        app.dirty = true;
        if self.page {
            app.page_mut().blend = blend;
            return;
        }
        let ids = app.selected.clone();
        for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id) && takes(i)) {
            // Older versions of PrintCraft show the plain color instead.
            if it.fill.is_clear()
                && !matches!(it.content, Content::Headline { .. })
                && let Some(g) = &blend
            {
                it.fill = g.ordered()[0].color;
            }
            it.blend = blend.clone();
        }
    }
}

pub fn window(ctx: &egui::Context, app: &mut App, st: &mut State, open: &mut bool, close: &mut bool) {
    if !st.page && !app.first_selected().is_some_and(takes) {
        *close = true;
        return;
    }
    let before = st.now.clone();
    let mut remove = false;
    let mut done = false;
    let has = if st.page { app.page().blend.is_some() } else { app.first_selected().is_some_and(|i| i.blend.is_some()) };
    crate::dialogs::window(if st.page { "Page Gradient" } else { "Gradient" }).live(true).open(open).resizable(false).show(ctx, |ui| {
        crate::phone::set_width(ui, 420.0);
        if !app.phone {
            crate::widgets::hint(ui, "Changes show on the page as you make them. Drag this window by its title to see better.");
            ui.add_space(10.0);
        }
        // ready-made blends
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (name, colors) in READY {
                let g = Gradient::of(&colors.iter().map(|c| Rgba::hex(c)).collect::<Vec<_>>());
                let w = crate::phone::tile_width(ui, 60.0);
                let (r, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
                paint(ui.painter(), r.shrink(2.0), &g);
                let on = st.now.stops == g.stops && st.now.style != Style::Corners;
                let v = ui.visuals();
                let line = if on { Stroke::new(2.5, v.text_color()) } else { Stroke::new(1.0, if resp.hovered() { v.text_color() } else { v.weak_text_color() }) };
                ui.painter().rect_stroke(r, 6.0, line, egui::StrokeKind::Inside);
                crate::widgets::named(&resp, egui::WidgetType::Button, Some(on), name);
                if resp.on_hover_text(name).clicked() {
                    let (style, angle) = (st.now.style, st.now.angle);
                    st.now = Gradient { angle, ..g };
                    st.now.set_style(style);
                    st.stop = 0;
                }
            }
        });
        ui.add_space(14.0);
        let mut style = st.now.style as usize;
        if crate::widgets::segmented(ui, &mut style, &["Straight", "Round", "Mesh (4 corners)"]) {
            st.now.set_style([Style::Straight, Style::Round, Style::Corners][style]);
            st.stop = 0;
        }
        ui.add_space(10.0);
        preview(ui, st);
        ui.add_space(10.0);
        if st.now.style != Style::Corners {
            stop_bar(ui, st);
            ui.add_space(8.0);
        }
        egui::Grid::new("gradient-rows").num_columns(2).spacing([16.0, 12.0]).show(ui, |ui| {
            st.stop = st.stop.min(st.now.stops.len().saturating_sub(1));
            if st.now.style != Style::Corners {
                ui.label("Colors");
                let mut n = st.now.stops.len() as u32;
                if crate::widgets::stepper(ui, &mut n, 2, MOST_COLORS as u32, "") {
                    st.now.set_count(n as usize);
                    st.stop = st.stop.min(n as usize - 1);
                }
                ui.end_row();
            }
            ui.label(if st.now.style == Style::Corners { ["Top left", "Top right", "Bottom left", "Bottom right"][st.stop.min(3)].to_string() } else { format!("Color {}", st.stop + 1) });
            let mut c = st.now.stops[st.stop].color;
            if crate::dialogs::color_only(ui, &mut app.settings, &mut app.eyedropper, "gradient-color", &mut c) {
                st.now.stops[st.stop].color = c;
            }
            ui.end_row();
            if st.now.style == Style::Straight {
                ui.label("Direction");
                crate::widgets::slider(ui, &mut st.now.angle, 0.0..=360.0, |s| s.suffix("°").step_by(5.0));
                ui.end_row();
            }
        });
        let (ok, _) = crate::widgets::footer_end(ui, "Done", true, None, |ui| {
            if has && crate::widgets::tertiary(ui, "Remove Gradient").clicked() {
                remove = true;
            }
            if st.now.style != Style::Corners && crate::widgets::tertiary(ui, "Swap Ends").on_hover_text("Turn the colors around").clicked() {
                for s in &mut st.now.stops {
                    s.at = 1.0 - s.at;
                }
                st.now.stops.reverse();
            }
        });
        done = ok;
    });
    if remove {
        st.put(app, None);
        *close = true;
    } else if st.now != before || (done && !has) {
        let g = st.now.clone();
        st.put(app, Some(g));
    }
    *close |= done;
}

/// The gradient as it is now. For round and mesh blends, the middle can be
/// dragged; for a mesh, click a corner to change its color.
fn preview(ui: &mut egui::Ui, st: &mut State) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 130.0), Sense::click_and_drag());
    crate::widgets::named(&resp, egui::WidgetType::Image, None, "Preview");
    paint(ui.painter(), r, &st.now);
    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Outside);
    if st.now.style == Style::Straight {
        return;
    }
    let corners = [r.left_top() + vec2(16.0, 16.0), r.right_top() + vec2(-16.0, 16.0), r.left_bottom() + vec2(16.0, -16.0), r.right_bottom() + vec2(-16.0, -16.0)];
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked())
    {
        let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
        let corner = if st.now.style == Style::Corners { corners.iter().position(|c| c.distance(press) < 20.0) } else { None };
        match corner {
            Some(k) => st.stop = k,
            None => {
                let (x, y) = ((p.x - r.left()) / r.width(), (p.y - r.top()) / r.height());
                // settle in the exact middle
                let settle = |v: f32| if (v - 0.5).abs() < 0.03 { 0.5 } else { v };
                let edge = if st.now.style == Style::Corners { 0.1 } else { 0.0 };
                st.now.center = (settle(x.clamp(edge, 1.0 - edge)), settle(y.clamp(edge, 1.0 - edge)));
            }
        }
    }
    let at = pos2(r.left() + r.width() * st.now.center.0, r.top() + r.height() * st.now.center.1);
    ui.painter().circle_stroke(at, 8.0, Stroke::new(4.0, Color32::from_black_alpha(140)));
    ui.painter().circle_stroke(at, 8.0, Stroke::new(2.0, Color32::WHITE));
    if st.now.style == Style::Corners {
        for (k, c) in corners.iter().enumerate() {
            handle(ui, *c, st.now.corner(k), st.stop == k);
        }
    }
    resp.on_hover_text(if st.now.style == Style::Corners { "Click a corner to change its color; drag the ring to move the middle" } else { "Drag the ring to move the middle" });
}

fn handle(ui: &egui::Ui, at: egui::Pos2, c: Rgba, on: bool) {
    let p = ui.painter();
    p.circle(at, 9.0, crate::colors::c32(c), Stroke::new(2.5, Color32::WHITE));
    p.circle_stroke(at, 10.5, Stroke::new(1.0, Color32::from_black_alpha(120)));
    if on {
        p.circle_stroke(at, 13.0, Stroke::new(2.0, ui.visuals().text_color()));
    }
}

/// The colors along a bar, each with a handle: click one to change its
/// color, drag it to move it.
fn stop_bar(ui: &mut egui::Ui, st: &mut State) {
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let r = egui::Rect::from_center_size(all.center(), vec2(all.width() - 28.0, 16.0));
    let flat = Gradient { style: Style::Straight, angle: 0.0, ..st.now.clone() };
    paint(ui.painter(), r, &flat);
    ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Outside);
    for k in 0..st.now.stops.len() {
        let at = pos2(r.left() + r.width() * st.now.stops[k].at, r.center().y);
        let resp = ui.interact(egui::Rect::from_center_size(at, vec2(26.0, 30.0)), ui.scope_id().with(("stop", k)), Sense::click_and_drag());
        crate::widgets::named(&resp, egui::WidgetType::Button, Some(st.stop == k), &format!("Color {}", k + 1));
        if resp.clicked() || resp.drag_started() {
            st.stop = k;
        }
        if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            // Colors keep their order: each stays between its neighbors.
            let low = if k == 0 { 0.0 } else { st.now.stops[k - 1].at };
            let high = st.now.stops.get(k + 1).map_or(1.0, |s| s.at);
            st.now.stops[k].at = ((p.x - r.left()) / r.width()).clamp(low, high);
        }
        handle(ui, at, st.now.stops[k].color, st.stop == k);
        resp.on_hover_text("Click to change this color; drag to move it");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = Rgba(255, 0, 0, 255);
    const BLUE: Rgba = Rgba(0, 0, 255, 255);

    #[test]
    fn straight_runs_the_way_it_points() {
        let mut g = Gradient::of(&[RED, BLUE]);
        assert_eq!((g.at(50.0, 0.0, 100.0, 40.0), g.at(50.0, 40.0, 100.0, 40.0)), (RED, BLUE));
        let half = g.at(3.0, 20.0, 100.0, 40.0);
        assert!(half.0.abs_diff(128) <= 1 && half.2.abs_diff(128) <= 1, "{half:?}");
        g.angle = 0.0;
        assert_eq!((g.at(0.0, 9.0, 100.0, 40.0), g.at(100.0, 9.0, 100.0, 40.0)), (RED, BLUE));
        // At a slant the ends still reach the corners.
        g.angle = 45.0;
        assert_eq!((g.at(0.0, 0.0, 100.0, 40.0), g.at(100.0, 40.0, 100.0, 40.0)), (RED, BLUE));
    }

    #[test]
    fn round_and_corners() {
        let mut g = Gradient::of(&[RED, BLUE]);
        g.set_style(Style::Round);
        assert_eq!((g.at(50.0, 20.0, 100.0, 40.0), g.at(0.0, 20.0, 100.0, 40.0), g.at(0.0, 0.0, 100.0, 40.0)), (RED, BLUE, BLUE));
        g.set_style(Style::Corners);
        assert_eq!(g.stops.len(), 4);
        assert_eq!((g.at(0.0, 0.0, 9.0, 9.0), g.at(9.0, 9.0, 9.0, 9.0)), (RED, BLUE));
        g.set_style(Style::Straight);
        assert_eq!((g.stops[0].at, g.stops[3].at), (0.0, 1.0));
    }

    #[test]
    fn more_colors_keep_the_look() {
        let mut g = Gradient::of(&[RED, BLUE]);
        g.set_count(3);
        assert_eq!(g.stops[1].color, Rgba(128, 0, 128, 255));
        g.set_count(2);
        assert_eq!((g.stops[0].color, g.stops[1].color), (RED, BLUE));
        // Damaged files don't stop it drawing.
        let odd = Gradient { style: Style::Round, stops: vec![], angle: f32::NAN, center: (0.5, 0.5) };
        assert_eq!(odd.at(1.0, 1.0, 5.0, 5.0), Rgba::WHITE);
    }
}
