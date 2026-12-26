//! The phone layout's tools for what's selected. They take the place of the
//! five main buttons along the bottom; each opens a panel of big controls
//! just above, and the page moves so the change can be seen as it's made.

use eframe::egui::{self, Color32, RichText, Sense, vec2};

use crate::app::{Act, App};
use crate::chrome::Ink;
use crate::fonts::Bold as _;
use crate::icons::{self, Icon};
use crate::model::{Align, Content, VAlign};
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Font,
    Size,
    Color,
    Align,
    Line,
    Fade,
    Effects,
    Table,
    Arrange,
    More,
}

impl Tool {
    pub const ALL: [Tool; 10] = [Tool::Font, Tool::Size, Tool::Color, Tool::Align, Tool::Line, Tool::Fade, Tool::Effects, Tool::Table, Tool::Arrange, Tool::More];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Font => "Font",
            Tool::Size => "Size",
            Tool::Color => "Color",
            Tool::Align => "Align",
            Tool::Line => "Line",
            Tool::Fade => "Fade",
            Tool::Effects => "Effects",
            Tool::Table => "Table",
            Tool::Arrange => "Arrange",
            Tool::More => "More",
        }
    }

    /// How tall its panel would like to be, with the title.
    fn height(self) -> f32 {
        match self {
            Tool::Font => 330.0,
            Tool::Size => 214.0,
            Tool::Color => 456.0,
            Tool::Align => 330.0,
            Tool::Line => 380.0,
            Tool::Fade => 170.0,
            Tool::Effects => 126.0,
            Tool::Table => 330.0,
            Tool::Arrange => 270.0,
            Tool::More => 400.0,
        }
    }
}

