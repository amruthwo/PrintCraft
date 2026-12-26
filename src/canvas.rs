//! The page area: rulers, the page itself, items, selection handles and
//! mouse editing (move, resize, turn, double-click to type).

use std::hash::{Hash, Hasher};

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};
use crate::fonts::Bold as _;

use crate::app::{Act, App, Drag, ItemTexture};
use crate::model::*;
use crate::theme;

const RULER: f32 = 24.0;
const SCREEN_PPI: f32 = 96.0;
/// Drawn size of a resize handle (points).
const HANDLE: f32 = 10.0;
/// How close the pointer must be to grab a handle (points).
const GRAB: f32 = 13.0;
/// The same for a fingertip.
const GRAB_TOUCH: f32 = 24.0;

struct View {
    origin: Pos2,
    scale: f32, // screen points per inch
}

impl View {
    fn to_screen(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.origin.x + x * self.scale, self.origin.y + y * self.scale)
    }
    fn to_page(&self, p: Pos2) -> (f32, f32) {
        ((p.x - self.origin.x) / self.scale, (p.y - self.origin.y) / self.scale)
    }
}

fn rot(p: (f32, f32), c: (f32, f32), deg: f32) -> (f32, f32) {
    let (s, co) = deg.to_radians().sin_cos();
    let (dx, dy) = (p.0 - c.0, p.1 - c.1);
    (c.0 + dx * co - dy * s, c.1 + dx * s + dy * co)
}

/// Is the page point inside the item (taking its turn into account)?
fn hit(item: &Item, p: (f32, f32)) -> bool {
    let c = item.frame.center();
    let (x, y) = rot(p, c, -item.rotation);
    let slack = if matches!(item.content, Content::Line) { 0.08 } else { 0.0 };
    let f = item.frame;
    if let Content::Border { .. } = item.content {
        // Only the border band itself is clickable, so things inside it stay reachable.
        let band = 0.35;
        let inside = x >= f.x && x <= f.x + f.w && y >= f.y && y <= f.y + f.h;
        let core = x > f.x + band && x < f.x + f.w - band && y > f.y + band && y < f.y + f.h - band;
        return inside && !core;
    }
    x >= f.x - slack && x <= f.x + f.w + slack && y >= f.y - slack && y <= f.y + f.h + slack
}

/// Where on the open page a window point (egui points) falls, and the
/// topmost picture there, if any. None when it's off the page. Uses where
/// the canvas last drew the page.
pub fn drop_spot(ctx: &egui::Context, app: &App, p: Pos2) -> Option<((f32, f32), Option<u64>)> {
    let (scale, origin, panel, active): (f32, Pos2, usize, usize) = ctx.data(|d| d.get_temp(egui::Id::new("canvas-memo")))?;
    if panel != app.panel || active != app.active || scale <= 0.0 {
        return None;
    }
    let v = View { origin, scale };
    let (x, y) = v.to_page(p);
    if x < 0.0 || y < 0.0 || x > app.doc.width || y > app.doc.height {
        return None;
    }
    let under = app.page().items.iter().rev().find(|it| !it.locked && hit(it, (x, y)) && matches!(it.content, Content::Picture { .. })).map(|it| it.id);
    Some(((x, y), under))
}

/// A point on the page, measured from a table's own top-left corner.
fn in_table(it: &Item, at: (f32, f32)) -> (f32, f32) {
    let f = it.frame;
    let (x, y) = rot(at, f.center(), -it.rotation);
    let (x, y) = (x - f.x, y - f.y);
    (if it.flip_x { f.w - x } else { x }, if it.flip_y { f.h - y } else { y })
}

/// The other way around: where a point in a table is on the page.
fn from_table(it: &Item, (x, y): (f32, f32)) -> (f32, f32) {
    let f = it.frame;
    let (x, y) = (if it.flip_x { f.w - x } else { x }, if it.flip_y { f.h - y } else { y });
    rot((f.x + x, f.y + y), f.center(), it.rotation)
}

/// The line between two columns or rows of a table under the pointer.
fn table_line(view: &View, it: &Item, p: Pos2, touch: bool) -> Option<(bool, usize)> {
    let t = it.table().filter(|_| !it.locked)?;
    let at = view.to_page(p);
    if !hit(it, at) {
        return None;
    }
    let (x, y) = in_table(it, at);
    t.line_at(x, y, it.frame.w, it.frame.h, if touch { 9.0 } else { 4.0 } / view.scale)
}

fn handles(f: Frame) -> [(f32, f32); 8] {
    let (x0, y0, x1, y1) = (f.x, f.y, f.x + f.w, f.y + f.h);
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    [(x0, y0), (mx, y0), (x1, y0), (x1, my), (x1, y1), (mx, y1), (x0, y1), (x0, my)]
}

fn content_key(item: &Item, ppi: f32) -> u64 {
    let mut probe = item.clone();
    probe.frame.x = 0.0;
    probe.frame.y = 0.0;
    probe.rotation = 0.0;
    probe.flip_x = false;
    probe.flip_y = false;
    probe.id = 0;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&probe).unwrap_or_default().hash(&mut h);
    (ppi as u32).hash(&mut h);
    h.finish()
}

/// May something already on screen be drawn afresh now, to be sharp at a new
/// zoom? On a phone not while two fingers are zooming (it's stretched
/// instead, which is instant), and after that one thing a frame.
fn may_redraw(app: &mut App, ctx: &egui::Context) -> bool {
    if app.phone && (app.pinching || app.redrawn > 0) {
        ctx.request_repaint();
        return false;
    }
    app.redrawn += 1;
    true
}

fn texture_for(app: &mut App, ctx: &egui::Context, page: usize, item: &Item, want_ppi: f32) -> Option<(egui::TextureId, f32, f32)> {
    // Render resolution in steps so zooming doesn't redraw every frame.
    let mut ppi = (want_ppi / 24.0).ceil().max(1.0) * 24.0;
    let longest = item.frame.w.max(item.frame.h).max(0.01);
    ppi = ppi.min(3000.0 / longest).max(8.0);
    let key = content_key(item, ppi);
    let at = slot(page, item.id);
    if let Some(t) = app.textures.get(&at)
        && (t.key == key || !may_redraw(app, ctx))
        && let Some(t) = app.textures.get(&at)
    {
        return Some((t.tex.id(), t.pad, t.ppi));
    }
    let mut r = crate::raster::render_item(item, &app.doc, &app.fonts, &app.pics, ppi)?;
    // A shadow or glow needs room around it: no bigger than the graphics
    // chip can hold.
    let most = ctx.input(|i| i.max_texture_side) as f32;
    let side = r.pixmap.width().max(r.pixmap.height()) as f32;
    if side > most {
        ppi *= most / side * 0.98;
        r = crate::raster::render_item(item, &app.doc, &app.fonts, &app.pics, ppi)?;
    }
    let rgba = crate::raster::pixmap_to_rgba(&r.pixmap);
    let img = egui::ColorImage::from_rgba_unmultiplied([r.pixmap.width() as usize, r.pixmap.height() as usize], &rgba);
    let tex = ctx.load_texture(format!("item{page}-{}", item.id), img, egui::TextureOptions::LINEAR);
    let id = tex.id();
    app.textures.insert(at, ItemTexture { key, tex, pad: r.pad, ppi });
    Some((id, r.pad, ppi))
}

/// Room for a page's name above it, and the gap between pages (points).
const LABEL_H: f32 = 24.0;
const PAGE_GAP: f32 = 30.0;
/// The "Add a Page" button under the last page.
const ADD_H: f32 = 40.0;
/// Guideline color.
const GUIDE: Color32 = Color32::from_rgb(0, 166, 214);

/// Texture slot for an item on a page. Item ids are unique within a
/// project; the page number keeps older files that repeat ids apart.
fn slot(page: usize, id: u64) -> u64 {
    id ^ ((page as u64 + 1) << 44)
}

/// Where each page goes, before scrolling: (page, rect), the size of
/// everything together, and the Add a Page button.
fn lay_out(app: &App, area: Rect, scale: f32) -> (Vec<(usize, Rect)>, Vec2, Option<Rect>) {
    let (pw, ph) = (app.doc.width * scale, app.doc.height * scale);
    if app.settings.legacy_pages {
        return (vec![(app.panel, Rect::from_min_size(Pos2::ZERO, vec2(pw, ph)))], vec2(pw, ph), None);
    }
    let n = app.doc.panels.len();
    let cols = if app.settings.tile_pages { (((area.width() - 40.0 + PAGE_GAP) / (pw + PAGE_GAP)).floor() as usize).clamp(1, n) } else { 1 };
    let rows = n.div_ceil(cols);
    let cell = vec2(pw + PAGE_GAP, LABEL_H + ph + PAGE_GAP);
    let pages = (0..n).map(|i| (i, Rect::from_min_size(pos2((i % cols) as f32 * cell.x, (i / cols) as f32 * cell.y + LABEL_H), vec2(pw, ph)))).collect();
    let w = cols as f32 * cell.x - PAGE_GAP;
    let h = rows as f32 * cell.y;
    let bw = pw.clamp(160.0, 320.0_f32.max(pw * 0.5)).min(w.max(160.0));
    let add = Rect::from_min_size(pos2((w - bw) / 2.0, h), vec2(bw, ADD_H));
    (pages, vec2(w.max(bw), h + ADD_H + 16.0), Some(add))
}

/// Draw one page: paper, background, items, printable area, folds and
/// guidelines. `skip` is the item being typed into.
fn paint_page(app: &mut App, ctx: &egui::Context, painter: &egui::Painter, pg: usize, view: &View, pal: &theme::Palette) {
    let (pw, ph) = (app.doc.width, app.doc.height);
    let scale = view.scale;
    let page_rect = Rect::from_min_size(view.origin, vec2(pw * scale, ph * scale));
    for i in 1..=4 {
        let f = i as f32 * 2.0;
        painter.rect_filled(page_rect.translate(vec2(f * 0.6, f * 0.8)).expand(f * 0.3), 4.0, pal.page_shadow.gamma_multiply(0.35));
    }
    let (bg, pattern, blend) = {
        let p = &app.doc.panels[pg];
        (p.background, p.pattern, p.blend.clone())
    };
    painter.rect_filled(page_rect, 0.0, Color32::from_rgba_unmultiplied(bg.0, bg.1, bg.2, 255));
    if pattern != 0 || blend.is_some() {
        // Patterned or blended background, drawn by the same renderer the printer uses.
        let ppi = (scale * ctx.pixels_per_point()).min(2400.0 / pw.max(ph)).max(8.0);
        let key = {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            let p = &app.doc.panels[pg];
            (p.pattern, p.pattern_color.0, p.pattern_color.1, p.pattern_color.2, bg.0, bg.1, bg.2, (ppi / 8.0) as u32, (pw * 100.0) as u32, (ph * 100.0) as u32, (p.pattern_scale * 100.0) as u32).hash(&mut h);
            serde_json::to_string(&blend).unwrap_or_default().hash(&mut h);
            h.finish()
        };
        let bslot = u64::MAX - 7 - pg as u64;
        let have = app.textures.get(&bslot).map(|t| t.key);
        if have != Some(key)
            && (have.is_none() || may_redraw(app, ctx))
            && let Some(pm) = crate::raster::background_image(&app.doc.panels[pg], pw, ph, ppi)
        {
            let rgba = crate::raster::pixmap_to_rgba(&pm);
            let tex = ctx.load_texture(format!("page-bg{pg}"), egui::ColorImage::from_rgba_unmultiplied([pm.width() as usize, pm.height() as usize], &rgba), egui::TextureOptions::LINEAR);
            app.textures.insert(bslot, ItemTexture { key, tex, pad: 0.0, ppi });
        }
        if let Some(t) = app.textures.get(&bslot) {
            painter.image(t.tex.id(), page_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
    }

    // Phone screens are finer than anyone can see; drawing for all of it is slow.
    let ppp = if app.phone { ctx.pixels_per_point().min(2.0) } else { ctx.pixels_per_point() };
    let typing = if pg == app.panel { app.editing.as_ref().map(|(id, _)| *id) } else { None };
    let mut items = app.doc.panels[pg].items.clone();
    for item in &mut items {
        if typing == Some(item.id) {
            // In a table only the words of the cell being typed in are left
            // out; it's shown straight, to line up with the typing.
            let cell = app.edit_cell;
            let Some(c) = item.table_mut().and_then(|t| t.cells.get_mut(cell?)) else { continue };
            c.text.clear();
            c.runs.clear();
            (item.rotation, item.flip_x, item.flip_y) = (0.0, false, false);
        }
        let item = &*item;
        if let Content::Text { text, .. } = &item.content
            && text.is_empty()
        {
            let r = Rect::from_min_size(view.to_screen(item.frame.x, item.frame.y), vec2(item.frame.w * scale, item.frame.h * scale));
            painter.rect_stroke(r, 2.0, Stroke::new(1.0, pal.muted.gamma_multiply(0.6)), egui::StrokeKind::Inside);
            painter.text(r.left_top() + vec2(6.0, 4.0), egui::Align2::LEFT_TOP, "Type your text here", egui::FontId::proportional(13.0), pal.muted);
        }
        let Some((tex, pad, ppi)) = texture_for(app, ctx, pg, item, scale * ppp) else { continue };
        let k = scale / ppi; // texture px -> screen points
        let tl = view.to_screen(item.frame.x, item.frame.y) - vec2(pad * k, pad * k);
        let size = vec2(item.frame.w * scale + 2.0 * pad * k, item.frame.h * scale + 2.0 * pad * k);
        let rect = Rect::from_min_size(tl, size);
        let mut uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if item.flip_x {
            std::mem::swap(&mut uv.min.x, &mut uv.max.x);
        }
        if item.flip_y {
            std::mem::swap(&mut uv.min.y, &mut uv.max.y);
        }
        let mut mesh = egui::Mesh::with_texture(tex);
        mesh.add_rect_with_uv(rect, uv, Color32::WHITE.gamma_multiply(item.opacity.clamp(0.0, 1.0)));
        if item.rotation.abs() > 0.01 {
            let c = view.to_screen(item.frame.center().0, item.frame.center().1);
            mesh.rotate(egui::emath::Rot2::from_angle(item.rotation.to_radians()), c);
        }
        painter.add(egui::Shape::mesh(mesh));
    }

    // Printable area: most printers can't reach the very edge of the paper.
    let m = app.settings.printable_margin;
    if app.settings.show_printable && m > 0.0 {
        let r = Rect::from_min_max(view.to_screen(m, m), view.to_screen(pw - m, ph - m));
        let dash = |a: Pos2, b: Pos2| {
            painter.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.0, Color32::from_rgba_unmultiplied(214, 70, 90, 150)), 5.0, 4.0));
        };
        dash(r.left_top(), r.right_top());
        dash(r.right_top(), r.right_bottom());
        dash(r.right_bottom(), r.left_bottom());
        dash(r.left_bottom(), r.left_top());
    }
    // Fold lines (brochures) and sheet joins (banners).
    let fold = Stroke::new(1.2, Color32::from_rgba_unmultiplied(80, 120, 200, 170));
    let vline = |x: f32, label: &str| {
        let (a, b) = (view.to_screen(x, 0.0), view.to_screen(x, ph));
        painter.extend(egui::Shape::dashed_line(&[a, b], fold, 8.0, 5.0));
        painter.text(a + vec2(4.0, 4.0), egui::Align2::LEFT_TOP, label, egui::FontId::proportional(11.0), fold.color);
    };
    match app.doc.kind {
        crate::kinds::Kind::Brochure => {
            vline(pw / 3.0, "fold");
            vline(pw * 2.0 / 3.0, "fold");
        }
        crate::kinds::Kind::Banner => {
            if let Some(b) = &app.doc.banner {
                let (seg, _) = Project::banner_segment(b, crate::model::BANNER_MARGIN);
                let mut x = seg;
                while x < pw - 0.01 {
                    vline(x, "trim & tape");
                    x += seg;
                }
            }
        }
        _ => {}
    }
    // Guidelines placed from the rulers (screen only, never printed).
    if app.settings.show_guides {
        let over = 10.0;
        for (i, g) in app.doc.panels[pg].guides.iter().enumerate() {
            let selected = app.guide_sel == Some((pg, i));
            let dragged = app.guide_drag.filter(|d| d.page == pg && d.index == i);
            let s = view.to_screen(g.at, g.at);
            let (a, b) = if g.vertical { (pos2(s.x, page_rect.top() - over), pos2(s.x, page_rect.bottom() + over)) } else { (pos2(page_rect.left() - over, s.y), pos2(page_rect.right() + over, s.y)) };
            if dragged.is_some_and(|d| d.removing) {
                painter.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.0, Color32::from_rgba_unmultiplied(214, 70, 90, 160)), 6.0, 4.0));
            } else {
                let w = if selected || dragged.is_some() { 1.8 } else { 1.0 };
                painter.line_segment([a, b], Stroke::new(w, if selected { GUIDE } else { GUIDE.gamma_multiply(0.85) }));
            }
        }
    }
}

