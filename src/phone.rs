//! The phone layout, used whenever the window is phone-sized: the page
//! fills the screen, with the project's name, undo and redo along the top
//! and five big buttons along the bottom. Each opens a sheet that comes up
//! from the bottom. Tools for what's selected take the buttons' place
//! (phone_tools.rs). Held sideways there's little height to spare, so the
//! buttons run down the left side and everything opens beside them.

use eframe::egui::{self, Color32, RichText, Sense, Stroke, vec2};

use crate::app::{Act, App};
use crate::fonts::Bold as _;
use crate::icons::{self, Icon};
use crate::theme;

/// Narrower or shorter than this (points) is a phone.
const NARROW: f32 = 700.0;
const SHORT: f32 = 480.0;

pub fn fits(size: egui::Vec2) -> bool {
    size.x < NARROW || size.y < SHORT
}

/// Held sideways? A small upright phone with its keyboard up is also wider
/// than tall, so width alone counts too.
pub fn sideways(ctx: &egui::Context) -> bool {
    let s = ctx.content_rect().size();
    s.x >= 560.0 && s.x > s.y * 1.2
}

/// How wide the buttons' column is, held sideways.
pub const COLUMN: f32 = 76.0;

/// How wide a sheet or panel beside the buttons is, held sideways.
pub fn side_width(ctx: &egui::Context) -> f32 {
    ((ctx.content_rect().width() - COLUMN) * 0.56).min(336.0)
}

/// Lays out `n` big buttons: in a row, or down the side when the phone is
/// held sideways (closer together, then scrolling, when it's very short).
pub fn row_of(ui: &mut egui::Ui, n: usize, mut add: impl FnMut(&mut egui::Ui, usize, egui::Vec2)) {
    if sideways(ui.ctx()) {
        let size = vec2(ui.available_width(), (ui.available_height() / n as f32).floor().clamp(42.0, 60.0));
        egui::ScrollArea::vertical().id_salt("phone-column").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for k in 0..n {
                add(ui, k, size);
            }
        });
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let size = vec2(ui.available_width() / n as f32, 54.0);
            for k in 0..n {
                add(ui, k, size);
            }
        });
    }
}

/// Where the round part of a button in the row goes, above its word.
pub fn pill_in(r: egui::Rect, width: f32) -> egui::Rect {
    let h = (r.height() - 18.0).min(32.0);
    let top = (r.height() - h - 18.0) / 2.0;
    egui::Rect::from_center_size(r.center_top() + vec2(0.0, top + h / 2.0), vec2(width.min(r.width()), h))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Add,
    Text,
    Photos,
    Design,
    More,
}

pub const BUTTONS: [(Sheet, &str, Icon); 5] = [
    (Sheet::Add, "Add", Icon::Plus),
    (Sheet::Text, "Text", Icon::Letter),
    (Sheet::Photos, "Photos", Icon::Picture),
    (Sheet::Design, "Design", Icon::Palette),
    (Sheet::More, "More", Icon::Menu),
];

/// Along the top: the project's name (a menu), undo, redo and Print.
pub fn top_bar(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    ui.horizontal(|ui| {
        ui.set_height(44.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        // the name gets what the four buttons leave
        let room = (ui.available_width() - 4.0 * 48.0).max(80.0);
        let (r, resp) = ui.allocate_exact_size(vec2(room, 44.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 12.0, theme::tones(app.settings.look).button);
        }
        let name = app.path.as_ref().and_then(|p| p.file_stem()).and_then(|s| s.to_str()).unwrap_or("Untitled").to_string();
        let mut job = egui::text::LayoutJob::simple_singleline(name.clone(), egui::FontId::new(16.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room - 40.0);
        let g = ui.painter().layout_job(job);
        let end = r.left() + 10.0 + g.size().x;
        ui.painter().galley(egui::pos2(r.left() + 10.0, r.top() + 4.0), g, pal.text);
        icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(end + 12.0, r.top() + 14.0), vec2(14.0, 14.0)), Icon::ChevronDown, pal.text);
        let (dot, words) = if app.dirty { (Color32::from_rgb(0xE0, 0x9A, 0x1F), "Not saved") } else { (Color32::from_rgb(0x2E, 0xA0, 0x5A), "Saved") };
        ui.painter().circle_filled(egui::pos2(r.left() + 14.0, r.bottom() - 10.0), 3.5, dot);
        ui.painter().text(egui::pos2(r.left() + 23.0, r.bottom() - 10.0), egui::Align2::LEFT_CENTER, words, egui::FontId::proportional(12.5), pal.muted);
        crate::widgets::named(&resp, egui::WidgetType::Button, None, &format!("{name}: project menu"));
        egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(200.0);
            crate::chrome::menus(ui, app, &mut out);
        });
        for (icon, tip, act) in [(Icon::Undo, "Undo", Act::Undo), (Icon::Redo, "Redo", Act::Redo), (Icon::Save, "Save", Act::Save), (Icon::Print, "Print", Act::Print)] {
            if big_button(ui, icon, tip, app.enabled(&act)) {
                out = Some(act);
            }
        }
    });
    out
}