/// What a button in the row does.
#[derive(Clone, Debug, PartialEq)]
pub enum Button {
    /// Stop typing.
    Done,
    /// Type in it, or open the window it's changed in.
    Edit,
    Open(Tool),
    Do(Icon, &'static str, Act),
}

/// The buttons for what's selected, or None when nothing is.
pub fn buttons(app: &App) -> Option<Vec<Button>> {
    use Button::{Do, Done, Edit, Open};
    if app.editing.is_some() {
        return Some(vec![Done, Open(Tool::Font), Open(Tool::Size), Open(Tool::Color), Open(Tool::Align)]);
    }
    let first = app.first_selected()?;
    if app.selected.len() > 1 {
        return Some(vec![Do(Icon::Group, "Group", Act::Group), Open(Tool::Arrange), Open(Tool::Color), Open(Tool::Effects), Do(Icon::Duplicate, "Duplicate", Act::Duplicate), Open(Tool::More)]);
    }
    Some(match &first.content {
        Content::Text { .. } | Content::Headline { .. } => vec![Edit, Open(Tool::Font), Open(Tool::Size), Open(Tool::Color), Open(Tool::Align), Open(Tool::Effects), Open(Tool::More)],
        Content::Table(_) => vec![Open(Tool::Table), Open(Tool::Font), Open(Tool::Size), Open(Tool::Color), Open(Tool::Align), Open(Tool::Line), Open(Tool::More)],
        Content::Picture { .. } => vec![Edit, Do(Icon::Replace, "Replace", Act::ReplacePicture), Open(Tool::Fade), Open(Tool::Effects), Open(Tool::Arrange), Open(Tool::More)],
        Content::Group { .. } => vec![Do(Icon::Ungroup, "Ungroup", Act::Ungroup), Open(Tool::Color), Open(Tool::Fade), Open(Tool::Effects), Open(Tool::Arrange), Open(Tool::More)],
        _ => vec![Open(Tool::Color), Open(Tool::Line), Open(Tool::Fade), Open(Tool::Effects), Open(Tool::Arrange), Open(Tool::More)],
    })
}

/// The Edit button: type in a text box, or open a headline's or picture's
/// window. In a table, type in the chosen cell.
pub fn edit(app: &mut App) -> Option<Act> {
    let it = app.first_selected()?.clone();
    match &it.content {
        Content::Text { text, .. } => {
            app.checkpoint();
            app.editing = Some((it.id, text.clone()));
            app.edit_sel = None;
            None
        }
        Content::Headline { .. } => Some(Act::Headline),
        Content::Picture { .. } => Some(Act::Photo(0)),
        Content::Table(_) => {
            let cell = app.cells_for(it.id).and_then(|c| c.first().copied()).unwrap_or(0);
            app.edit_table_cell(it.id, cell);
            None
        }
        _ => None,
    }
}

/// The row of buttons.
pub fn bar(ui: &mut egui::Ui, app: &mut App, list: &[Button]) -> Option<Act> {
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    let look = app.shown_look();
    crate::phone::row_of(ui, list.len(), |ui, k, room| {
        {
            let b = &list[k];
            let on = matches!(b, Button::Open(t) if app.tool == Some(*t));
            let words = match b {
                Button::Done => "Done",
                Button::Edit => "Edit",
                Button::Open(t) => t.name(),
                Button::Do(_, n, _) => n,
            };
            let (r, resp) = ui.allocate_exact_size(room, Sense::click());
            let mut pill = crate::phone::pill_in(r, 48.0);
            let ink = if on { pal.panel } else { pal.text };
            if *b == Button::Done {
                pill = pill.expand2(vec2(4.0, 0.0));
                ui.painter().rect_filled(pill, 16.0, pal.accent);
            } else if on || resp.is_pointer_button_down_on() {
                ui.painter().rect_filled(pill, 16.0, if on { pal.text } else { theme::tones(app.settings.look).button });
            }
            let at = egui::Rect::from_center_size(pill.center(), vec2(22.0, 22.0));
            let bold = |size: f32| egui::FontId::new(size, egui::FontFamily::Name(crate::fonts::UI_BOLD.into()));
            match b {
                Button::Done => icons::paint(ui.painter(), at, Icon::Check, pal.accent_text),
                Button::Edit => icons::paint(ui.painter(), at, Icon::Pencil, ink),
                Button::Do(icon, ..) => icons::paint(ui.painter(), at, *icon, ink),
                Button::Open(t) => match t {
                    Tool::Font => _ = ui.painter().text(pill.center(), egui::Align2::CENTER_CENTER, "Aa", bold(18.0), ink),
                    Tool::Size => {
                        let size = look.as_ref().map_or(0.0, |l| l.size);
                        ui.painter().text(pill.center(), egui::Align2::CENTER_CENTER, format!("{}", (size * 10.0).round() / 10.0), bold(16.0), ink);
                    }
                    Tool::Color => {
                        let c = crate::chrome::shown_color(app, inks(app)[0]);
                        ui.painter().circle(pill.center(), 11.0, if c.is_clear() { Color32::WHITE } else { crate::colors::c32(c) }, egui::Stroke::new(1.5, theme::tones(app.settings.look).edge));
                        if c.is_clear() {
                            ui.painter().line_segment([pill.center() + vec2(-7.0, 7.0), pill.center() + vec2(7.0, -7.0)], egui::Stroke::new(2.0, Color32::from_rgb(0xD1, 0x2B, 0x2B)));
                        }
                    }
                    Tool::Align => {
                        let icon = match look.as_ref().map(|l| l.align) {
                            Some(Align::Center) => Icon::AlignCenter,
                            Some(Align::Right) => Icon::AlignRight,
                            Some(Align::Justify) => Icon::AlignJustify,
                            _ => Icon::AlignLeft,
                        };
                        icons::paint(ui.painter(), at, icon, ink);
                    }
                    Tool::Line => icons::paint(ui.painter(), at, Icon::LineColor, ink),
                    Tool::Fade => icons::paint(ui.painter(), at, Icon::Opacity, ink),
                    Tool::Effects => icons::paint(ui.painter(), at, Icon::Wand, ink),
                    Tool::Table => icons::paint(ui.painter(), at, Icon::Table, ink),
                    Tool::Arrange => icons::paint(ui.painter(), at, Icon::Elements, ink),
                    Tool::More => icons::paint(ui.painter(), at, Icon::More, ink),
                },
            }
            ui.painter().text(r.center_bottom() - vec2(0.0, 2.0), egui::Align2::CENTER_BOTTOM, words, egui::FontId::proportional(12.5), pal.text);
            crate::widgets::named(&resp, egui::WidgetType::Button, Some(on), words);
            if resp.clicked() {
                match b {
                    Button::Done => {
                        app.commit_edit();
                        app.tool = None;
                    }
                    Button::Edit => {
                        app.tool = None;
                        out = edit(app);
                    }
                    Button::Open(t) => app.tool = if on { None } else { Some(*t) },
                    Button::Do(_, _, a) => {
                        app.tool = None;
                        out = Some(a.clone());
                    }
                }
            }
        }
    });
    out
}

/// The colors that can be changed on what's selected, the main one first.
pub fn inks(app: &App) -> Vec<Ink> {
    match app.first_selected().map(|i| &i.content) {
        Some(Content::Text { .. }) if app.editing.is_some() => vec![Ink::Text],
        Some(Content::Text { .. } | Content::Headline { .. }) => vec![Ink::Text, Ink::Fill, Ink::Line],
        Some(Content::Table(_)) => vec![Ink::Text, Ink::Fill, Ink::Line],
        Some(Content::Line) => vec![Ink::Line],
        _ => vec![Ink::Fill, Ink::Line],
    }
}

/// How tall the open panel is: what it wants, but never more than leaves
/// the page half of `room`.
pub fn panel_height(tool: Tool, room: f32) -> f32 {
    let most = match tool {
        Tool::Color => 0.62,
        Tool::More => 0.58,
        _ => 0.52,
    };
    tool.height().min(room * most).max(120.0)
}

/// The open tool's panel.
pub fn panel(ui: &mut egui::Ui, app: &mut App, tool: Tool) -> Option<Act> {
    let mut out = None;
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tool.name()).size(18.0).bold());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = crate::phone::big_button(ui, Icon::Close, "Close", true));
    });
    // Fonts scroll by themselves, as only the rows in sight are drawn.
    if tool == Tool::Font {
        fonts(ui, app, &mut out);
    } else {
        let list = egui::ScrollArea::vertical().id_salt(("phone-tool", tool.name())).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            match tool {
                Tool::Size => size(ui, app),
                Tool::Color => close |= color(ui, app, &mut out),
                Tool::Align => align(ui, app, &mut out),
                Tool::Line => crate::chrome::line_body(ui, app),
                Tool::Fade => crate::chrome::tint_body(ui, app),
                Tool::Effects => effects(ui, app, &mut out),
                Tool::Table => table(ui, app, &mut out),
                Tool::Arrange => arrange(ui, app, &mut out),
                Tool::More => more(ui, app, &mut out),
                Tool::Font => {}
            }
        });
        crate::phone::scrolled(ui, &list);
    }
    // Moving, turning and lining up are often done a few times over; the
    // rest is done once, or opens a window.
    let again = |a: &Act| {
        matches!(
            a,
            Act::Bold | Act::Italic | Act::Underline | Act::Align(_) | Act::VAlign(_) | Act::LineSpacing(_) | Act::ToFront | Act::ToBack | Act::Forward | Act::Backward | Act::CenterPage | Act::CenterH | Act::CenterV | Act::FlipH | Act::FlipV | Act::Rotate(_) | Act::AlignItems(_) | Act::Distribute(_) | Act::Lock
        ) || matches!(a, Act::Table(op) if *op != crate::table::Op::DeleteTable)
    };
    if close || out.as_ref().is_some_and(|a| !again(a)) {
        app.tool = None;
    }
    out
}