pub fn show(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let mut out = None;
    let ctx = ui.ctx().clone();
    let pal = theme::palette(app.settings.look);
    let full = ui.available_rect_before_wrap();
    // With a phone's keyboard up there's no height to spare for them.
    let rulers_on = app.settings.rulers(app.phone) && (!app.phone || full.height() > 240.0);
    let ruler = if rulers_on { ruler_width(app) } else { 0.0 };
    let area = Rect::from_min_max(full.min + vec2(ruler, ruler), full.max);
    ui.painter().rect_filled(full, 0.0, pal.workspace);
    app.panel = app.panel.min(app.doc.panels.len() - 1);
    let legacy = app.settings.legacy_pages;

    let (pw, ph) = (app.doc.width, app.doc.height);
    if app.fit_pending && area.width() > 50.0 {
        let label = if legacy { 0.0 } else { LABEL_H };
        let (w, h) = (area.width(), area.height());
        let n = app.doc.panels.len();
        // a phone has no room to spare around the page
        let edge = if app.phone { 20.0 } else { 60.0 };
        let one = ((w - edge) / (pw * SCREEN_PPI)).min((h - if app.phone { 28.0 } else { 60.0 } - label) / (ph * SCREEN_PPI));
        let s = if legacy || n == 1 {
            one
        } else if app.settings.tile_pages {
            // As many pages as fit, side by side, all in view if possible.
            (1..=n)
                .map(|c| {
                    let rows = n.div_ceil(c) as f32;
                    let c = c as f32;
                    ((w - 40.0 - (c - 1.0) * PAGE_GAP) / (c * pw * SCREEN_PPI)).min((h - 40.0 - rows * LABEL_H - (rows - 1.0) * PAGE_GAP) / (rows * ph * SCREEN_PPI))
                })
                .fold(0.0, f32::max)
                .max(one * 0.25)
        } else {
            // One page, with the top of the next one peeking out below.
            ((w - edge) / (pw * SCREEN_PPI)).min((h - 2.0 * LABEL_H - PAGE_GAP - 70.0) / (ph * SCREEN_PPI))
        };
        app.zoom = s.clamp(0.05, 6.0);
        app.pan = Vec2::ZERO;
        app.fit_pending = false;
        if !legacy {
            app.scroll_to = Some(app.panel);
        }
    }
    let memo = egui::Id::new("canvas-memo");
    // Two fingers: pinch to zoom, move both to move the page.
    let mut pinch: Option<(Pos2, Pos2)> = None;
    if let Some(t) = ctx.multi_touch()
        && (app.pinching || (area.contains(t.start_pos) && ctx.layer_id_at(t.start_pos).is_none_or(|l| l == ui.layer_id())))
    {
        // Whatever the first finger had begun to do goes back.
        if !app.pinching {
            app.selected = std::mem::take(&mut app.before_touch);
        }
        app.drag = None;
        if let Some(before) = app.drag_snapshot.take() {
            app.doc = before;
        }
        app.pinching = true;
        app.type_view = None;
        app.zoom = (app.zoom * t.zoom_delta).clamp(0.05, 6.0);
        pinch = Some((t.center_pos - t.translation_delta, t.center_pos));
    } else if app.pinching && !ctx.input(|i| i.any_touches() || i.pointer.any_down() || i.pointer.any_released()) {
        app.pinching = false;
    }
    // Done typing on a phone: the page goes back to how it was.
    if app.editing.is_none()
        && let Some((zoom, pan)) = app.type_view.take()
    {
        (app.zoom, app.pan) = (zoom, pan);
        ctx.data_mut(|d| d.remove::<(f32, Pos2, usize, usize)>(memo));
    }
    app.redrawn = 0;
    if app.editing.is_none() {
        crate::platform::keyboard_stop();
    }
    let scale = SCREEN_PPI * app.zoom;
    // Phone layout: once a tool panel closes, the page goes back to where it
    // was (unless it has been moved since).
    if app.tool.is_none()
        && !app.covered
        && let Some((before, moved)) = app.tool_view.take()
        && app.pan == moved
    {
        app.pan = before;
    }

    // Lay the pages out. Every-page view: pages hang from the top of the
    // workspace and scroll; Legacy Pages: the one page sits in the middle.
    let (mut placed, size, mut add_rect) = lay_out(app, area, scale);
    let base_of = |pan: Vec2| if legacy { area.center() - size / 2.0 + pan } else { pos2(area.center().x - size.x / 2.0 + pan.x, area.top() + pan.y) };
    {
        // Don't let the pages scroll out of reach.
        let b = base_of(app.pan);
        let keep = 80.0;
        let mut d = Vec2::ZERO;
        if b.y + size.y < area.top() + keep {
            d.y = area.top() + keep - (b.y + size.y);
        } else if b.y > area.bottom() - keep {
            d.y = area.bottom() - keep - b.y;
        }
        if b.x + size.x < area.left() + keep {
            d.x = area.left() + keep - (b.x + size.x);
        } else if b.x > area.right() - keep {
            d.x = area.right() - keep - b.x;
        }
        app.pan += d;
    }
    let mut shift = base_of(app.pan).to_vec2();
    let active_rect = |placed: &[(usize, Rect)], panel: usize| placed.iter().find(|p| p.0 == panel).or(placed.first()).map(|p| p.1).unwrap_or(Rect::NOTHING);
    // Bring a page into view, or keep the spot under the pointer still while zooming.
    let prev: Option<(f32, Pos2, usize, usize)> = ctx.data(|d| d.get_temp(memo));
    let mut extra = Vec2::ZERO;
    if let Some(i) = app.scroll_to.take() {
        let r = active_rect(&placed, i).translate(shift);
        if !legacy {
            let single = app.doc.panels.len() == 1;
            let mut want = r.min;
            // Everything fits: show it all, centered. Otherwise bring the page
            // to the top (or the middle, for a one-page project).
            want.x = if size.x <= area.width() - 20.0 { r.min.x - app.pan.x } else { area.center().x - r.width() / 2.0 };
            want.y = if size.y <= area.height() - 20.0 {
                r.min.y + (area.center().y - size.y / 2.0) - (area.top() + app.pan.y)
            } else if single && r.height() + LABEL_H <= area.height() - 24.0 {
                area.center().y + LABEL_H / 2.0 - r.height() / 2.0
            } else {
                area.top() + 12.0 + LABEL_H
            };
            extra = want - r.min;
        }
    } else if let Some((ps, po, pp, pt)) = prev
        && ((ps - scale).abs() > 0.001 || pinch.is_some())
        && pp == app.panel
        && pt == app.active
    {
        let anchor = ctx.input(|i| i.pointer.hover_pos()).filter(|p| area.contains(*p)).unwrap_or(area.center());
        let r = active_rect(&placed, app.panel).translate(shift);
        // the spot that was between two fingers stays between them
        let (from, to) = pinch.unwrap_or((anchor, anchor));
        let u = (from - po) / ps;
        extra = (to - u * scale) - r.min;
    }
    app.pan += extra;
    shift += extra;
    for p in placed.iter_mut() {
        p.1 = p.1.translate(shift);
    }
    if let Some(r) = add_rect.as_mut() {
        *r = r.translate(shift);
    }

    // Phone layout: keep what's being changed in sight above its tool panel.
    if (app.tool.is_some() || app.covered)
        && app.tool_view.is_none()
        && app.editing.is_none()
        && let Some(f) = app.first_selected().map(|i| i.frame)
    {
        let page = active_rect(&placed, app.panel).min;
        let (top, bottom) = (page.y + f.y * scale, page.y + (f.y + f.h) * scale);
        let by = if bottom > area.bottom() - 16.0 { (area.bottom() - 16.0 - bottom).max(area.top() + 34.0 - top) } else { 0.0 };
        // Sideways, the panel is beside the page instead.
        let (left, right) = (page.x + f.x * scale, page.x + (f.x + f.w) * scale);
        let across = if left < area.left() + 16.0 { area.left() + 16.0 - left } else if right > area.right() - 16.0 { (area.right() - 16.0 - right).max(area.left() + 16.0 - left) } else { 0.0 };
        let by = vec2(if crate::phone::sideways(&ctx) { across } else { 0.0 }, by.min(0.0));
        app.tool_view = Some((app.pan, app.pan + by));
        if by != Vec2::ZERO {
            app.pan += by;
            ctx.request_repaint();
        }
    }

    let resp = ui.interact(area, ui.scope_id().with("canvas"), Sense::click_and_drag());
    let painter = ui.painter_at(area);

    // A press on another page makes it the page being worked on.
    let page_at = |p: Pos2| placed.iter().find(|(_, r)| r.expand2(vec2(PAGE_GAP / 2.0, (PAGE_GAP + LABEL_H) / 2.0)).contains(p)).map(|x| x.0);
    if !legacy && app.drag.is_none() && app.guide_drag.is_none() {
        let (any, pos) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        if any
            && let Some(p) = pos
            && area.contains(p)
            && resp.hovered()
            && let Some(pg) = page_at(p)
            && pg != app.panel
        {
            app.commit_edit();
            app.panel = pg;
            app.selected.clear();
            app.guide_sel = None;
        }
    }

    // The page being worked on goes last, so something dragged past its
    // edge (onto another page) stays in sight on top.
    let mut order = placed.clone();
    order.sort_by_key(|(pg, _)| *pg == app.panel);
    for (pg, r) in order {
        if r.expand(24.0).intersects(area) {
            let v = View { origin: r.min, scale };
            paint_page(app, &ctx, &painter, pg, &v, &pal);
        }
    }
    let page_rect = active_rect(&placed, app.panel);
    let view = View { origin: page_rect.min, scale };

    // Page names above each page, with the page menu; Add a Page below.
    if !legacy {
        let many = app.doc.panels.len() > 1;
        for (pg, r) in placed.clone() {
            let label = Rect::from_min_max(pos2(r.left(), r.top() - LABEL_H), pos2(r.right(), r.top() - 3.0));
            if !label.intersects(area) {
                continue;
            }
            let active = pg == app.panel;
            let name = app.doc.panels[pg].name.clone();
            let lr = ui.interact(label.intersect(area), ui.scope_id().with(("page-label", pg)), Sense::click());
            let color = if active && many { pal.accent } else if lr.hovered() { pal.text } else { pal.muted };
            let font = egui::FontId::proportional(13.0);
            painter.text(label.left_center(), egui::Align2::LEFT_CENTER, &name, font.clone(), color);
            if many {
                let n = format!("{} of {}", pg + 1, app.doc.panels.len());
                painter.text(label.right_center() - vec2(30.0, 0.0), egui::Align2::RIGHT_CENTER, n, egui::FontId::proportional(11.0), pal.muted);
            }
            if lr.clicked() && !active {
                out = Some(Act::Panel(pg));
            }
            lr.on_hover_text("Click to work on this page. Right-click for page choices.").context_menu(|ui| crate::chrome::page_menu(ui, app, pg));
            let dots = Rect::from_min_max(pos2(label.right() - 24.0, label.top()), label.right_bottom());
            if dots.intersects(area) {
                ui.scope_builder(egui::UiBuilder::new().max_rect(dots), |ui| {
                    let (r, resp) = ui.allocate_exact_size(dots.size(), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 6.0, crate::theme::tones(app.settings.look).button_hover);
                    }
                    crate::icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(16.0, 16.0)), crate::icons::Icon::More, ui.visuals().text_color());
                    let resp = resp.on_hover_text("Page choices");
                    egui::Popup::menu(&resp).show(|ui| crate::chrome::page_menu(ui, app, pg));
                });
            }
        }
        if let Some(r) = add_rect
            && r.intersects(area)
        {
            let ar = ui.interact(r, ui.scope_id().with("add-page"), Sense::click());
            let c = if ar.hovered() { pal.accent } else { pal.muted };
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.2, c), 6.0, 4.0));
            painter.text(r.center(), egui::Align2::CENTER_CENTER, "+  Add a Page", egui::FontId::proportional(14.0), c);
            if ar.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                out = Some(Act::AddPanel);
            }
        }
    }

    // Snap guides while dragging.
    if app.drag.is_some() {
        for (vertical, at) in &app.guides {
            let (a, b) = if *vertical { (view.to_screen(*at, -0.3), view.to_screen(*at, ph + 0.3)) } else { (view.to_screen(-0.3, *at), view.to_screen(pw + 0.3, *at)) };
            painter.line_segment([a, b], Stroke::new(1.2, Color32::from_rgb(222, 64, 160)));
        }
    }

    let items = app.page().items.clone();
    // Selection outlines and handles.
    let sel: Vec<Item> = items.iter().filter(|i| app.selected.contains(&i.id)).cloned().collect();
    for it in &sel {
        let c = it.frame.center();
        let corners = [(it.frame.x, it.frame.y), (it.frame.x + it.frame.w, it.frame.y), (it.frame.x + it.frame.w, it.frame.y + it.frame.h), (it.frame.x, it.frame.y + it.frame.h)];
        let pts: Vec<Pos2> = corners.iter().map(|p| rot(*p, c, it.rotation)).map(|(x, y)| view.to_screen(x, y)).collect();
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5, pal.selection)));
        if app.editing.is_none()
            && let Some(b) = app.chosen_block()
            && let Some(t) = it.table()
        {
            // The cells chosen in a table.
            let (xs, ys) = (t.xs(it.frame.w), t.ys(it.frame.h));
            let pts: Vec<Pos2> = [(b.1, b.0), (b.3 + 1, b.0), (b.3 + 1, b.2 + 1), (b.1, b.2 + 1)]
                .iter()
                .map(|(x, y)| from_table(it, (xs[*x], ys[*y])))
                .map(|(x, y)| view.to_screen(x, y))
                .collect();
            painter.add(egui::Shape::convex_polygon(pts, pal.selection.gamma_multiply(0.14), Stroke::new(2.0, pal.selection)));
        }
        if sel.len() == 1 && !it.locked {
            for (x, y) in handles(it.frame) {
                let (x, y) = rot((x, y), c, it.rotation);
                let p = view.to_screen(x, y);
                painter.circle(p, HANDLE / 2.0 + if app.phone { 2.5 } else { 0.5 }, Color32::WHITE, Stroke::new(2.0, pal.selection));
            }
            let top = rot((c.0, it.frame.y), c, it.rotation);
            let knob = rotate_knob(&view, it);
            painter.line_segment([view.to_screen(top.0, top.1), knob], Stroke::new(1.0, pal.selection));
            painter.circle(knob, if app.phone { 11.0 } else { 7.0 }, pal.selection, Stroke::new(2.0, Color32::WHITE));
            crate::icons::paint(&painter, Rect::from_center_size(knob, vec2(11.0, 11.0)), crate::icons::Icon::TurnRight, Color32::WHITE);
            if let Some(b) = bulge_handle(&view, it) {
                painter.circle(b, 7.0, Color32::from_rgb(76, 182, 140), Stroke::new(2.0, Color32::WHITE));
                crate::icons::paint(&painter, Rect::from_center_size(b, vec2(11.0, 11.0)), crate::icons::Icon::Resize, Color32::WHITE);
            }
            if let Some(w) = warp_handle(&view, it) {
                let pts = vec![w + vec2(0.0, -8.0), w + vec2(8.0, 0.0), w + vec2(0.0, 8.0), w + vec2(-8.0, 0.0)];
                painter.add(egui::Shape::convex_polygon(pts, Color32::from_rgb(222, 64, 160), Stroke::new(1.5, Color32::WHITE)));
            }
        }
        if it.locked {
            let p = view.to_screen(it.frame.x, it.frame.y);
            let badge = Rect::from_min_size(p + vec2(4.0, 4.0), vec2(20.0, 20.0));
            painter.circle(badge.center(), 10.0, Color32::WHITE, Stroke::new(1.5, pal.selection));
            crate::icons::paint(&painter, badge.shrink(4.0), crate::icons::Icon::Lock, pal.selection);
        }
    }
    if let Some(Drag::Marquee { origin }) = &app.drag
        && ctx.input(|i| i.pointer.primary_down())
        && let Some(p) = ctx.input(|i| i.pointer.interact_pos())
    {
        let a = view.to_screen(origin.0, origin.1);
        painter.rect(Rect::from_two_pos(a, p), 0.0, pal.selection.gamma_multiply(0.1), Stroke::new(1.0, pal.selection), egui::StrokeKind::Middle);
    }

    // Rulers, measured from the page being worked on, and their guidelines.
    if rulers_on {
        let at = resp.hover_pos();
        rulers(ui, full, &view, app, &pal, page_rect, at);
        if let Some(a) = guide_rulers(ui, app, full, &view, &pal) {
            out = Some(a);
        }
    }
    ctx.data_mut(|d| d.insert_temp(memo, (scale, page_rect.min, app.panel, app.active)));

    // Mouse: press -> move -> release, using where the button went down.
    let hover = resp.hover_pos();
    app.pointer_in = hover
        .and_then(|p| {
            let r = page_at(p).and_then(|pg| placed.iter().find(|x| x.0 == pg)).map(|x| x.1).unwrap_or(page_rect);
            View { origin: r.min, scale }.to_page(p).into()
        })
        .filter(|(x, y): &(f32, f32)| *x >= 0.0 && *y >= 0.0 && *x <= pw && *y <= ph);
    let (pressed, sec_pressed, released, down, origin, now) = ctx.input(|i| {
        (i.pointer.primary_pressed(), i.pointer.secondary_pressed(), i.pointer.primary_released(), i.pointer.primary_down(), i.pointer.press_origin(), i.pointer.interact_pos())
    });
    let pinching = app.pinching;
    let app_ring_shut = app.ring.is_none();
    let over_canvas = |p: Pos2| area.contains(p) && resp.hovered() && !pinching && app_ring_shut;
    if pressed
        && let Some(p) = origin
        && over_canvas(p)
    {
        // Clicking a table that was already selected types in the cell;
        // the first click only selects it.
        let was = app.selected.clone();
        let picking = app.eyedropper.is_some();
        press(app, &view, p, &items, false, &ctx);
        // (a handle can sit over a small cell; clicking it without a drag counts)
        let still = matches!(app.drag, Some(Drag::Move { .. } | Drag::Resize { .. })) || app.first_selected().is_some_and(|i| i.locked);
        let ready = !picking && still && was.len() == 1 && was == app.selected && !ctx.input(|i| i.modifiers.shift || i.modifiers.command);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("table-ready"), ready));
    }
    if sec_pressed
        && let Some(p) = now
        && over_canvas(p)
    {
        press(app, &view, p, &items, true, &ctx);
    }
    // A long press is a right-click (and in the touch layout, the other way
    // around): choose what's under it, then its menu or ring.
    if (resp.long_touched() || (app.phone && resp.secondary_clicked()))
        && !pinching
        && let Some(p) = now
    {
        app.end_drag();
        press(app, &view, p, &items, true, &ctx);
        if app.phone {
            app.tool = None;
            // over the bars too, where the page alone hasn't the height
            let room = if area.height() < 356.0 { ctx.content_rect() } else { area };
            crate::ring::open(app, p, room);
        }
    }
    if down
        && let Some(p) = now
        && app.drag.is_some()
    {
        drag_to(app, &view, p, &ctx);
    }
    if released || (!down && app.drag.is_some()) {
        if let Some(Drag::Marquee { origin }) = &app.drag {
            if let Some(p) = now {
                let (a, b) = (*origin, view.to_page(p));
                let (x0, y0, x1, y1) = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
                if (x1 - x0) * view.scale > 4.0 || (y1 - y0) * view.scale > 4.0 {
                    app.selected = items
                        .iter()
                        .filter(|i| !i.locked && i.frame.x < x1 && i.frame.y < y1 && i.frame.x + i.frame.w > x0 && i.frame.y + i.frame.h > y0 && !matches!(i.content, Content::Border { .. }))
                        .map(|i| i.id)
                        .collect();
                }
            }
            app.drag = None;
        } else {
            // Let go over another page: the dragged things move to that page,
            // where they were dropped.
            if matches!(app.drag, Some(Drag::Move { .. }))
                && !legacy
                && let Some(p) = now
                && let Some(tg) = page_at(p)
                && tg != app.panel
                && let Some(target) = placed.iter().find(|x| x.0 == tg).map(|x| x.1)
            {
                let (dx, dy) = ((page_rect.min.x - target.min.x) / scale, (page_rect.min.y - target.min.y) / scale);
                let ids = app.selected.clone();
                let from = app.panel;
                let (moving, keep): (Vec<Item>, Vec<Item>) = app.doc.panels[from].items.drain(..).partition(|i| ids.contains(&i.id) && !i.locked);
                app.doc.panels[from].items = keep;
                for mut it in moving {
                    it.frame.x += dx;
                    it.frame.y += dy;
                    app.doc.panels[tg].items.push(it);
                }
                app.panel = tg;
                app.notify(format!("Moved to {}.", app.doc.panels[tg].name), &ctx);
            }
            app.end_drag();
        }
    }
    // Cursor: show what a press here would do.
    let cursor = match &app.drag {
        Some(Drag::Move { .. }) => Some(egui::CursorIcon::Grabbing),
        Some(Drag::Rotate { .. }) => Some(egui::CursorIcon::Grabbing),
        Some(Drag::Resize { handle, id, .. }) => app.item(*id).map(|it| resize_cursor(*handle, it.rotation)),
        Some(Drag::TableLine { id, vertical, .. }) => app.item(*id).map(|it| resize_cursor(if *vertical { 3 } else { 1 }, it.rotation)),
        Some(Drag::Marquee { .. }) => Some(egui::CursorIcon::Crosshair),
        Some(Drag::Warp { .. }) => Some(egui::CursorIcon::ResizeVertical),
        Some(Drag::Bulge { .. }) => Some(egui::CursorIcon::ResizeHorizontal),
        None => hover.and_then(|p| {
            if sel.len() == 1
                && let Some(h) = grab_handle(&view, &sel[0], p, app.phone)
            {
                if h == 8 {
                    app.hint = "Drag to turn it. Hold Alt for any angle.".into();
                    return Some(egui::CursorIcon::Alias);
                }
                app.hint = "Drag to resize. Hold Shift to keep its shape.".into();
                return Some(resize_cursor(h, sel[0].rotation));
            }
            if sel.len() == 1
                && let Some((vertical, _)) = table_line(&view, &sel[0], p, app.phone)
            {
                app.hint = if vertical { "Drag to make the columns wider or narrower." } else { "Drag to make the rows taller or shorter." }.into();
                return Some(resize_cursor(if vertical { 3 } else { 1 }, sel[0].rotation));
            }
            items.iter().rev().find(|i| hit(i, view.to_page(p))).filter(|i| !i.locked).map(|_| egui::CursorIcon::Grab)
        }),
    };
    if hover.is_some()
        && app.hint.is_empty()
        && let Some(h) = crate::table::hint(app)
    {
        app.hint = h.into();
    }
    let turning = matches!(app.drag, Some(Drag::Rotate { .. })) || cursor == Some(egui::CursorIcon::Alias);
    if app.eyedropper.is_some() && hover.is_some() {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        app.hint = "Click anything on the page to pick its color. Press Esc to stop.".into();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.eyedropper = None;
        }
    } else if turning && let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
        // A drawn "turn" cursor: a circular arrow.
        ctx.set_cursor_icon(egui::CursorIcon::None);
        let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("turn-cursor")));
        let pts: Vec<Pos2> = (0..=20).map(|i| {
            let a = (i as f32 / 20.0) * 1.6 * std::f32::consts::PI - 0.3;
            p + vec2(9.0 * a.cos(), 9.0 * a.sin())
        }).collect();
        let tip = pts[pts.len() - 1];
        fg.add(egui::Shape::line(pts.clone(), Stroke::new(4.0, Color32::WHITE)));
        fg.add(egui::Shape::line(pts, Stroke::new(2.0, Color32::BLACK)));
        fg.add(egui::Shape::convex_polygon(vec![tip + vec2(-5.0, -4.0), tip + vec2(5.0, -3.0), tip + vec2(0.0, 5.0)], Color32::BLACK, Stroke::new(1.0, Color32::WHITE)));
    } else if let Some(c) = cursor {
        ctx.set_cursor_icon(c);
    }
    if resp.clicked()
        && !pinching
        && ctx.data(|d| d.get_temp::<bool>(egui::Id::new("table-ready"))).unwrap_or(false)
        && let Some(p) = resp.interact_pointer_pos()
        && let Some(it) = items.iter().rev().find(|i| hit(i, view.to_page(p)))
        && app.selected == [it.id]
        && let Some(t) = it.table()
    {
        let (x, y) = in_table(it, view.to_page(p));
        app.edit_table_cell(it.id, t.cell_at(x, y, it.frame.w, it.frame.h));
    }
    if resp.double_clicked()
        && !pinching
        && let Some(p) = resp.interact_pointer_pos()
        && let Some(it) = items.iter().rev().find(|i| hit(i, view.to_page(p)))
    {
        match &it.content {
            Content::Text { text, .. } => {
                app.checkpoint();
                app.editing = Some((it.id, text.clone()));
                app.edit_sel = None;
            }
            Content::Headline { .. } => out = Some(Act::Headline),
            Content::Picture { .. } => out = Some(Act::Photo(0)),
            _ => {}
        }
    }
    if resp.hovered() {
        let (scroll, zoom_mod) = ctx.input(|i| (i.smooth_scroll_delta, i.modifiers.command));
        if zoom_mod && scroll.y.abs() > 0.0 {
            app.zoom = (app.zoom * (1.0 + scroll.y * 0.002)).clamp(0.05, 6.0);
        } else if scroll != Vec2::ZERO {
            app.pan += scroll;
        }
    }

    // Right-click menu for the item under the pointer.
    if !app.phone {
        resp.context_menu(|ui| item_menu(ui, app, &mut out));
    }

    // Inline text editor: shows the same fonts, sizes, colors and spans
    // the page will print, and remembers the selection so the toolbar can
    // style just the selected words.
    if let Some((id, mut text)) = app.editing.clone() {
        let cell = app.edit_cell.filter(|_| app.item(id).is_some_and(|i| i.table().is_some()));
        if let Some(it) = app.item(id).cloned()
            && let Some((look, runs)) = it.words(cell).map(|w| (w.1.clone(), w.2.clone()))
        {
            let mut r = Rect::from_min_size(view.to_screen(it.frame.x, it.frame.y), vec2(it.frame.w * scale, it.frame.h * scale));
            if let (Some(c), Some(t)) = (cell, it.table()) {
                let f = t.cell_frame(c, it.frame.w, it.frame.h);
                r = Rect::from_min_size(r.min + vec2(f.x, f.y) * scale, vec2(f.w, f.h) * scale);
                painter.rect_stroke(r, 0.0, Stroke::new(2.0, pal.selection), egui::StrokeKind::Middle);
                // The words start where they'll print: top, middle or bottom.
                let stroke = if it.stroke.is_clear() { 0.0 } else { it.stroke_pt };
                let spare = t.cells.get(c).map_or(0.0, |c| (f.h - crate::raster::cell_height(c, f.w, stroke, &app.fonts)).max(0.0)) * scale;
                r = r.shrink((crate::raster::cell_inset(stroke) * scale).min(r.width().min(r.height()) / 2.0));
                r.min.y += match look.valign {
                    VAlign::Top => 0.0,
                    VAlign::Middle => spare / 2.0,
                    VAlign::Bottom => spare,
                };
            }
            if app.phone && !app.pinching {
                keep_typing_in_sight(&ctx, app, (id, cell), r, area, look.size / 72.0 * scale);
            }
            // Tab goes to the next cell, Shift+Tab to the one before.
            let tab = cell.and_then(|_| {
                ctx.input_mut(|i| {
                    let back = i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
                    (back || i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)).then_some(back)
                })
            });
            let fams: Vec<egui::FontFamily> = [(false, false), (true, false), (false, true), (true, true)].iter().map(|(b, i)| app.fonts.ensure(&ctx, &look.family, *b, *i)).collect();
            if cell.is_none() {
                painter.rect_filled(r, 2.0, Color32::from_white_alpha(240));
            }
            // Fonts here are sized by their em, on the page by their full height.
            let to_pts = scale / 72.0 * crate::raster::em_share(&app.fonts.face_bytes(&look.family, false, false));
            let align = match look.align {
                Align::Center => egui::Align2::CENTER_TOP,
                Align::Right => egui::Align2::RIGHT_TOP,
                _ => egui::Align2::LEFT_TOP,
            };
            let look2 = look.clone();
            let mut layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                let s = buf.as_str();
                let chars: Vec<char> = s.chars().collect();
                let styles = char_styles(&look2, &runs, chars.len());
                // The letters `k..end`, the first ones starting `lead` further in.
                let job_of = |mut k: usize, end: usize, wrap: f32, lead: f32| {
                    let mut lead = lead;
                    let mut job = egui::text::LayoutJob::default();
                    job.wrap.max_width = wrap;
                    job.halign = match look2.align {
                        Align::Center => egui::Align::Center,
                        Align::Right => egui::Align::Max,
                        _ => egui::Align::Min,
                    };
                    let empty = k == end;
                    while k < end {
                        let st = styles[k];
                        let from = k;
                        while k < end && styles[k] == st {
                            k += 1;
                        }
                        let words: String = chars[from..k].iter().collect();
                        let fam = fams[(st.bold as usize) | ((st.italic as usize) << 1)].clone();
                        let c = Color32::from_rgba_unmultiplied(st.color.0, st.color.1, st.color.2, 255);
                        job.append(&words, std::mem::take(&mut lead), egui::TextFormat {
                            font_id: egui::FontId::new((st.size * to_pts).max(4.0), fam),
                            color: c,
                            underline: if st.underline { Stroke::new(1.0, c) } else { Stroke::NONE },
                            ..Default::default()
                        });
                    }
                    if empty {
                        job.append("", 0.0, egui::TextFormat { font_id: egui::FontId::new((look2.size * to_pts).max(4.0), fams[0].clone()), ..Default::default() });
                    }
                    job
                };
                let all = job_of(0, chars.len(), wrap, 0.0);
                if look2.paras.is_empty() {
                    return ui.fonts_mut(|f| f.layout_job(all));
                }
                // Each paragraph on its own, then put together.
                let mut at = 0;
                let parts: Vec<_> = chars
                    .split(|c| *c == '\n')
                    .enumerate()
                    .map(|(n, p)| {
                        let (room, lead) = crate::paragraph::typing_room(&look2.para(n), wrap, scale);
                        let job = job_of(at, at + p.len(), room, lead);
                        at += p.len() + 1;
                        ui.fonts_mut(|f| f.layout_job(job))
                    })
                    .collect();
                crate::paragraph::typing(all, &parts, &look2, wrap, scale, ui.ctx().pixels_per_point())
            };
            // The words sit where they'll print, a little in from the edge
            // (as in raster.rs).
            let plain = matches!(it.content, Content::Text { shape: None, .. });
            let edge = if plain { (0.06 * scale).max(it.stroke_pt / 72.0 * scale) + 2.0 / ctx.pixels_per_point() } else { 0.0 };
            let inside = r.shrink(edge.min(r.width().min(r.height()) / 4.0));
            let edit_id = egui::Id::new(("table-cell", id, cell));
            // What a phone's own keyboard changed, in the words or the cursor.
            let typing_key = format!("{id} {cell:?}");
            if app.phone
                && let Some((new, (a, b))) = crate::platform::keyboard_take(&typing_key)
            {
                text = new;
                let mut st = egui::text_edit::TextEditState::load(&ctx, edit_id).unwrap_or_default();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
                st.store(&ctx, edit_id);
            }
            let mut edit = egui::TextEdit::multiline(&mut text)
                .layouter(&mut layouter)
                .hint_text(if cell.is_some() { "" } else { "Type your text here" })
                .align(align)
                .frame(egui::Frame::NONE)
                .background_color(Color32::TRANSPARENT)
                .desired_width(inside.width());
            if cell.is_some() {
                edit = edit.margin(egui::Margin::ZERO).desired_rows(1).vertical_align(egui::Align::Min).lock_focus(true);
            }
            // a cursor as tall as the letters
            edit = edit.font(egui::FontId::new((look.size * to_pts).max(4.0), app.fonts.ensure(&ctx, &look.family, false, false)));
            // Take the keyboard in this very frame: phones only bring theirs
            // up in answer to a tap.
            edit = edit.id(edit_id);
            if ctx.memory(|m| m.focused().is_none()) {
                ctx.memory_mut(|m| m.request_focus(edit_id));
            }
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inside));
            let out_edit = edit.show(&mut child);
            let er = out_edit.response.response.clone();
            // Unless a number is being typed in the bars or a window.
            if !er.has_focus() && !er.lost_focus() && ctx.memory(|m| m.focused().is_none()) {
                er.request_focus();
            }
            // Using a button lets go of the highlighted words: put them back,
            // so the next button changes the same ones.
            if !er.has_focus()
                && let Some((a, b)) = app.edit_sel
            {
                let mut st = egui::text_edit::TextEditState::load(&ctx, edit_id).unwrap_or_default();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
                st.store(&ctx, edit_id);
            } else if let Some(cr) = out_edit.cursor_range {
                let (a, b) = (cr.primary.index.min(cr.secondary.index), cr.primary.index.max(cr.secondary.index));
                if app.phone && er.has_focus() {
                    crate::platform::keyboard_sync(&ctx, &typing_key, &text, (a.into(), b.into()));
                }
                if a != b {
                    app.edit_sel = Some((a.into(), b.into()));
                } else if er.has_focus() {
                    app.edit_sel = None;
                }
            }
            // Keep the item's text (and its spans) in step as you type.
            if let Some((t, look, runs)) = app.item_mut(id).and_then(|i| i.words_mut(cell))
                && *t != text
            {
                shift_runs(runs, t, &text);
                look.shift_paras(t, &text);
                *t = text.clone();
                app.dirty = true;
                // a row grows with its words
                app.fit_rows(id);
            }
            if let Some((_, t)) = app.editing.as_mut() {
                *t = text;
            }
            let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            // Only clicks on the page area end editing, so the toolbar (and
            // bars and menus floating over the page) can be used.
            let clicked_away = ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| area.contains(p) && !r.contains(p)) && resp.contains_pointer();
            if escape && cell.is_some() {
                // The table stays selected, so the cell can be dressed up;
                // Esc again lets go of it.
                ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            }
            if escape || clicked_away {
                app.commit_edit();
            } else if let Some(back) = tab {
                app.edit_next_cell(back);
            }
        } else {
            app.editing = None;
        }
    }
    if app.settings.modern
        && !app.phone
        && let Some(a) = modern_overlays(ui, app, area)
    {
        out = Some(a);
    }
    // last, so it sits above the floating cards
    let tools = if app.phone { None } else { selection_bar(ui, app, &view, area) };
    if let Some(a) = tools {
        out = Some(a);
    }
    pin_overlays(ui.ctx());
    out
}

