//! Paragraph settings for text boxes and table cells: line spacing, space
//! before and after, and indents. They're kept with the text's look, one
//! for each paragraph (docs/DESIGN.md "Paragraphs").

use std::ops::Range;
use std::sync::Arc;

use eframe::egui::{self, Galley, RichText, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::{Act, App};
use crate::fonts::Bold as _;
use crate::model::{Content, TextLook};

/// Line spacings offered to pick from; any other can be typed.
pub const READY: [f32; 6] = [1.0, 1.15, 1.35, 1.5, 2.0, 2.5];
/// The least and most line spacing.
pub const LINES: (f32, f32) = (0.5, 5.0);

/// How one paragraph is set.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Para {
    /// Line spacing, in lines: 1 is the font's own.
    pub line: f32,
    /// Extra room above and below, in points.
    pub before: f32,
    pub after: f32,
    /// Room kept free on the left and right, in inches.
    pub left: f32,
    pub right: f32,
    /// How much further in the first line starts, in inches. Negative: the
    /// other lines do instead (a hanging indent).
    pub first: f32,
}

impl Default for Para {
    fn default() -> Self {
        Self { line: 1.0, before: 0.0, after: 0.0, left: 0.0, right: 0.0, first: 0.0 }
    }
}

impl Para {
    /// Where the first line and the others start, in inches.
    pub fn starts(&self) -> (f32, f32) {
        (self.left + self.first.max(0.0), self.left + (-self.first).max(0.0))
    }
    /// Its measurements made bigger or smaller, along with the letters.
    fn scale(&mut self, k: f32) {
        for v in [&mut self.before, &mut self.after, &mut self.left, &mut self.right, &mut self.first] {
            *v *= k;
        }
    }
}

/// How many paragraphs some text has.
pub fn count(text: &str) -> usize {
    text.matches('\n').count() + 1
}

impl TextLook {
    /// How paragraph `k` is set.
    pub fn para(&self, k: usize) -> Para {
        self.paras.get(k).or(self.paras.last()).copied().unwrap_or_default()
    }
    /// Give each paragraph its settings, in as few entries as will do: the
    /// last one goes for every paragraph after it too.
    pub fn set_paras(&mut self, mut list: Vec<Para>) {
        while list.len() > 1 && list[list.len() - 1] == list[list.len() - 2] {
            list.pop();
        }
        if list == [Para::default()] {
            list.clear();
        }
        self.paras = list;
    }
    /// Change some of the `n` paragraphs.
    pub fn each_para(&mut self, n: usize, which: Range<usize>, f: &dyn Fn(&mut Para)) {
        let mut list: Vec<Para> = (0..n).map(|k| self.para(k)).collect();
        list.iter_mut().take(which.end).skip(which.start).for_each(f);
        self.set_paras(list);
    }
    pub fn scale_paras(&mut self, k: f32) {
        self.paras.iter_mut().for_each(|p| p.scale(k));
    }
    /// Keep each paragraph's settings with it after the text is edited. A
    /// paragraph split in two gives them to both halves.
    pub fn shift_paras(&mut self, old: &str, new: &str) {
        if self.paras.len() < 2 || old == new {
            return;
        }
        let a: Vec<char> = old.chars().collect();
        let b: Vec<char> = new.chars().collect();
        let mut pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let post = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count().min(a.len().min(b.len()) - pre);
        let (mut old_end, new_end) = (a.len() - post, b.len() - post);
        let lines = |c: &[char]| c.iter().filter(|c| **c == '\n').count();
        let (gone, come) = (lines(&a[pre..old_end]), lines(&b[pre..new_end]));
        // Whole paragraphs taken out: the one after keeps its own settings.
        // The same letters either side can hide where the cut began.
        let mut whole = false;
        if new_end == pre {
            let (mut p, mut e) = (pre, old_end);
            loop {
                if (p == 0 || a[p - 1] == '\n') && e > p && a[e - 1] == '\n' {
                    (pre, old_end, whole) = (p, e, true);
                    break;
                }
                if p == 0 || e == p || a[p - 1] != a[e - 1] {
                    break;
                }
                (p, e) = (p - 1, e - 1);
            }
        }
        let _ = old_end;
        let at = lines(&a[..pre]);
        let mut list: Vec<Para> = (0..count(old)).map(|k| self.para(k)).collect();
        if whole {
            list.drain(at..at + gone);
        } else {
            let same = list[at];
            list.splice(at + 1..at + 1 + gone, std::iter::repeat_n(same, come));
        }
        self.set_paras(list);
    }
}