/// Big buttons in even rows, `per` to a row.
fn tiles(ui: &mut egui::Ui, app: &App, per: usize, list: &[(Option<Icon>, &str, Act, bool)], out: &mut Option<Act>) {
    let cells_: Vec<_> = list.iter().map(|(i, w, a, on)| (*i, *w, app.enabled(a), *on)).collect();
    if let Some(k) = cells(ui, app, per, &cells_) {
        *out = Some(list[k].2.clone());
    }
}

/// The buttons themselves: (icon, words, can be used, is on). Returns the
/// one tapped.
pub fn cells(ui: &mut egui::Ui, app: &App, per: usize, list: &[(Option<Icon>, &str, bool, bool)]) -> Option<usize> {
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    let t = theme::tones(app.settings.look);
    let gap = 8.0;
    let w = ((ui.available_width() - gap * (per - 1) as f32) / per as f32).floor();
    for (n, row) in list.chunks(per).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (k, (icon, words, can, on)) in row.iter().enumerate() {
                let can = *can;
                let (r, resp) = ui.allocate_exact_size(vec2(w, if icon.is_some() { 60.0 } else { 44.0 }), if can { Sense::click() } else { Sense::hover() });
                let fill = if *on { pal.text } else if can && resp.is_pointer_button_down_on() { t.button_hover } else { t.button };
                ui.painter().rect_filled(r, 14.0, fill);
                let ink = if *on { pal.panel } else if can { pal.text } else { pal.muted.gamma_multiply(0.6) };
                let size = if icon.is_some() { 12.5 } else { 14.0 };
                // long words in a narrow button get a little smaller
                let wide = ui.painter().layout_no_wrap(words.to_string(), egui::FontId::proportional(size), ink).size().x;
                let font = egui::FontId::proportional(size * ((w - 10.0) / wide).clamp(0.8, 1.0));
                if let Some(i) = icon {
                    icons::paint(ui.painter(), egui::Rect::from_center_size(r.center_top() + vec2(0.0, 22.0), vec2(22.0, 22.0)), *i, ink);
                    ui.painter().text(r.center_bottom() - vec2(0.0, 7.0), egui::Align2::CENTER_BOTTOM, *words, font, ink);
                } else {
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *words, font, ink);
                }
                crate::widgets::named(&resp, egui::WidgetType::Button, Some(*on), words);
                if resp.clicked() {
                    out = Some(n * per + k);
                }
            }
        });
    }
    out
}