/// Phone layout: zoom in until the words being typed can be read, and keep
/// them on screen when the keyboard comes up or they grow. Only when one of
/// those things changes, so the page can still be moved by hand.
fn keep_typing_in_sight(ctx: &egui::Context, app: &mut App, what: (u64, Option<usize>), r: Rect, area: Rect, letters: f32) {
    let key = egui::Id::new("typing-in-sight");
    let now = (what, area.height().round() as i32, r.height().round() as i32, (app.zoom * 1000.0) as i32);
    if ctx.data(|d| d.get_temp(key)) == Some(now) && app.type_view.is_some() {
        return;
    }
    if app.type_view.is_none() {
        app.type_view = Some((app.zoom, app.pan));
        if letters < 17.0 {
            app.zoom = (app.zoom * 17.0 / letters.max(1.0)).min(3.0);
            ctx.request_repaint();
            return; // placed on the next frame, at its new size
        }
    }
    ctx.data_mut(|d| d.insert_temp(key, now));
    let see = Rect::from_min_max(area.min + vec2(12.0, 12.0), area.max - vec2(12.0, 12.0));
    let place = |lo: f32, hi: f32, from: f32, to: f32| if hi - lo > to - from || lo < from { from - lo } else if hi > to { to - hi } else { 0.0 };
    app.pan += vec2(place(r.left(), r.right(), see.left(), see.right()), place(r.top(), r.bottom(), see.top(), see.bottom()));
    ctx.request_repaint();
}