/// The paragraphs the letters `a..b` are in.
fn touched(text: &str, a: usize, b: usize) -> Range<usize> {
    let lines = |n: usize| text.chars().take(n).filter(|c| *c == '\n').count();
    // a selection that ends just after a paragraph's end isn't in the next
    lines(a)..lines(b.max(a + 1) - 1) + 1
}

/// Whether paragraph settings can be changed now: a text box or a table.
pub fn works(app: &App) -> bool {
    app.editing.is_some() || app.first_selected().is_some_and(|i| matches!(i.content, Content::Text { .. } | Content::Table(_)))
}

/// Change the paragraphs of the chosen words, or every one in the text
/// boxes (or table cells) that are selected.
pub fn change(app: &mut App, f: &dyn Fn(&mut Para)) {
    let typing = app.editing.as_ref().map(|(id, _)| *id);
    let ids = typing.map_or_else(|| app.selected.clone(), |id| vec![id]);
    let picked = app.edit_sel.filter(|(a, b)| typing.is_some() && a < b);
    let cells = ids.first().and_then(|id| app.cells_for(*id));
    for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
        let set = |text: &str, look: &mut TextLook| {
            let n = count(text);
            look.each_para(n, picked.map_or(0..n, |(a, b)| touched(text, a, b)), f);
        };
        match &mut it.content {
            Content::Text { text, look, .. } => set(text, look),
            Content::Table(t) => {
                for (_, c) in t.cells.iter_mut().enumerate().filter(|(i, _)| cells.as_ref().is_none_or(|v| v.contains(i))) {
                    set(&c.text, &mut c.look);
                }
            }
            _ => {}
        }
    }
    for id in ids {
        app.fit_rows(id);
    }
    app.dirty = true;
}

/// How the first of the paragraphs `change` would change is set.
pub fn shown(app: &App) -> Para {
    let Some(it) = app.editing.as_ref().and_then(|(id, _)| app.item(*id)).or(app.first_selected()) else { return Para::default() };
    let cell = app.cells_for(it.id).and_then(|c| c.first().copied());
    let Some((text, look, _)) = it.words(cell) else { return Para::default() };
    let k = app.edit_sel.filter(|(a, b)| app.editing.is_some() && a < b).map_or(0, |(a, b)| touched(text, a, b).start);
    look.para(k)
}

/// One undo step for everything done to the same words in one go.
fn step(app: &mut App, ctx: &egui::Context) {
    let key = egui::Id::new("paragraph-step");
    let what = (app.selected.clone(), app.editing.as_ref().map(|e| e.0), app.panel);
    let now = ctx.cumulative_frame_nr();
    type Last = ((Vec<u64>, Option<u64>, usize), usize, u64);
    let last: Option<Last> = ctx.data(|d| d.get_temp(key));
    let same = last.is_some_and(|(w, undo, when)| w == what && undo == app.undo.len() && now < when + 40);
    if !same {
        app.checkpoint();
    }
    let undo = app.undo.len();
    ctx.data_mut(|d| d.insert_temp(key, (what, undo, now)));
}

/// "1.15", as in the lists.
pub fn label(line: f32) -> String {
    format!("{line:.2}")
}