fn heading(ui: &mut egui::Ui, words: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(words).bold());
}

fn fonts(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) {
    let look = app.shown_look().unwrap_or_default();
    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
    tiles(ui, app, 4, &[(None, "Bold", Act::Bold, look.bold), (None, "Italic", Act::Italic, look.italic), (None, "Underline", Act::Underline, look.underline), (None, "More fonts", Act::GetFonts, false)], out);
    let families = app.fonts.families();
    let now = families.iter().position(|f| *f == look.family);
    let pal = theme::palette(app.settings.look);
    let row_h = 46.0;
    ui.spacing_mut().item_spacing.y = 0.0;
    let opened = egui::Id::new("phone-fonts-at");
    let mut area = egui::ScrollArea::vertical().id_salt("phone-fonts").auto_shrink([false, false]);
    // Opens at the font in use.
    let frame = ui.ctx().cumulative_pass_nr();
    let last: u64 = ui.ctx().data(|d| d.get_temp(opened)).unwrap_or(0);
    if frame > last + 2
        && let Some(k) = now
    {
        area = area.vertical_scroll_offset((k as f32 * row_h - row_h).max(0.0));
    }
    ui.ctx().data_mut(|d| d.insert_temp(opened, frame));
    let mut budget = 4;
    let list = area.show_rows(ui, row_h, families.len(), |ui, rows| {
        for k in rows {
            let f = &families[k];
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
            if now == Some(k) {
                ui.painter().rect_filled(r, 12.0, theme::tones(app.settings.look).button);
            }
            ui.painter().text(r.left_center() + vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, f, egui::FontId::proportional(15.0), pal.text);
            if let Some(t) = crate::chrome::font_sample(app, ui.ctx(), f, &mut budget) {
                let s = t.size_vec2() * (26.0 / t.size_vec2().y.max(1.0));
                let img = egui::Rect::from_min_size(egui::pos2(r.right() - s.x - 12.0, r.center().y - 13.0), s);
                ui.painter().image(t.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), pal.text);
            }
            crate::widgets::named(&resp, egui::WidgetType::Button, Some(now == Some(k)), f);
            if resp.clicked() {
                crate::chrome::change_look(app, true, &|l| l.family = f.clone());
            }
        }
    });
    crate::phone::scrolled(ui, &list);
    if budget == 0 || app.fonts.scanning() {
        ui.ctx().request_repaint();
    }
}