/// A card floating over the page. It sits on the page's own layer level,
/// pinned just above the page, so windows and dialogs always cover it
/// instead of it drawing over their buttons.
fn overlay(name: &str) -> egui::Area {
    egui::Area::new(egui::Id::new(name)).order(egui::Order::Background)
}

/// Pins the overlays shown this frame just above the page.
fn pin_overlays(ctx: &egui::Context) {
    for name in ["on-this-page", "page-strip", "zoom-pill", "selection-bar"] {
        ctx.set_sublayer(egui::LayerId::background(), egui::LayerId::new(egui::Order::Background, egui::Id::new(name)));
    }
}

/// The Modern layout's floating cards on the canvas: what's on this page
/// (top right), the pages (bottom left) and zoom (bottom right).
fn modern_overlays(ui: &mut egui::Ui, app: &mut App, area: Rect) -> Option<Act> {
    use crate::icons::{self, Icon};
    use crate::widgets::{self as w, Face};
    let ctx = ui.ctx().clone();
    let pal = theme::palette(app.settings.look);
    let t = theme::tones(app.settings.look);
    let light = app.settings.look == theme::Look::Light;
    let card = egui::Frame::new().fill(pal.panel).stroke(Stroke::new(1.0, t.line)).corner_radius(20).shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if light { 30 } else { 110 }) });
    let mut out = None;

    // On this page: everything on it, top layer first; click to select.
    let folded_id = egui::Id::new("on-this-page-folded");
    let folded: bool = ctx.data(|d| d.get_temp(folded_id)).unwrap_or(false);
    overlay("on-this-page").pivot(egui::Align2::RIGHT_TOP).fixed_pos(area.right_top() + vec2(-16.0, 16.0)).show(&ctx, |ui| {
        card.inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(250.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("On this page").size(15.5).family(egui::FontFamily::Name(crate::fonts::UI_BOLD.into())));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 8.0, t.button);
                    }
                    icons::paint(ui.painter(), r.shrink(5.0), if folded { Icon::ChevronDown } else { Icon::Minus }, pal.muted);
                    if resp.on_hover_text(if folded { "Show the list" } else { "Fold the list away" }).clicked() {
                        ctx.data_mut(|d| d.insert_temp(folded_id, !folded));
                    }
                });
            });
            if folded {
                return;
            }
            ui.add_space(4.0);
            let items: Vec<(u64, &'static str, String, bool)> = app
                .page()
                .items
                .iter()
                .rev()
                .map(|it| {
                    let name = match &it.content {
                        Content::Text { text, .. } | Content::Headline { text, .. } => {
                            let words: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
                            if words.is_empty() { it.kind_name().to_string() } else { words }
                        }
                        Content::Shape { outline } => outline.label().to_string(),
                        _ => it.kind_name().to_string(),
                    };
                    (it.id, it.kind_name(), name, it.locked)
                })
                .collect();
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for (id, kind, name, locked) in items {
                    let on = app.selected.contains(&id);
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                    let fill = if on { pal.text } else if resp.hovered() { t.button } else { Color32::TRANSPARENT };
                    ui.painter().rect_filled(r, 12.0, fill);
                    let ink = if on { pal.panel } else { pal.text };
                    icons::paint(ui.painter(), Rect::from_center_size(r.left_center() + vec2(18.0, 0.0), vec2(18.0, 18.0)), crate::chrome::tool_icon(if kind == "Shape" { &name } else { kind }), ink);
                    let mut job = egui::text::LayoutJob::simple_singleline(name, egui::FontId::proportional(14.5), ink);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 80.0);
                    let g = ui.painter().layout_job(job);
                    ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, ink);
                    // lock: shown when locked, or on hover
                    let lock_r = Rect::from_center_size(r.right_center() - vec2(18.0, 0.0), vec2(24.0, 24.0));
                    let over_lock = resp.hover_pos().is_some_and(|p| lock_r.contains(p));
                    if locked || resp.hovered() {
                        icons::paint(ui.painter(), lock_r.shrink(3.0), if locked { Icon::Lock } else { Icon::Unlock }, if on { pal.panel } else if over_lock { pal.text } else { pal.muted });
                    }
                    let resp = resp.on_hover_text(if over_lock { if locked { "Unlock: let it be moved again" } else { "Lock: keep it from moving" } } else { "Select it" });
                    if resp.clicked() {
                        if over_lock {
                            app.checkpoint();
                            if let Some(it) = app.page_mut().items.iter_mut().find(|i| i.id == id) {
                                it.locked = !it.locked;
                            }
                            app.dirty = true;
                        } else {
                            app.selected = vec![id];
                        }
                    }
                }
            });
        });
    });

    // The pages, bottom left: click one to work on it, or add another.
    overlay("page-strip").pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(area.left_bottom() + vec2(16.0, -16.0)).show(&ctx, |ui| {
        card.inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let aspect = (app.doc.height / app.doc.width.max(0.1)).clamp(0.4, 2.5);
                let size = if aspect >= 1.0 { vec2(40.0, 40.0 * aspect) } else { vec2(54.0, 54.0 * aspect) };
                for (i, panel) in app.doc.panels.iter().enumerate() {
                    let on = i == app.panel;
                    let (r, resp) = ui.allocate_exact_size(size + vec2(0.0, 20.0), Sense::click());
                    let page = Rect::from_min_size(r.min, size);
                    ui.painter().rect_filled(page, 6.0, crate::colors::c32(panel.background));
                    if let Some(g) = &panel.blend {
                        crate::gradient::paint(ui.painter(), page.shrink(1.0), g);
                    }
                    ui.painter().rect_stroke(page, 6.0, Stroke::new(if on { 2.5 } else { 1.0 }, if on { pal.text } else { t.edge }), egui::StrokeKind::Inside);
                    let font = if on { egui::FontId::new(13.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())) } else { egui::FontId::proportional(13.0) };
                    ui.painter().text(r.center_bottom(), egui::Align2::CENTER_BOTTOM, format!("{}", i + 1), font, pal.text);
                    if resp.on_hover_text(panel.name.clone()).clicked() {
                        out = Some(Act::Panel(i));
                    }
                }
                let (r, resp) = ui.allocate_exact_size(size + vec2(0.0, 20.0), Sense::click());
                let page = Rect::from_min_size(r.min, size);
                if resp.hovered() {
                    ui.painter().rect_filled(page, 6.0, t.button);
                }
                ui.painter().add(egui::Shape::dashed_line(&[page.left_top(), page.right_top(), page.right_bottom(), page.left_bottom(), page.left_top()], Stroke::new(1.0, t.edge), 4.0, 3.0));
                icons::paint(ui.painter(), Rect::from_center_size(page.center(), vec2(18.0, 18.0)), Icon::Plus, pal.muted);
                ui.painter().text(r.center_bottom(), egui::Align2::CENTER_BOTTOM, "Add", egui::FontId::proportional(13.0), pal.muted);
                if resp.on_hover_text("Add a page").clicked() {
                    out = Some(Act::AddPanel);
                }
            });
        });
    });

    // Zoom, bottom right.
    overlay("zoom-pill").pivot(egui::Align2::RIGHT_BOTTOM).fixed_pos(area.right_bottom() + vec2(-16.0, -16.0)).show(&ctx, |ui| {
        card.corner_radius(24).inner_margin(egui::Margin::same(5)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if w::toggle(ui, Face::Icon(Icon::Minus), false, "Zoom out (Ctrl+−)").clicked() {
                    out = Some(Act::ZoomOut);
                }
                let (r, _) = ui.allocate_exact_size(vec2(56.0, 30.0), Sense::hover());
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{:.0}%", app.zoom * 100.0), egui::FontId::new(14.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.text);
                if w::toggle(ui, Face::Icon(Icon::Plus), false, "Zoom in (Ctrl++)").clicked() {
                    out = Some(Act::ZoomIn);
                }
                w::pill_group(ui, |ui| {
                    if w::toggle(ui, Face::Words("Fit"), false, "Fit the page in the window").clicked() {
                        out = Some(Act::Fit);
                    }
                });
            });
        });
    });
    out
}