/// The − or + button beside a number: to the next even step, so 1.15 goes to
/// 1.2, then 1.25.
fn nudge(ui: &mut egui::Ui, words: &str, value: &mut f32, (lo, hi): (f32, f32), step: f32, size: egui::Vec2) {
    let less = step < 0.0;
    let (sign, tip) = if less { ("−", "Less") } else { ("+", "More") };
    let r = ui.add_enabled(if less { *value > lo } else { *value < hi }, egui::Button::new(RichText::new(sign).bold()).min_size(size));
    crate::widgets::named(&r, egui::WidgetType::Button, None, &format!("{words}: {tip}"));
    if r.on_hover_text(tip).clicked() {
        let k = *value / step.abs();
        *value = (if less { (k - 0.01).ceil() - 1.0 } else { (k + 0.01).floor() + 1.0 } * step.abs()).clamp(lo, hi);
    }
}

/// A number with − and + either side; `words` says what it is. True when
/// it changed.
fn amount(ui: &mut egui::Ui, words: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, step: f32, suffix: &str) -> bool {
    let before = *value;
    let (lo, hi) = (*range.start(), *range.end());
    let phone = crate::phone::on(ui.ctx());
    let size = if phone { vec2(44.0, 40.0) } else { vec2(28.0, 26.0) };
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = size.y;
        nudge(ui, words, value, (lo, hi), -step, size);
        // a comma works as the decimal point too
        let parse = |s: &str| s.trim().replace(',', ".").trim_end_matches(|c: char| c.is_alphabetic() || c == '"' || c == ' ').parse::<f64>().ok();
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.x = 66.0;
            let r = crate::widgets::number(ui, value, lo..=hi, step as f64, |d| {
                let d = d.speed(step as f64 / 10.0).suffix(suffix).custom_parser(parse).update_while_editing(false);
                // "6 pt", but "0.25 in"
                if step >= 1.0 { d.custom_formatter(|v, _| format!("{}", (v * 10.0).round() / 10.0)) } else { d.fixed_decimals(2) }
            });
            crate::widgets::named(&r, egui::WidgetType::SpinButton, None, words);
            r.on_hover_text("Click to type a number, or drag left and right");
        });
        nudge(ui, words, value, (lo, hi), step, size);
    });
    // no crumbs from adding up steps
    *value = (*value * 100.0).round() / 100.0;
    *value != before
}

/// The Paragraph window.
pub fn window(ctx: &egui::Context, app: &mut App, open: &mut bool, close: &mut bool) {
    if !works(app) {
        *close = true;
        return;
    }
    crate::dialogs::window("Paragraph").live(true).open(open).resizable(false).show(ctx, |ui| {
        crate::phone::set_width(ui, 380.0);
        let some = app.editing.is_some() && app.edit_sel.is_some_and(|(a, b)| a < b);
        crate::widgets::hint(ui, if some { "For the paragraphs you highlighted." } else { "For all the words in the box. To change one paragraph, highlight some of its words first." });
        ui.add_space(10.0);
        let was = shown(app);
        let mut p = was;

        ui.label(RichText::new("Line spacing").bold());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for v in READY {
                if crate::widgets::chip(ui, &label(v), (p.line - v).abs() < 0.001).clicked() {
                    p.line = v;
                }
            }
        });
        ui.add_space(4.0);
        // Rows of a name and its number, the numbers lined up.
        let row = |ui: &mut egui::Ui, words: &str, name: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, step: f32, suffix: &str| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(108.0, if crate::phone::on(ui.ctx()) { 40.0 } else { 28.0 }), egui::Sense::hover());
                ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, words, egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color());
                amount(ui, name, v, range, step, suffix);
            });
        };
        row(ui, "Lines", "Line spacing", &mut p.line, LINES.0..=LINES.1, 0.05, "");
        ui.add_space(12.0);

        ui.label(RichText::new("Space around paragraphs").bold());
        row(ui, "Before", "Space before", &mut p.before, 0.0..=144.0, 1.0, " pt");
        row(ui, "After", "Space after", &mut p.after, 0.0..=144.0, 1.0, " pt");
        ui.add_space(12.0);

        ui.label(RichText::new("Indents").bold());
        row(ui, "Left", "Left indent", &mut p.left, 0.0..=10.0, 0.1, " in");
        row(ui, "Right", "Right indent", &mut p.right, 0.0..=10.0, 0.1, " in");
        ui.add_space(4.0);
        let mut kind = if p.first == 0.0 { 0 } else if p.first > 0.0 { 1 } else { 2 };
        if crate::widgets::segmented(ui, &mut kind, &["No indent", "First line", "Hanging"]) {
            let by = if p.first == 0.0 { 0.25 } else { p.first.abs() };
            p.first = [0.0, by, -by][kind];
        }
        if kind > 0 {
            let mut by = p.first.abs();
            row(ui, if kind == 1 { "First line by" } else { "Other lines by" }, "Indent by", &mut by, 0.05..=5.0, 0.05, " in");
            p.first = if kind == 1 { by } else { -by };
        }

        // Only what was touched, so paragraphs set differently keep the rest.
        let fields: [fn(&mut Para) -> &mut f32; 6] = [|p| &mut p.line, |p| &mut p.before, |p| &mut p.after, |p| &mut p.left, |p| &mut p.right, |p| &mut p.first];
        for field in fields {
            let (mut a, mut b) = (was, p);
            let v = *field(&mut b);
            if *field(&mut a) != v {
                step(app, ctx);
                change(app, &|q| *field(q) = v);
            }
        }
        let (done, _) = crate::widgets::footer_end(ui, "Done", true, None, |ui| {
            if crate::widgets::tertiary(ui, "Back to Normal").on_hover_text("Single spacing, with no extra space or indents").clicked() {
                step(app, ctx);
                change(app, &|q| *q = Para::default());
            }
        });
        *close |= done;
    });
}