fn size(ui: &mut egui::Ui, app: &mut App) {
    let now = app.shown_look().map_or(12.0, |l| l.size);
    let pal = theme::palette(app.settings.look);
    let t = theme::tones(app.settings.look);
    let mut pick = None;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 16.0) / 3.0;
        for (words, tip, by) in [("−", "Smaller", -1.0), ("", "", 0.0), ("+", "Bigger", 1.0)] {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 52.0), if by == 0.0 { Sense::hover() } else { Sense::click() });
            if by == 0.0 {
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{}", (now * 10.0).round() / 10.0), egui::FontId::new(26.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.text);
                continue;
            }
            ui.painter().rect_filled(r, 14.0, if resp.is_pointer_button_down_on() { t.button_hover } else { t.button });
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, words, egui::FontId::proportional(28.0), pal.text);
            crate::widgets::named(&resp, egui::WidgetType::Button, None, tip);
            if resp.clicked() {
                // bigger steps for bigger letters
                let step = if now >= 48.0 { 4.0 } else if now >= 24.0 { 2.0 } else { 1.0 };
                pick = Some(now + by * step);
            }
        }
    });
    let sizes = [10.0, 12.0, 14.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0, 96.0, 120.0];
    let w = ((ui.available_width() - 5.0 * 8.0) / 6.0).floor();
    for row in sizes.chunks(6) {
        ui.horizontal(|ui| {
            for s in row {
                let on = (s - now).abs() < 0.1;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
                ui.painter().rect_filled(r, 12.0, if on { pal.text } else { t.button });
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{s}"), egui::FontId::proportional(15.0), if on { pal.panel } else { pal.text });
                crate::widgets::named(&resp, egui::WidgetType::Button, Some(on), &format!("{s} points"));
                if resp.clicked() {
                    pick = Some(*s);
                }
            }
        });
    }
    if let Some(v) = pick {
        crate::chrome::set_size(app, v);
    }
}

/// True when done with it.
fn color(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) -> bool {
    let list = inks(app);
    let key = egui::Id::new("phone-ink");
    let mut k: usize = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0).min(list.len() - 1);
    if list.len() > 1 {
        let headline = matches!(app.first_selected().map(|i| &i.content), Some(Content::Headline { .. }));
        let names: Vec<&str> = list
            .iter()
            .map(|i| match i {
                Ink::Text => "Words",
                Ink::Fill if headline => "Second color",
                Ink::Fill => "Inside",
                Ink::Line => "Lines",
            })
            .collect();
        if crate::widgets::segmented_wide(ui, &mut k, &names) {
            ui.ctx().data_mut(|d| d.insert_temp(key, k));
        }
    }
    let ink = list[k];
    let now = crate::chrome::shown_color(app, ink);
    let mut done = false;
    let picked = ui.scope(|ui| crate::colors::chooser_wide(ui, ["fill", "line", "text"][ink as usize], now, &mut app.settings)).inner;
    match picked {
        Some(crate::colors::Picked::Color(c, sure)) => {
            // A swatch leaves it open, to try another; Done (or the same one again) closes it.
            done = sure && c == now;
            if c != now {
                crate::chrome::apply_color(app, ink, c);
            }
        }
        Some(crate::colors::Picked::Eyedropper) => {
            app.eyedropper = Some(ink as u8);
            done = true;
        }
        None => {}
    }
    let blend = app.enabled(&Act::Gradient) && app.editing.is_none();
    let last = [(Some(Icon::Eyedropper), "Pick from the page", true, false), (Some(Icon::Gradient), "Gradient...", true, false)];
    match cells(ui, app, 2, &last[..if blend { 2 } else { 1 }]) {
        Some(0) => {
            app.eyedropper = Some(ink as u8);
            done = true;
        }
        Some(_) => *out = Some(Act::Gradient),
        None => {}
    }
    done
}