/// A small dark bar just above what's selected, with the likely next
/// steps: edit it, effects, duplicate, and "…" for everything else.
fn selection_bar(ui: &mut egui::Ui, app: &mut App, view: &View, area: Rect) -> Option<Act> {
    let ctx = ui.ctx().clone();
    // Hidden while something on the page is being dragged, but not while a
    // button on the bar itself is held down: hiding it then would swallow
    // the click.
    if app.selected.is_empty() || app.editing.is_some() || app.drag.is_some() || app.guide_drag.is_some() {
        return None;
    }
    let mut span: Option<Rect> = None;
    for it in app.page().items.iter().filter(|i| app.selected.contains(&i.id)) {
        let f = &it.frame;
        let r = Rect::from_two_pos(view.to_screen(f.x, f.y), view.to_screen(f.x + f.w, f.y + f.h));
        span = Some(span.map_or(r, |s| s.union(r)));
    }
    let span = span?;
    let first = app.first_selected().cloned()?;
    let pal = theme::palette(app.settings.look);
    let light = app.settings.look == theme::Look::Light;
    let (fill, ink) = if light { (pal.text, pal.panel) } else { (theme::tones(app.settings.look).button, pal.text) };
    let mut out = None;
    let modern = app.settings.modern;
    // centered above the selection and its turn handle (below it if there's
    // no room), kept on the canvas
    // Modern's bar is wider, and keeps clear of the "On this page" card
    let modern_card = app.settings.modern && !ctx.data(|d| d.get_temp::<bool>(egui::Id::new("on-this-page-folded"))).unwrap_or(false);
    let half = if app.settings.modern { 280.0 } else { 190.0 };
    let right = if modern_card { area.right() - 290.0 } else { area.right() };
    let x = span.center().x.clamp(area.left() + half, (right - half).max(area.left() + half));
    let below = (pos2(x, (span.bottom() + 16.0).min(area.bottom() - 50.0)), egui::Align2::CENTER_TOP);
    let (mut at, mut pivot) = if span.top() - 50.0 - 44.0 > area.top() + 26.0 { (pos2(x, span.top() - 44.0), egui::Align2::CENTER_BOTTOM) } else { below };
    // If it would cover the "On this page" card (the window is narrow), go
    // below the selection instead. Sizes are from the last frame.
    if modern_card {
        let (card, size) = ctx.memory(|m| (m.area_rect(egui::Id::new("on-this-page")), m.area_rect(egui::Id::new("selection-bar")).map(|r| r.size())));
        if let (Some(card), Some(size)) = (card, size) {
            let guess = pivot.anchor_size(at, size);
            if guess.intersects(card) {
                (at, pivot) = below;
            }
        }
    }
    if modern {
        // The Modern layout's formatting lives here: a white bar with the
        // controls that fit what's selected.
        let t = theme::tones(app.settings.look);
        overlay("selection-bar").pivot(pivot).fixed_pos(at).show(&ctx, |ui| {
            egui::Frame::new().fill(pal.panel).stroke(Stroke::new(1.0, t.line)).corner_radius(24).inner_margin(egui::Margin::symmetric(8, 6)).shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if light { 40 } else { 110 }) }).show(ui, |ui| {
                ui.horizontal(|ui| bar_controls(ui, app, &first, &mut out));
            });
        });
        return out;
    }
    overlay("selection-bar").pivot(pivot).fixed_pos(at).show(&ctx, |ui| {
        egui::Frame::new().fill(fill).corner_radius(20).inner_margin(egui::Margin::symmetric(6, 4)).shadow(egui::epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(50) }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let button = |ui: &mut egui::Ui, words: &str, tip: &str| {
                    let g = ui.painter().layout_no_wrap(words.to_string(), egui::FontId::new(14.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), ink);
                    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 26.0, 32.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 16.0, theme::mix(fill, ink, 0.16));
                    }
                    ui.painter().galley(r.center() - g.size() / 2.0, g, ink);
                    crate::widgets::named(&resp, egui::WidgetType::Button, None, if words == "•••" { "More" } else { words });
                    resp.on_hover_text(tip)
                };
                match &first.content {
                    Content::Text { text, .. } if app.selected.len() == 1 => {
                        if button(ui, "Edit text", "Type in this box (or double-click it)").clicked() {
                            app.checkpoint();
                            app.editing = Some((first.id, text.clone()));
                            app.edit_sel = None;
                        }
                    }
                    Content::Table(_) if app.selected.len() == 1 => {
                        let b = button(ui, "Table", "Rows, columns, merging, lines and looks");
                        egui::Popup::from_toggle_button_response(&b).show(|ui| crate::table::menu(ui, app, &mut out));
                    }
                    Content::Headline { .. } if app.selected.len() == 1 => {
                        if button(ui, "Edit headline", "Change the words and the headline's look").clicked() {
                            out = Some(Act::Headline);
                        }
                    }
                    Content::Picture { .. } if app.selected.len() == 1 => {
                        if button(ui, "Edit photo", "Crop, color, brightness, cut-outs").clicked() {
                            out = Some(Act::Photo(0));
                        }
                        if button(ui, "Replace", "Swap in another picture, keeping its place and size").clicked() {
                            out = Some(Act::ReplacePicture);
                        }
                    }
                    _ => {}
                }
                let fx = button(ui, "Effects", "Shadow, glow, frames and gradients");
                egui::Popup::from_toggle_button_response(&fx).show(|ui| {
                    for (l, a) in [("Drop Shadow...", Act::Shadow), ("Glow...", Act::Glow), ("Frame...", Act::Frame), ("Gradient...", Act::Gradient)] {
                        if ui.add_enabled(app.enabled(&a), egui::Button::new(l).frame(false)).clicked() {
                            out = Some(a);
                            ui.close();
                        }
                    }
                });
                // Text boxes get their paragraph settings here; Duplicate is
                // under "•••" (and Ctrl+D).
                if matches!(first.content, Content::Text { .. }) && app.selected.len() == 1 {
                    if button(ui, "Paragraph", "Line spacing, space between paragraphs, and indents").clicked() {
                        out = Some(Act::Paragraph);
                    }
                } else if button(ui, "Duplicate", "Make a copy beside it (Ctrl+D)").clicked() {
                    out = Some(Act::Duplicate);
                }
                let more = button(ui, "•••", "More: arrange, flip, layers, lock…");
                egui::Popup::from_toggle_button_response(&more).show(|ui| item_menu(ui, app, &mut out));
            });
        });
    });
    out
}