/// An icon with room for a fingertip.
pub fn big_button(ui: &mut egui::Ui, icon: Icon, tip: &str, enabled: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(44.0, 44.0), if enabled { Sense::click() } else { Sense::hover() });
    let v = ui.visuals();
    if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(r, 14.0, v.widgets.active.weak_bg_fill);
    }
    let ink = if enabled { v.text_color() } else { v.weak_text_color().gamma_multiply(0.6) };
    icons::paint(ui.painter(), egui::Rect::from_center_size(r.center(), vec2(22.0, 22.0)), icon, ink);
    crate::widgets::named(&resp, egui::WidgetType::Button, None, tip);
    resp.clicked()
}

/// Along the bottom: five buttons, each opening its sheet.
pub fn bottom_bar(ui: &mut egui::Ui, app: &mut App) {
    let pal = theme::palette(app.settings.look);
    row_of(ui, BUTTONS.len(), |ui, k, size| {
        {
            let (sheet, label, icon) = BUTTONS[k];
            let on = app.sheet == Some(sheet);
            let (r, resp) = ui.allocate_exact_size(size, Sense::click());
            let pill = pill_in(r, 54.0);
            if on {
                ui.painter().rect_filled(pill, 16.0, pal.text);
            }
            icons::paint(ui.painter(), egui::Rect::from_center_size(pill.center(), vec2(22.0, 22.0)), icon, if on { pal.panel } else { pal.text });
            ui.painter().text(r.center_bottom() - vec2(0.0, 2.0), egui::Align2::CENTER_BOTTOM, label, egui::FontId::proportional(12.5), pal.text);
            crate::widgets::named(&resp, egui::WidgetType::Button, Some(on), label);
            if resp.clicked() {
                app.commit_edit();
                app.sheet = if on { None } else { Some(sheet) };
                ui.ctx().data_mut(|d| {
                    d.remove::<usize>(egui::Id::new(MORE));
                    d.remove::<String>(egui::Id::new(MORE));
                });
            }
        }
    });
}

/// The open sheet, over the page and next to the buttons (`bar` is where
/// they are). A tap outside puts it away.
pub fn sheet(ctx: &egui::Context, app: &mut App, bar: egui::Rect) -> Option<Act> {
    let sheet = app.sheet?;
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    let screen = ctx.content_rect();
    let side = sideways(ctx);
    // everything but the buttons
    let above = if side { screen.with_min_x(bar.right()) } else { screen.with_max_y(bar.top()) };
    let mut close = false;
    egui::Area::new(egui::Id::new("phone-shade")).order(egui::Order::Middle).fixed_pos(above.min).show(ctx, |ui| {
        let (r, resp) = ui.allocate_exact_size(above.size(), Sense::click());
        ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(70));
        close = resp.clicked();
    });
    let place = if side {
        above.with_max_x(above.left() + side_width(ctx))
    } else {
        above.with_min_y(above.bottom() - (above.height() * 0.62).max(above.height().min(260.0)))
    };
    let area = egui::Area::new(egui::Id::new("phone-sheet")).order(egui::Order::Middle).fixed_pos(place.min).show(ctx, |ui| {
        let corner = if side { egui::CornerRadius { nw: 0, ne: 22, sw: 0, se: 22 } } else { egui::CornerRadius { nw: 22, ne: 22, sw: 0, se: 0 } };
        egui::Frame::new().fill(pal.panel).corner_radius(corner).stroke(Stroke::new(1.0, theme::tones(app.settings.look).line)).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_width(place.width() - 30.0);
            ui.set_height(place.height() - 22.0);
            ui.horizontal(|ui| {
                let name = BUTTONS.iter().find(|b| b.0 == sheet).map_or("", |b| b.1);
                ui.label(RichText::new(name).size(20.0).bold());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close |= big_button(ui, Icon::Close, "Close", true));
            });
            if sheet == Sheet::Add {
                out = add_things(ui);
            } else if sheet == Sheet::More {
                out = more(ui, app);
            } else {
                let k = match sheet {
                    Sheet::Text => 2,
                    Sheet::Photos => 3,
                    _ => 0,
                };
                out = crate::modern::drawer_body(ui, app, k);
            }
        });
    });
    ctx.move_to_top(area.response.layer_id);
    if out.is_some() || close {
        app.sheet = None;
    }
    out
}

/// Where the More sheet keeps its open subject and the words searched for.
const MORE: &str = "phone-more";