fn align(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) {
    let look = app.shown_look().unwrap_or_default();
    let a = |icon, words, a| (Some(icon), words, Act::Align(a), look.align == a);
    tiles(ui, app, 4, &[a(Icon::AlignLeft, "Left", Align::Left), a(Icon::AlignCenter, "Center", Align::Center), a(Icon::AlignRight, "Right", Align::Right), a(Icon::AlignJustify, "Full", Align::Justify)], out);
    let v = |icon, words, v| (Some(icon), words, Act::VAlign(v), look.valign == v);
    tiles(ui, app, 3, &[v(Icon::AlignTop, "Top", VAlign::Top), v(Icon::AlignMiddle, "Middle", VAlign::Middle), v(Icon::AlignBottom, "Bottom", VAlign::Bottom)], out);
    if app.enabled(&Act::Paragraph) {
        heading(ui, "Line spacing");
        let now = crate::paragraph::shown(app).line;
        let names = crate::paragraph::READY.map(crate::paragraph::label);
        let list: Vec<_> = crate::paragraph::READY.iter().zip(&names).take(5).map(|(v, n)| (None, n.as_str(), Act::LineSpacing(*v), (now - v).abs() < 0.001)).collect();
        tiles(ui, app, 5, &list, out);
        tiles(ui, app, 1, &[(None, "Paragraph settings...", Act::Paragraph, false)], out);
    }
}

fn effects(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) {
    tiles(ui, app, 4, &[(Some(Icon::Shadow), "Shadow", Act::Shadow, false), (Some(Icon::Glow), "Glow", Act::Glow, false), (Some(Icon::Frame), "Frame", Act::Frame, false), (Some(Icon::Gradient), "Gradient", Act::Gradient, false)], out);
}

fn table(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) {
    use crate::table::{Lines, Op};
    let t = |words, op| (None, words, Act::Table(op), false);
    if ui.available_width() > 0.0 && crate::widgets::primary(ui, "Type in this cell").clicked() {
        app.tool = None;
        *out = edit(app);
        return;
    }
    heading(ui, "Add");
    tiles(ui, app, 2, &[t("Row above", Op::RowAbove), t("Row below", Op::RowBelow), t("Column left", Op::ColumnLeft), t("Column right", Op::ColumnRight)], out);
    heading(ui, "Remove");
    tiles(ui, app, 2, &[t("Rows", Op::DeleteRows), t("Columns", Op::DeleteColumns), t("Words in cells", Op::Clear), t("Whole table", Op::DeleteTable)], out);
    heading(ui, "Cells");
    tiles(ui, app, 2, &[t("Merge", Op::Merge), t("Split", Op::Split), t("Even rows", Op::EvenRows), t("Even columns", Op::EvenColumns)], out);
    heading(ui, "Lines");
    tiles(ui, app, 2, &[t("All", Op::Lines(Lines::All)), t("Outside", Op::Lines(Lines::Outside)), t("Across", Op::Lines(Lines::Rows)), t("None", Op::Lines(Lines::None))], out);
    tiles(ui, app, 1, &[(None, "Table looks...", Act::TableLook, false)], out);
}