/// The white bar's controls, to suit what's selected.
fn bar_controls(ui: &mut egui::Ui, app: &mut App, first: &Item, out: &mut Option<Act>) {
    ui.spacing_mut().item_spacing.x = 6.0;
    use crate::widgets::{self as w, Face};
    let one = app.selected.len() == 1;
    match (&first.content, one) {
        (Content::Text { .. } | Content::Headline { .. } | Content::Table(_), true) => {
            let look = app.shown_look().unwrap_or_default();
            crate::chrome::font_picker(ui, app, &look.family, 160.0);
            crate::chrome::size_box(ui, app, look.size);
            if w::toggle(ui, Face::Text(RichText::new("B").bold()), look.bold, "Bold (Ctrl+B)").clicked() {
                *out = Some(Act::Bold);
            }
            if w::toggle(ui, Face::Text(RichText::new("I").italics()), look.italic, "Italic (Ctrl+I)").clicked() {
                *out = Some(Act::Italic);
            }
            if w::toggle(ui, Face::Text(RichText::new("U").underline()), look.underline, "Underline (Ctrl+U)").clicked() {
                *out = Some(Act::Underline);
            }
            if app.enabled(&Act::Paragraph) {
                crate::paragraph::button(ui, app, true, out);
            }
            crate::chrome::color_button(ui, app, crate::chrome::Ink::Text);
            if matches!(first.content, Content::Headline { .. }) && ui.button("Edit headline").clicked() {
                *out = Some(Act::Headline);
            }
            if first.table().is_some() {
                crate::chrome::color_button(ui, app, crate::chrome::Ink::Fill);
                let b = ui.button("Table").on_hover_text("Rows, columns, merging, lines and looks");
                egui::Popup::from_toggle_button_response(&b).show(|ui| crate::table::menu(ui, app, out));
            }
        }
        (Content::Picture { .. }, true) => {
            if ui.button("Edit photo").on_hover_text("Crop, color, brightness, cut-outs").clicked() {
                *out = Some(Act::Photo(0));
            }
            if ui.button("Replace").on_hover_text("Swap in another picture, keeping its place and size").clicked() {
                *out = Some(Act::ReplacePicture);
            }
            crate::chrome::tint_button(ui, app);
        }
        _ => {
            crate::chrome::color_button(ui, app, crate::chrome::Ink::Fill);
            crate::chrome::color_button(ui, app, crate::chrome::Ink::Line);
            crate::chrome::line_button(ui, app);
            crate::chrome::tint_button(ui, app);
        }
    }
    let fx = ui.button("Effects").on_hover_text("Shadow, glow, frames and gradients");
    egui::Popup::from_toggle_button_response(&fx).show(|ui| {
        for (l, a) in [("Drop Shadow...", Act::Shadow), ("Glow...", Act::Glow), ("Frame...", Act::Frame), ("Gradient...", Act::Gradient)] {
            if ui.add_enabled(app.enabled(&a), egui::Button::new(l).frame(false)).clicked() {
                *out = Some(a);
                ui.close();
            }
        }
    });
    let more = w::round_text_button(ui, "•••").on_hover_text("More: copy, duplicate, arrange, flip, layers, lock…");
    egui::Popup::from_toggle_button_response(&more).show(|ui| item_menu(ui, app, out));
}

/// Resize cursor for a handle (0 = top-left, clockwise), allowing for turn.
fn resize_cursor(handle: usize, rotation: f32) -> egui::CursorIcon {
    let steps = ((rotation / 45.0).round() as i32).rem_euclid(8) as usize;
    match (handle + steps) % 4 {
        0 => egui::CursorIcon::ResizeNwSe,
        1 => egui::CursorIcon::ResizeVertical,
        2 => egui::CursorIcon::ResizeNeSw,
        _ => egui::CursorIcon::ResizeHorizontal,
    }
}

fn rotate_knob(view: &View, it: &Item) -> Pos2 {
    let c = it.frame.center();
    let above = 34.0 / view.scale;
    let (x, y) = rot((c.0, it.frame.y - above), c, it.rotation);
    view.to_screen(x, y)
}

/// Which handle (0..8, or 8 for the turn knob) is under the pointer.
fn grab_handle(view: &View, it: &Item, p: Pos2, touch: bool) -> Option<usize> {
    if it.locked {
        return None;
    }
    // A fingertip needs more room, but inside a small item it must still be
    // possible to take hold of the item itself.
    let mut grab = if touch { GRAB_TOUCH } else { GRAB };
    if rotate_knob(view, it).distance(p) < grab + 2.0 {
        return Some(8);
    }
    if touch && hit(it, view.to_page(p)) {
        grab = grab.min((it.frame.w.min(it.frame.h) * view.scale * 0.3).max(9.0));
    }
    let c = it.frame.center();
    // the nearest one, as neighbors can both be in reach
    let near = handles(it.frame).map(|h| {
        let (x, y) = rot(h, c, it.rotation);
        view.to_screen(x, y).distance(p)
    });
    (0..8).filter(|k| near[*k] < grab).min_by(|a, b| near[*a].total_cmp(&near[*b]))
}

/// The round handle on a headline's right side that sets its bulge.
fn bulge_handle(view: &View, it: &Item) -> Option<Pos2> {
    let Content::Headline { bulge, .. } = &it.content else { return None };
    if it.locked {
        return None;
    }
    let c = it.frame.center();
    let (x, y) = rot((it.frame.x + it.frame.w + 0.25 * view_inches(view, 18.0) + bulge * 0.1, c.1), c, it.rotation);
    Some(view.to_screen(x, y))
}

fn view_inches(view: &View, points: f32) -> f32 {
    points / view.scale
}

/// The diamond that bends an arched, wavy or bulging headline.
fn warp_handle(view: &View, it: &Item) -> Option<Pos2> {
    let Content::Headline { warp, bend, .. } = &it.content else { return None };
    if *warp == Warp::Straight || it.locked {
        return None;
    }
    let c = it.frame.center();
    let (x, y) = rot((c.0, it.frame.y + it.frame.h * (0.5 - 0.11 * bend)), c, it.rotation);
    Some(view.to_screen(x, y))
}

fn press(app: &mut App, view: &View, p: Pos2, items: &[Item], secondary: bool, ctx: &egui::Context) {
    // When a second finger lands, browsers say the first pressed again.
    if app.phone && app.drag.is_some() {
        return;
    }
    app.before_touch = app.selected.clone();
    app.guide_sel = None;
    if app.editing.is_some() {
        app.commit_edit();
    }
    let at = view.to_page(p);
    if let Some(mode) = app.eyedropper.take() {
        let ppi = 60.0;
        if let Some(pm) = crate::raster::render_panel(&app.doc, app.panel, &app.fonts, &app.pics, ppi) {
            let (x, y) = ((at.0 * ppi) as i64, (at.1 * ppi) as i64);
            if x >= 0 && y >= 0 && (x as u32) < pm.width() && (y as u32) < pm.height() {
                let i = (y as usize * pm.width() as usize + x as usize) * 4;
                let d = pm.data();
                let c = Rgba(d[i], d[i + 1], d[i + 2], 255);
                app.settings.remember_color(c);
                match mode {
                    0 => crate::chrome::apply_color(app, crate::chrome::Ink::Fill, c),
                    1 => crate::chrome::apply_color(app, crate::chrome::Ink::Line, c),
                    2 => crate::chrome::apply_color(app, crate::chrome::Ink::Text, c),
                    _ => {}
                }
                app.notify(format!("Picked {}. It's in Recently Used.", crate::colors::hex(c)), ctx);
            }
        }
        return;
    }
    if !secondary && app.selected.len() == 1 {
        let id = app.selected[0];
        if let Some(it) = items.iter().find(|i| i.id == id)
            && let Some(b) = bulge_handle(view, it)
            && b.distance(p) < if app.phone { 18.0 } else { GRAB }
            && let Content::Headline { bulge, .. } = &it.content
        {
            app.drag_snapshot = Some(app.doc.clone());
            app.drag = Some(Drag::Bulge { id, start: *bulge, origin: at });
            return;
        }
        if let Some(it) = items.iter().find(|i| i.id == id)
            && let Some(w) = warp_handle(view, it)
            && w.distance(p) < if app.phone { 18.0 } else { GRAB }
            && let Content::Headline { bend, .. } = &it.content
        {
            app.drag_snapshot = Some(app.doc.clone());
            app.drag = Some(Drag::Warp { id, start: *bend, origin: at });
            return;
        }
    }
    let additive = ctx.input(|i| i.modifiers.shift || i.modifiers.command);
    if !secondary && app.selected.len() == 1 {
        let id = app.selected[0];
        if let Some(it) = items.iter().find(|i| i.id == id)
            && let Some(h) = grab_handle(view, it, p, app.phone)
        {
            app.drag_snapshot = Some(app.doc.clone());
            app.drag = Some(if h == 8 { Drag::Rotate { id, start: it.rotation } } else { Drag::Resize { id, handle: h, start: it.frame } });
            return;
        }
        if let Some(it) = items.iter().find(|i| i.id == id)
            && let Some(t) = it.table()
        {
            if let Some((vertical, line)) = table_line(view, it, p, app.phone).filter(|_| !additive) {
                app.drag_snapshot = Some(app.doc.clone());
                app.drag = Some(Drag::TableLine { id, vertical, line, start: Box::new(t.clone()), origin: in_table(it, at) });
                return;
            }
            // Shift+click: every cell from the one chosen to this one.
            if additive && hit(it, at) {
                let (x, y) = in_table(it, at);
                let to = t.cell_at(x, y, it.frame.w, it.frame.h);
                let from = app.cell_pick.filter(|c| c.item == id).map_or(to, |c| c.from);
                app.cell_pick = Some(crate::table::Pick { item: id, from, to });
                return;
            }
        }
    }
    match items.iter().rev().find(|i| hit(i, at)) {
        Some(it) => {
            if additive && !secondary {
                if let Some(pos) = app.selected.iter().position(|s| *s == it.id) {
                    app.selected.remove(pos);
                } else {
                    app.selected.push(it.id);
                }
            } else if !app.selected.contains(&it.id) {
                app.selected = vec![it.id];
                app.cell_pick = None;
            }
            // Right-click in a table: the menu is about the cell under it.
            if secondary && let Some(t) = it.table() {
                let (x, y) = in_table(it, at);
                let c = t.cell_at(x, y, it.frame.w, it.frame.h);
                if !app.chosen_block().is_some_and(|b| t.in_block(b).contains(&c)) {
                    app.cell_pick = Some(crate::table::Pick { item: it.id, from: c, to: c });
                }
            }
            if !secondary && !it.locked {
                app.begin_move(at);
            }
        }
        None => {
            app.cell_pick = None;
            if !secondary {
                app.selected.clear();
                app.drag = Some(Drag::Marquee { origin: at });
            } else {
                app.selected.clear();
            }
        }
    }
}

/// Lines things can snap to: page edges and middle, printable margin and the
/// edges and middles of other items. (vertical?, position)
fn snap_targets(app: &App, skip: &[u64]) -> Vec<(bool, f32)> {
    let (w, h) = (app.doc.width, app.doc.height);
    let m = app.settings.printable_margin;
    let mut t = vec![(true, 0.0), (true, w / 2.0), (true, w), (false, 0.0), (false, h / 2.0), (false, h)];
    if app.settings.show_printable && m > 0.0 {
        t.extend([(true, m), (true, w - m), (false, m), (false, h - m)]);
    }
    if app.settings.show_guides {
        t.extend(app.page().guides.iter().map(|g| (g.vertical, g.at)));
    }
    for it in app.page().items.iter().filter(|i| !skip.contains(&i.id)) {
        let f = it.frame;
        t.extend([(true, f.x), (true, f.x + f.w / 2.0), (true, f.x + f.w), (false, f.y), (false, f.y + f.h / 2.0), (false, f.y + f.h)]);
    }
    t
}