/// The last subject, only here: on a computer these are in the menus.
pub fn settings_tools() -> Vec<(&'static str, Act, &'static str)> {
    vec![
        ("Settings", Act::Settings, "Saving, snapping, margins and more"),
        ("Dark or light", Act::ToggleLook, "Change how PrintCraft looks"),
        ("Show the whole page", Act::Fit, "Fit the page to the screen"),
        ("Guidelines", Act::ToggleGuides, "Show or hide the lines things snap to"),
        ("Help", Act::HelpTopics, "How to do things"),
        ("About PrintCraft", Act::About, "Version and thanks"),
    ]
}

/// Every tool, by subject: tiles first, then that subject's tools. Or type
/// to find one.
fn more(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let mut out = None;
    let key = egui::Id::new(MORE);
    let mut words: String = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
    crate::widgets::search(ui, &mut words, "Find a tool", ui.available_width());
    ui.ctx().data_mut(|d| d.insert_temp(key, words.clone()));
    ui.add_space(8.0);
    let mut subjects = crate::chrome::sections();
    subjects.push(crate::chrome::Section {
        title: "Settings & Help",
        icon: Icon::Settings,
        tools: settings_tools(),
    });
    // One tool on a line; when it can't be used yet, what to do first.
    let line = |ui: &mut egui::Ui, app: &App, hue: usize, label: &str, tip: &str, act: &Act| {
        let why = app.why_disabled(act);
        ui.add_enabled_ui(why.is_none(), |ui| crate::modern::tile(ui, crate::chrome::tool_icon(label), theme::HUES[hue % 5], label.trim_end_matches("..."), &why.unwrap_or(tip).replace("Click", "Tap").replace("your computer", "this device"))).inner
    };
    let find = words.trim().to_lowercase();
    if !find.is_empty() {
        egui::ScrollArea::vertical().id_salt("phone-find").auto_shrink([false, false]).show(ui, |ui| {
            let mut any = false;
            for (k, s) in subjects.iter().enumerate() {
                for (label, act, tip) in &s.tools {
                    let all = format!("{label} {tip} {}", s.title).to_lowercase();
                    if find.split_whitespace().all(|w| all.contains(w)) {
                        any = true;
                        if line(ui, app, k, label, tip, act) {
                            out = Some(act.clone());
                        }
                    }
                }
            }
            if !any {
                crate::widgets::hint(ui, "No tool has those words. Try another, like \u{201c}shadow\u{201d} or \u{201c}envelope\u{201d}.");
            }
        });
        return out;
    }
    let open: Option<usize> = ui.ctx().data(|d| d.get_temp(key));
    let Some((k, s)) = open.and_then(|k| Some((k, subjects.get(k)?))) else {
        egui::ScrollArea::vertical().id_salt("phone-subjects").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let list: Vec<_> = subjects.iter().map(|s| (Some(s.icon), s.title, true, false)).collect();
            if let Some(k) = crate::phone_tools::cells(ui, app, 3, &list) {
                ui.ctx().data_mut(|d| d.insert_temp(key, k));
            }
        });
        return None;
    };
    ui.horizontal(|ui| {
        if big_button(ui, Icon::ChevronLeft, "Back", true) {
            ui.ctx().data_mut(|d| d.remove::<usize>(key));
        }
        ui.label(RichText::new(s.title).size(17.0).bold());
    });
    egui::ScrollArea::vertical().id_salt(("phone-subject", k)).auto_shrink([false, false]).show(ui, |ui| {
        for (label, act, tip) in &s.tools {
            if line(ui, app, k, label, tip, act) {
                out = Some(act.clone());
            }
        }
    });
    out
}

fn add_things(ui: &mut egui::Ui) -> Option<Act> {
    let mut out = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (icon, label, sub, act) in [
            (Icon::TextBox, "Text box", "Words you can type", Act::TextBox),
            (Icon::Letter, "Headline", "Big decorative title", Act::Headline),
            (Icon::Picture, "Picture", "From this device", Act::PictureFromFile),
            (Icon::Shapes, "Shape", "28 shapes, from stars to clouds", Act::MoreShapes),
            (Icon::Table, "Table", "Rows and columns to type in", Act::InsertTable),
            (Icon::Line, "Line", "A straight line", Act::Line),
            (Icon::Border, "Border", "16 page borders you can adjust", Act::Borders),
            (Icon::Flourish, "Flourish", "Swirls, dividers and vines", Act::Ornaments),
            (Icon::Seal, "Seal", "An award seal", Act::Seal),
            (Icon::Signature, "Signature", "Your name in handwriting", Act::Signature),
            (Icon::AddPage, "Page", "Another page or panel", Act::AddPanel),
        ] {
            if crate::modern::tile(ui, icon, theme::HUES[1], label, sub) {
                out = Some(act);
            }
        }
    });
    out
}