fn arrange(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) {
    let w = |words, act| (None, words, act, false);
    heading(ui, "Layers");
    tiles(ui, app, 4, &[w("To front", Act::ToFront), w("Forward", Act::Forward), w("Back one", Act::Backward), w("To back", Act::ToBack)], out);
    if app.selected.len() > 1 {
        heading(ui, "Line up with each other");
        tiles(ui, app, 3, &[w("Left edges", Act::AlignItems(0)), w("Centers", Act::AlignItems(1)), w("Right edges", Act::AlignItems(2)), w("Tops", Act::AlignItems(3)), w("Middles", Act::AlignItems(4)), w("Bottoms", Act::AlignItems(5))], out);
        tiles(ui, app, 2, &[w("Space across", Act::Distribute(true)), w("Space down", Act::Distribute(false))], out);
    }
    heading(ui, "Center on the page");
    tiles(ui, app, 3, &[w("Middle", Act::CenterPage), w("Across", Act::CenterH), w("Up and down", Act::CenterV)], out);
    heading(ui, "Turn and flip");
    tiles(ui, app, 4, &[(Some(Icon::TurnLeft), "Turn left", Act::Rotate(-90.0), false), (Some(Icon::TurnRight), "Turn right", Act::Rotate(90.0), false), (Some(Icon::FlipH), "Flip across", Act::FlipH, false), (Some(Icon::FlipV), "Flip over", Act::FlipV, false)], out);
}

/// Everything else for what's selected, short enough to see at once: the
/// bigger subjects open panels of their own.
fn more(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) {
    let locked = app.first_selected().is_some_and(|i| i.locked);
    let i = |icon, words, act| (Some(icon), words, act, false);
    tiles(
        ui,
        app,
        4,
        &[
            i(Icon::Duplicate, "Duplicate", Act::Duplicate),
            i(Icon::Trash, "Delete", Act::Delete),
            i(Icon::Cut, "Cut", Act::Cut),
            i(Icon::Copy, "Copy", Act::Copy),
            i(Icon::Paste, "Paste", Act::Paste),
            (Some(if locked { Icon::Unlock } else { Icon::Lock }), if locked { "Unlock" } else { "Lock" }, Act::Lock, locked),
            i(Icon::Fit, "Full page", Act::FullPage),
            i(Icon::SelectAll, "Select all", Act::SelectAll),
        ],
        out,
    );
    match app.first_selected().map(|i| &i.content) {
        Some(Content::Text { .. }) => {
            heading(ui, "Text box");
            tiles(ui, app, 4, &[i(Icon::TextCircle, "Shape", Act::TextShape), i(Icon::Bubble, "Bubble", Act::SpeechBubble), i(Icon::Arc, "Stretch", Act::StretchText), i(Icon::Corners, "Fit text", Act::FitText)], out);
        }
        Some(Content::Picture { .. }) => {
            heading(ui, "Picture");
            tiles(ui, app, 2, &[(None, "Save to My Art", Act::SaveToMyArt, false)], out);
        }
        _ => {}
    }
    if app.enabled(&Act::Ungroup) {
        tiles(ui, app, 1, &[i(Icon::Ungroup, "Ungroup", Act::Ungroup)], out);
    }
    // The tools that didn't fit in the row.
    let row = buttons(app).unwrap_or_default();
    let line = app.first_selected().is_some_and(crate::chrome::has_line);
    let rest: Vec<(Icon, Tool)> = [(Icon::Opacity, Tool::Fade), (Icon::LineColor, Tool::Line), (Icon::Wand, Tool::Effects), (Icon::Elements, Tool::Arrange)]
        .into_iter()
        .filter(|(_, t)| !row.contains(&Button::Open(*t)) && (*t != Tool::Line || line))
        .collect();
    if !rest.is_empty() {
        heading(ui, "More tools");
        let list: Vec<_> = rest.iter().map(|(i, t)| (Some(*i), t.name(), true, false)).collect();
        if let Some(k) = cells(ui, app, 4, &list) {
            app.tool = Some(rest[k].1);
        }
    }
}