/// Best pull for a set of edges along one axis: (shift, guide position).
fn pull(edges: &[f32], targets: &[(bool, f32)], vertical: bool, reach: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for e in edges {
        for (v, t) in targets {
            if *v != vertical {
                continue;
            }
            let d = t - e;
            if d.abs() <= reach && best.is_none_or(|(b, _)| d.abs() < b.abs()) {
                best = Some((d, *t));
            }
        }
    }
    best
}

fn drag_to(app: &mut App, view: &View, p: Pos2, ctx: &egui::Context) {
    let at = view.to_page(p);
    let free = ctx.input(|i| i.modifiers.alt);
    let reach = if free { 0.0 } else { app.settings.snap_strength / view.scale };
    let grid = app.settings.snap_grid && !free;
    let snap8 = |v: f32| if grid { (v * 16.0).round() / 16.0 } else { v };
    app.guides.clear();
    match app.drag.as_ref() {
        Some(Drag::Move { start, origin }) => {
            let (mut dx, mut dy) = (snap8(at.0 - origin.0), snap8(at.1 - origin.1));
            let start = start.clone();
            if reach > 0.0 && !start.is_empty() {
                let ids: Vec<u64> = start.iter().map(|(id, _)| *id).collect();
                let x0 = start.iter().map(|(_, f)| f.x).fold(f32::MAX, f32::min) + dx;
                let y0 = start.iter().map(|(_, f)| f.y).fold(f32::MAX, f32::min) + dy;
                let x1 = start.iter().map(|(_, f)| f.x + f.w).fold(f32::MIN, f32::max) + dx;
                let y1 = start.iter().map(|(_, f)| f.y + f.h).fold(f32::MIN, f32::max) + dy;
                let targets = snap_targets(app, &ids);
                if let Some((d, g)) = pull(&[x0, (x0 + x1) / 2.0, x1], &targets, true, reach) {
                    dx += d;
                    app.guides.push((true, g));
                }
                if let Some((d, g)) = pull(&[y0, (y0 + y1) / 2.0, y1], &targets, false, reach) {
                    dy += d;
                    app.guides.push((false, g));
                }
            }
            for (id, f) in start {
                if let Some(it) = app.item_mut(id) {
                    it.frame.x = f.x + dx;
                    it.frame.y = f.y + dy;
                }
            }
        }
        Some(Drag::Resize { id, handle, start }) => {
            let (id, handle, start) = (*id, *handle, *start);
            let keep_shape = ctx.input(|i| i.modifiers.shift);
            let targets = if reach > 0.0 { snap_targets(app, &[id]) } else { Vec::new() };
            let mut guides = Vec::new();
            if let Some(it) = app.item_mut(id) {
                let c = start.center();
                // Work in the item's own (unturned) frame.
                let (mut lx, mut ly) = rot(at, c, -it.rotation);
                if it.rotation.abs() < 0.01 {
                    if let Some((d, g)) = pull(&[lx], &targets, true, reach) {
                        lx += d;
                        guides.push((true, g));
                    }
                    if let Some((d, g)) = pull(&[ly], &targets, false, reach) {
                        ly += d;
                        guides.push((false, g));
                    }
                }
                let (mut x0, mut y0, mut x1, mut y1) = (start.x, start.y, start.x + start.w, start.y + start.h);
                let min = 0.1;
                match handle {
                    0 => (x0, y0) = (lx.min(x1 - min), ly.min(y1 - min)),
                    1 => y0 = ly.min(y1 - min),
                    2 => (x1, y0) = (lx.max(x0 + min), ly.min(y1 - min)),
                    3 => x1 = lx.max(x0 + min),
                    4 => (x1, y1) = (lx.max(x0 + min), ly.max(y0 + min)),
                    5 => y1 = ly.max(y0 + min),
                    6 => (x0, y1) = (lx.min(x1 - min), ly.max(y0 + min)),
                    _ => x0 = lx.min(x1 - min),
                }
                let is_line = matches!(it.content, Content::Line);
                if is_line {
                    // A line only gets longer or shorter; its angle comes from turning it.
                    (y0, y1) = (start.y, start.y + start.h);
                }
                let keeps = matches!(it.content, Content::Picture { .. } | Content::Group { .. });
                if (keep_shape ^ keeps) && [0, 2, 4, 6].contains(&handle) && !is_line {
                    let aspect = start.w / start.h.max(0.001);
                    let w = x1 - x0;
                    let h = w / aspect;
                    if handle == 0 || handle == 2 {
                        y0 = y1 - h;
                    } else {
                        y1 = y0 + h;
                    }
                }
                it.frame = Frame::new(snap8(x0), snap8(y0), (snap8(x1) - snap8(x0)).max(min), (snap8(y1) - snap8(y0)).max(if is_line { 0.0 } else { min }));
            }
            app.guides = guides;
        }
        Some(Drag::TableLine { id, vertical, line, start, origin }) => {
            let (id, vertical, line, origin, mut table) = (*id, *vertical, *line, *origin, start.clone());
            if let Some(it) = app.item_mut(id) {
                let now = in_table(it, at);
                let (d, size) = if vertical { (now.0 - origin.0, it.frame.w) } else { (now.1 - origin.1, it.frame.h) };
                table.move_line(vertical, line, d, size);
                it.content = Content::Table(table);
            }
        }
        Some(Drag::Rotate { id, .. }) => {
            let id = *id;
            if let Some(it) = app.item_mut(id) {
                let c = it.frame.center();
                let mut deg = (at.1 - c.1).atan2(at.0 - c.0).to_degrees() + 90.0;
                if !free {
                    // Gentle pull to every 15 degrees.
                    let near = (deg / 15.0).round() * 15.0;
                    if (deg - near).abs() < 4.0 {
                        deg = near;
                    }
                }
                it.rotation = deg.rem_euclid(360.0);
            }
        }
        Some(Drag::Bulge { id, start, origin }) => {
            let (id, start, origin) = (*id, *start, *origin);
            if let Some(it) = app.item_mut(id) {
                let w = it.frame.w.max(0.1);
                if let Content::Headline { bulge, .. } = &mut it.content {
                    *bulge = (start + (at.0 - origin.0) / w * 4.0).clamp(-2.0, 2.0);
                }
            }
        }
        Some(Drag::Warp { id, start, origin }) => {
            let (id, start, origin) = (*id, *start, *origin);
            if let Some(it) = app.item_mut(id) {
                let h = it.frame.h.max(0.1);
                if let Content::Headline { bend, .. } = &mut it.content {
                    *bend = (start - (at.1 - origin.1) / (h * 0.11)).clamp(-4.0, 4.0);
                }
            }
        }
        _ => {}
    }
}

/// How many marks per inch the rulers can show at this size (16 = every
/// 1/16 inch), keeping marks at least a few points apart.
fn ruler_divisions(scale: f32) -> f32 {
    [16.0, 8.0, 4.0, 2.0, 1.0].into_iter().find(|d| scale / d >= 5.0).unwrap_or(1.0)
}

/// The rulers' thickness: wide enough for a finger in the touch layout.
fn ruler_width(app: &App) -> f32 {
    if app.phone { 32.0 } else { RULER }
}

/// Mark length for a position given in 1/16 inch steps.
fn mark_len(sixteenths: i64, wide: f32) -> f32 {
    let r = sixteenths.rem_euclid(16);
    wide
        * if r == 0 {
            0.62
        } else if r % 8 == 0 {
            0.46
        } else if r % 4 == 0 {
            0.34
        } else if r % 2 == 0 {
            0.25
        } else {
            0.16
        }
}

fn rulers(ui: &egui::Ui, full: Rect, view: &View, app: &App, pal: &theme::Palette, page: Rect, pointer: Option<Pos2>) {
    let painter = ui.painter_at(full);
    let wide = ruler_width(app);
    let top = Rect::from_min_max(full.min + vec2(wide, 0.0), pos2(full.max.x, full.min.y + wide));
    let left = Rect::from_min_max(full.min + vec2(0.0, wide), pos2(full.min.x + wide, full.max.y));
    painter.rect_filled(top, 0.0, pal.ruler);
    painter.rect_filled(left, 0.0, pal.ruler);
    painter.rect_filled(Rect::from_min_size(full.min, vec2(wide, wide)), 0.0, pal.ruler);
    // The page's own stretch of each ruler is lighter, as on paper.
    let band = pal.ruler_text.gamma_multiply(0.07);
    painter.rect_filled(Rect::from_min_max(pos2(page.left().max(top.left()), top.top()), pos2(page.right().min(top.right()), top.bottom())), 0.0, band);
    painter.rect_filled(Rect::from_min_max(pos2(left.left(), page.top().max(left.top())), pos2(left.right(), page.bottom().min(left.bottom()))), 0.0, band);
    let ink = Stroke::new(1.0, pal.ruler_text.gamma_multiply(0.7));
    let scale = view.scale;
    let div = ruler_divisions(scale);
    let per = (16.0 / div) as i64; // sixteenths between marks
    // Number every inch, or every few when zoomed far out.
    let every = [1i64, 2, 5, 10, 20, 50].into_iter().find(|e| scale * *e as f32 >= 26.0).unwrap_or(100);
    let font = egui::FontId::proportional(11.5);
    let along = |vertical: bool| {
        let (lo, hi, o) = if vertical { (left.top(), left.bottom(), view.origin.y) } else { (top.left(), top.right(), view.origin.x) };
        let first = (((lo - o) / scale) * 16.0).floor() as i64;
        let last = (((hi - o) / scale) * 16.0).ceil() as i64;
        let mut k = first - first.rem_euclid(per);
        while k <= last {
            let v = o + k as f32 / 16.0 * scale;
            let whole = k.rem_euclid(16) == 0;
            let inch = k.div_euclid(16);
            // Far out, only the numbered inches get marks.
            let show = div > 1.0 || scale >= 5.0 || (whole && inch % every == 0);
            if v >= lo && show {
                let len = mark_len(k, wide);
                if vertical {
                    painter.line_segment([pos2(left.right(), v), pos2(left.right() - len, v)], ink);
                } else {
                    painter.line_segment([pos2(v, top.bottom()), pos2(v, top.bottom() - len)], ink);
                }
                if whole && inch % every == 0 {
                    if vertical {
                        painter.text(pos2(left.left() + 2.0, v + 2.0), egui::Align2::LEFT_TOP, format!("{inch}"), font.clone(), pal.ruler_text);
                    } else {
                        painter.text(pos2(v + 3.0, top.top() + 1.0), egui::Align2::LEFT_TOP, format!("{inch}"), font.clone(), pal.ruler_text);
                    }
                }
            }
            k += per;
        }
    };
    along(false);
    along(true);
    // Where the selected things sit, marked along each ruler in the accent.
    let mut span: Option<(f32, f32, f32, f32)> = None;
    for it in app.page().items.iter().filter(|i| app.selected.contains(&i.id)) {
        let f = &it.frame;
        let (a, b) = (view.to_screen(f.x, f.y), view.to_screen(f.x + f.w, f.y + f.h));
        let (x0, x1, y0, y1) = (a.x.min(b.x), a.x.max(b.x), a.y.min(b.y), a.y.max(b.y));
        span = Some(match span {
            Some((l, r, t, bm)) => (l.min(x0), r.max(x1), t.min(y0), bm.max(y1)),
            None => (x0, x1, y0, y1),
        });
    }
    if let Some((l, r, t, b)) = span {
        let mark = pal.accent;
        let (l, r) = (l.max(top.left()), r.min(top.right()));
        if r > l {
            painter.rect_filled(Rect::from_min_max(pos2(l, top.bottom() - 3.0), pos2(r, top.bottom())), 1.5, mark);
        }
        let (t, b) = (t.max(left.top()), b.min(left.bottom()));
        if b > t {
            painter.rect_filled(Rect::from_min_max(pos2(left.right() - 3.0, t), pos2(left.right(), b)), 1.5, mark);
        }
    }
    if let Some(p) = pointer {
        painter.line_segment([pos2(p.x, top.top()), pos2(p.x, top.bottom())], Stroke::new(1.0, pal.accent));
        painter.line_segment([pos2(left.left(), p.y), pos2(left.right(), p.y)], Stroke::new(1.0, pal.accent));
    }
}