/// The text bar's button. With `menus` it opens a list of line spacings,
/// otherwise the window.
pub fn button(ui: &mut egui::Ui, app: &App, menus: bool, out: &mut Option<Act>) {
    let resp = crate::widgets::icon_toggle(ui, crate::icons::Icon::LineSpacing, false, "Line spacing and paragraph settings");
    if menus {
        egui::Popup::from_toggle_button_response(&resp).show(|ui| {
            ui.set_min_width(170.0);
            menu(ui, shown(app).line, out);
        });
    } else if resp.clicked() {
        *out = Some(Act::Paragraph);
    }
}

/// The line spacings to pick from.
fn menu(ui: &mut egui::Ui, now: f32, out: &mut Option<Act>) {
    for v in READY {
        if ui.selectable_label((now - v).abs() < 0.001, label(v)).clicked() {
            *out = Some(Act::LineSpacing(v));
            ui.close();
        }
    }
    ui.separator();
    if ui.button("Paragraph Settings...").on_hover_text("Any line spacing, space between paragraphs, and indents").clicked() {
        *out = Some(Act::Paragraph);
        ui.close();
    }
}

/// How a paragraph is laid out while typing: (room for its lines, how much
/// further in the first one starts), in points on the screen. `inch` is an
/// inch on the page.
pub fn typing_room(p: &Para, wrap: f32, inch: f32) -> (f32, f32) {
    let (first, rest) = p.starts();
    ((wrap - (rest + p.right) * inch).max(8.0), (first - rest) * inch)
}

/// Paragraphs laid out one by one put together as one text to type in, with
/// their spacing and indents. `job` is the whole text.
pub fn typing(job: egui::text::LayoutJob, parts: &[Arc<Galley>], look: &TextLook, wrap: f32, inch: f32, pixels: f32) -> Arc<Galley> {
    let side = job.halign;
    let mut g = Galley::concat(Arc::new(job), parts, pixels);
    let mut rows = g.rows.iter_mut();
    let mut extra = 0.0;
    let mut bounds = egui::Rect::NOTHING;
    let mut bottom: f32 = 0.0;
    for (k, part) in parts.iter().enumerate() {
        let p = look.para(k);
        let (_, lead) = typing_room(&p, wrap, inch);
        let (left, right) = (p.starts().1 * inch, p.right * inch);
        extra += p.before / 72.0 * inch;
        for (n, row) in rows.by_ref().take(part.rows.len()).enumerate() {
            let lead = if n == 0 { lead } else { 0.0 };
            let x = match side {
                egui::Align::Min => left + if row.glyphs.is_empty() { lead } else { 0.0 },
                egui::Align::Center => (left - right + lead) / 2.0,
                egui::Align::Max => -right,
            };
            let snap = |v: f32| (v * pixels).round() / pixels;
            row.pos = pos2(snap(row.pos.x + x), snap(row.pos.y + extra));
            bottom = bottom.max(row.pos.y + row.size.y);
            bounds |= row.visuals.mesh_bounds.translate(row.pos.to_vec2());
            extra += row.size.y * (p.line - 1.0);
        }
        extra += p.after / 72.0 * inch;
    }
    drop(rows);
    let (x0, x1) = match side {
        egui::Align::Min => (0.0, wrap),
        egui::Align::Center => (-wrap / 2.0, wrap / 2.0),
        egui::Align::Max => (-wrap, 0.0),
    };
    g.rect = egui::Rect::from_min_max(pos2(x0, 0.0), pos2(x1, bottom));
    g.mesh_bounds = bounds;
    Arc::new(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(lines: &[f32]) -> TextLook {
        let mut l = TextLook::default();
        l.set_paras(lines.iter().map(|v| Para { line: *v, ..Default::default() }).collect());
        l
    }
    fn lines(l: &TextLook, n: usize) -> Vec<f32> {
        (0..n).map(|k| l.para(k).line).collect()
    }

    #[test]
    fn paragraphs_keep_their_settings_as_you_type() {
        let after = |old: &str, new: &str, had: &[f32]| {
            let mut l = set(had);
            l.shift_paras(old, new);
            lines(&l, count(new))
        };
        let had = [1.0, 2.0, 3.0];
        assert_eq!(after("a\nb\nc", "a\nbb\nc", &had), [1.0, 2.0, 3.0], "typing in one");
        assert_eq!(after("a\nbb\nc", "a\nb\nb\nc", &had), [1.0, 2.0, 2.0, 3.0], "Enter splits one");
        assert_eq!(after("a\nb\nc", "a\nb\nc\nd", &had), [1.0, 2.0, 3.0, 3.0], "a new one at the end");
        assert_eq!(after("a\nb\nc", "ab\nc", &had), [1.0, 3.0], "two joined take the first's");
        assert_eq!(after("a\nb\nc", "b\nc", &had), [2.0, 3.0], "a whole one taken out");
        assert_eq!(after("ab\nac\nad", "ac\nad", &had), [2.0, 3.0], "taken out, with the same first letter");
        assert_eq!(after("a\nb\nc", "a\nc", &had), [1.0, 3.0]);
        assert_eq!(after("a\nb\nc", "x", &had), [1.0], "all typed over");
        assert_eq!(after("a\nb\nc", "", &had), [1.0]);
    }

    #[test]
    fn few_entries_and_small_files() {
        let mut l = set(&[1.5, 1.5, 1.5]);
        assert_eq!(l.paras.len(), 1, "one goes for all");
        l.each_para(3, 1..2, &|p| p.line = 2.0);
        assert_eq!(lines(&l, 3), [1.5, 2.0, 1.5]);
        l.each_para(3, 0..3, &|p| p.line = 1.0);
        assert!(l.paras.is_empty(), "nothing to keep");
        assert!(!serde_json::to_string(&l).unwrap().contains("paras"), "files that don't use them stay the same");
        // a file that says only some of it
        let p: Para = serde_json::from_str(r#"{"line":1.35}"#).unwrap();
        assert_eq!(p, Para { line: 1.35, ..Default::default() });
    }

    #[test]
    fn highlighted_words_pick_their_paragraphs() {
        let t = "ab\ncd\nef";
        assert_eq!(touched(t, 0, 1), 0..1);
        assert_eq!(touched(t, 1, 4), 0..2);
        assert_eq!(touched(t, 0, 3), 0..1, "up to the next one's start");
        assert_eq!(touched(t, 3, 8), 1..3);
    }
}