/// Guideline markers on the rulers: click a ruler to add one; drag a
/// marker along the ruler to move it (1/16-inch steps); drag it off the
/// ruler, click its ×, or select it and press Delete to remove it.
fn guide_rulers(ui: &mut egui::Ui, app: &mut App, full: Rect, view: &View, pal: &theme::Palette) -> Option<Act> {
    let mut out = None;
    let ctx = ui.ctx().clone();
    let touch = app.phone;
    let wide = ruler_width(app);
    let top = Rect::from_min_max(full.min + vec2(wide, 0.0), pos2(full.max.x, full.min.y + wide));
    let left = Rect::from_min_max(full.min + vec2(0.0, wide), pos2(full.min.x + wide, full.max.y));
    let pg = app.panel;
    let (pw, ph) = (app.doc.width, app.doc.height);
    let painter = ui.painter_at(full);
    let hover = ctx.input(|i| i.pointer.hover_pos());
    let along = |vertical: bool, p: Pos2| {
        let (x, y) = view.to_page(p);
        sixteenth(if vertical { x } else { y }).clamp(-1.0, if vertical { pw } else { ph } + 1.0)
    };

    // An empty part of a ruler: click (or press and slide) to place one.
    for (vertical, strip) in [(true, top), (false, left)] {
        let r = ui.interact(strip, ui.scope_id().with(("ruler", vertical)), Sense::click_and_drag());
        if r.hovered() && app.guide_drag.is_none() {
            app.hint = "Click the ruler to add a guideline (they never print). Drag its marker to move it; drag it off the ruler, click its ×, or press Delete to remove it.".into();
            if let Some(p) = hover {
                let s = view.to_screen(along(vertical, p), along(vertical, p));
                let faint = Stroke::new(1.0, GUIDE.gamma_multiply(0.6));
                if vertical {
                    painter.line_segment([pos2(s.x, strip.top()), pos2(s.x, strip.bottom())], faint);
                } else {
                    painter.line_segment([pos2(strip.left(), s.y), pos2(strip.right(), s.y)], faint);
                }
            }
        }
        let start = if r.drag_started() { ctx.input(|i| i.pointer.press_origin()) } else if r.clicked() { r.interact_pointer_pos() } else { None };
        if let Some(p) = start {
            if r.drag_started() {
                app.drag_snapshot = Some(app.doc.clone());
            } else {
                app.checkpoint();
            }
            app.commit_edit();
            app.page_mut().guides.push(Guide { vertical, at: along(vertical, p) });
            let index = app.page().guides.len() - 1;
            app.guide_sel = Some((pg, index));
            app.selected.clear();
            if r.drag_started() {
                app.guide_drag = Some(crate::app::GuideDrag { page: pg, index, removing: false });
            }
            if !app.settings.show_guides {
                app.settings.show_guides = true;
                app.settings.save();
            }
        }
        // (More has these in the touch layout)
        if touch {
            continue;
        }
        r.context_menu(|ui| {
            if ui.add_enabled(!app.page().guides.is_empty(), egui::Button::new("Remove Guidelines on This Page")).clicked() {
                out = Some(Act::ClearGuides);
                ui.close();
            }
            if ui.button(if app.settings.show_guides { "Hide Guidelines" } else { "Show Guidelines" }).clicked() {
                out = Some(Act::ToggleGuides);
                ui.close();
            }
            if ui.button("Hide Rulers").clicked() {
                out = Some(Act::ToggleRulers);
                ui.close();
            }
        });
    }

    // The markers themselves.
    if app.settings.show_guides {
        let guides = app.page().guides.clone();
        let mut remove = None;
        for (i, g) in guides.iter().enumerate() {
            let s = view.to_screen(g.at, g.at);
            let (strip, pos) = if g.vertical { (top, s.x) } else { (left, s.y) };
            let (lo, hi) = if g.vertical { (strip.left(), strip.right()) } else { (strip.top(), strip.bottom()) };
            if pos < lo - 6.0 || pos > hi + 6.0 {
                continue;
            }
            // How far a marker reaches each way along the ruler, how far off
            // its × is, and how big that is. Fingers need more of each.
            let (reach, off, size) = if touch { (22.0, 38.0, 32.0) } else { (6.0, 15.0, 15.0) };
            // the × goes on the other side where it would be off the end
            let off = if touch && pos + off + size / 2.0 > hi { -off } else { off };
            let (handle, xbtn) = if g.vertical {
                (Rect::from_center_size(pos2(pos, strip.center().y), vec2(reach * 2.0, wide)), Rect::from_center_size(pos2(pos + off, strip.center().y), vec2(size, size)))
            } else {
                (Rect::from_center_size(pos2(strip.center().x, pos), vec2(wide, reach * 2.0)), Rect::from_center_size(pos2(strip.center().x, pos + off), vec2(size, size)))
            };
            let selected = app.guide_sel == Some((pg, i));
            let dragging = app.guide_drag.is_some_and(|d| d.page == pg && d.index == i);
            let near = !touch && hover.is_some_and(|p| handle.union(xbtn).expand(3.0).contains(p));
            let hr = ui.interact(handle, ui.scope_id().with(("guide", pg, i)), Sense::click_and_drag());
            if hr.hovered() && !dragging {
                app.hint = format!("Guideline at {}. Drag along the ruler to move it; drag it off the ruler or click × to remove it.", inches_label(g.at));
                ctx.set_cursor_icon(if g.vertical { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
            }
            if hr.clicked() {
                app.commit_edit();
                app.guide_sel = Some((pg, i));
                app.selected.clear();
            }
            if hr.drag_started() {
                app.commit_edit();
                app.drag_snapshot = Some(app.doc.clone());
                app.guide_drag = Some(crate::app::GuideDrag { page: pg, index: i, removing: false });
                app.guide_sel = Some((pg, i));
                app.selected.clear();
            }
            if !touch {
            hr.context_menu(|ui| {
                if ui.button("Remove This Guideline").clicked() {
                    remove = Some(i);
                    ui.close();
                }
                if ui.button("Remove Guidelines on This Page").clicked() {
                    out = Some(Act::ClearGuides);
                    ui.close();
                }
            });
            }
            // The marker: a small tab pointing at the page.
            let fill = if selected || dragging { GUIDE } else { GUIDE.gamma_multiply(0.8) };
            let (m, tip) = if touch { (9.0, 12.0) } else { (5.0, 7.0) };
            let pts = if g.vertical {
                vec![pos2(pos - m, strip.top() + 3.0), pos2(pos + m, strip.top() + 3.0), pos2(pos + m, strip.bottom() - tip), pos2(pos, strip.bottom() - 1.0), pos2(pos - m, strip.bottom() - tip)]
            } else {
                vec![pos2(strip.left() + 3.0, pos - m), pos2(strip.right() - tip, pos - m), pos2(strip.right() - 1.0, pos), pos2(strip.right() - tip, pos + m), pos2(strip.left() + 3.0, pos + m)]
            };
            painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::new(if selected { 1.6 } else { 1.0 }, Color32::WHITE)));
            if (selected || near) && !dragging {
                let xr = ui.interact(xbtn, ui.scope_id().with(("guide-x", pg, i)), Sense::click());
                let hot = xr.hovered();
                let c = xbtn.center();
                crate::widgets::named(&xr, egui::WidgetType::Button, None, "Remove this guideline");
                painter.circle(c, if touch { 12.0 } else { 7.0 }, if hot { Color32::from_rgb(214, 64, 80) } else { pal.ruler_text.gamma_multiply(0.75) }, Stroke::new(1.0, Color32::WHITE));
                let d = if touch { 4.5 } else { 2.8 };
                let x = Stroke::new(1.6, Color32::WHITE);
                painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], x);
                painter.line_segment([c + vec2(-d, d), c + vec2(d, -d)], x);
                if xr.on_hover_text("Remove this guideline").clicked() {
                    remove = Some(i);
                }
            }
        }
        if let Some(i) = remove
            && i < app.page().guides.len()
        {
            app.checkpoint();
            app.page_mut().guides.remove(i);
            app.guide_sel = None;
        }
    }

    // Moving a marker: along the ruler it follows the pointer in 1/16 inch
    // steps; pulled off the ruler it turns red and letting go removes it.
    if let Some(mut gd) = app.guide_drag {
        let (down, pos) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos()));
        let valid = app.doc.panels.get(gd.page).is_some_and(|p| gd.index < p.guides.len());
        if !valid {
            app.guide_drag = None;
            app.drag_snapshot = None;
            return out;
        }
        let vertical = app.doc.panels[gd.page].guides[gd.index].vertical;
        if let Some(p) = pos {
            let away = if vertical { p.y - top.bottom() } else { p.x - left.right() };
            // A finger covers the marker, so it's pulled onto the page to see
            // the line; there the × removes it instead.
            gd.removing = !touch && away > 40.0;
            if !gd.removing {
                app.doc.panels[gd.page].guides[gd.index].at = along(vertical, p);
            }
            let at = app.doc.panels[gd.page].guides[gd.index].at;
            let text = if gd.removing { "Let go to remove".to_string() } else { inches_label(at) };
            let tip = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("guide-tip")));
            let galley = tip.layout_no_wrap(text, egui::FontId::proportional(12.0), Color32::WHITE);
            let size = galley.size() + vec2(12.0, 6.0);
            // beside the finger, not under it
            let r = if touch { Rect::from_min_size(pos2(if p.x + 44.0 + size.x > full.right() { p.x - 44.0 - size.x } else { p.x + 44.0 }, (p.y - size.y / 2.0).max(full.top() + 4.0)), size) } else { Rect::from_min_size(p + vec2(14.0, 14.0), size) };
            tip.rect_filled(r, 5.0, if gd.removing { Color32::from_rgb(196, 56, 72) } else { Color32::from_rgb(30, 110, 150) });
            tip.galley(r.min + vec2(6.0, 3.0), galley, Color32::WHITE);
            ctx.set_cursor_icon(if gd.removing {
                egui::CursorIcon::NotAllowed
            } else if vertical {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::ResizeVertical
            });
        }
        app.guide_drag = Some(gd);
        if !down {
            if gd.removing {
                app.doc.panels[gd.page].guides.remove(gd.index);
                app.guide_sel = None;
            }
            app.guide_drag = None;
            app.end_drag();
        }
    }
    out
}

/// The choices for the selected things (right-click, and the floating
/// bar's "…").
fn item_menu(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) {
        let pick = |ui: &mut egui::Ui, out: &mut Option<Act>, l: &str, a: Act| {
            let mut r = ui.add_enabled(app.enabled(&a), egui::Button::new(l));
            if let Some(why) = app.why_disabled(&a) {
                r = r.on_disabled_hover_text(why);
            }
            if r.clicked() {
                *out = Some(a);
                ui.close();
            }
        };
        if app.selected.is_empty() {
            pick(ui, out, "Paste", Act::Paste);
            pick(ui, out, "Insert Text Box", Act::TextBox);
            pick(ui, out, "Insert Headline...", Act::Headline);
            pick(ui, out, "Insert a Picture...", Act::Gallery(1));
            pick(ui, out, "Insert Table...", Act::InsertTable);
            pick(ui, out, "Page Color...", Act::BackgroundColor);
            pick(ui, out, "Page Gradient...", Act::PageGradient);
            return;
        }
        if app.chosen_table().is_some() {
            ui.menu_button("Table", |ui| crate::table::menu(ui, app, out));
            ui.separator();
        }
        pick(ui, out, "Cut", Act::Cut);
        pick(ui, out, "Copy", Act::Copy);
        pick(ui, out, "Duplicate", Act::Duplicate);
        pick(ui, out, "Delete", Act::Delete);
        ui.separator();
        ui.menu_button("Position", |ui| {
            if ui.button("Center on Page").clicked() {
                *out = Some(Act::CenterPage);
            }
            if ui.button("Center Horizontally").clicked() {
                *out = Some(Act::CenterH);
            }
            if ui.button("Center Vertically").clicked() {
                *out = Some(Act::CenterV);
            }
        });
        ui.menu_button("Size", |ui| {
            if ui.button("Full Page").clicked() {
                *out = Some(Act::FullPage);
            }
        });
        ui.menu_button("Flip", |ui| {
            if ui.button("Horizontal").clicked() {
                *out = Some(Act::FlipH);
            }
            if ui.button("Vertical").clicked() {
                *out = Some(Act::FlipV);
            }
        });
        ui.menu_button("Layer", |ui| {
            for (l, a) in [("Bring to Front", Act::ToFront), ("Send to Back", Act::ToBack), ("Forward One Layer", Act::Forward), ("Back One Layer", Act::Backward)] {
                if ui.button(l).clicked() {
                    *out = Some(a);
                }
            }
        });
        ui.separator();
        pick(ui, out, "Apply Drop Shadow...", Act::Shadow);
        pick(ui, out, "Apply Glow...", Act::Glow);
        pick(ui, out, "Apply Frame...", Act::Frame);
        match app.first_selected().map(|i| &i.content) {
            Some(Content::Text { .. }) => {
                pick(ui, out, "Text Box Shape...", Act::TextShape);
                pick(ui, out, "Paragraph Settings...", Act::Paragraph);
                pick(ui, out, "Apply Speech Bubble", Act::SpeechBubble);
                pick(ui, out, "Apply Stretch Text", Act::StretchText);
            }
            Some(Content::Headline { .. }) => pick(ui, out, "Edit Headline...", Act::Headline),
            Some(Content::Picture { .. }) => {
                pick(ui, out, "Photo Editor...", Act::Photo(0));
                pick(ui, out, "Replace Picture...", Act::ReplacePicture);
            }
            _ => {}
        }
        if app.enabled(&Act::Group) {
            pick(ui, out, "Group", Act::Group);
        }
        if app.enabled(&Act::Ungroup) {
            pick(ui, out, "Ungroup", Act::Ungroup);
        }
        pick(ui, out, "Lock / Unlock", Act::Lock);
}
