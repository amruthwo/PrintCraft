//! The "Modern" layout: a slim rail of big labeled buttons on the left
//! that opens a drawer of choices, and one context bar that shows only
//! what fits what's selected.

use eframe::egui::{self, RichText, Sense, vec2};

use crate::app::{Act, App};
use crate::fonts::Bold as _;
use crate::icons::{self, Icon};
use crate::model::*;
use crate::theme;

const RAIL: [(&str, Icon); 9] = [
    ("Design", Icon::Grid),
    ("Elements", Icon::Elements),
    ("Text", Icon::Letter),
    ("Photos", Icon::Picture),
    ("My Art", Icon::Heart),
    ("Draw", Icon::Pencil),
    ("Effects", Icon::Wand),
    ("Print", Icon::Print),
    ("All Tools", Icon::Menu),
];

/// The Modern layout's one top bar: Menu, the project's name, search,
/// undo and redo, light or dark, Share and Print.
pub fn top_bar(ui: &mut egui::Ui, app: &mut App, icon: Option<&egui::TextureHandle>) -> Option<Act> {
    use crate::widgets as w;
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    let bar = ui.max_rect();
    let handle = ui.interact(bar, egui::Id::new("titlebar-move"), Sense::CLICK | Sense::DRAG); // not a Tab stop
    if handle.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if handle.double_clicked() {
        let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    }
    ui.horizontal(|ui| {
        ui.set_height(48.0);
        ui.spacing_mut().item_spacing.x = 10.0;
        if let Some(t) = icon {
            ui.add(egui::Image::new(t).fit_to_exact_size(vec2(30.0, 30.0)));
        }
        // every menu, in one pop-up
        let menu = w::icon_text_button(ui, Icon::Menu, "Menu").on_hover_text("Every menu: File, Edit, View and the rest");
        egui::Popup::from_toggle_button_response(&menu).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(180.0);
            crate::chrome::menus(ui, app, &mut out);
        });
        // the project's name, with its kind, paper and whether it's saved
        let name = app.path.as_ref().and_then(|p| p.file_stem()).and_then(|s| s.to_str()).unwrap_or("Untitled").to_string();
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(4.0);
            ui.label(RichText::new(name).bold().size(15.5));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(RichText::new(format!("{} · {}", app.doc.kind.label(), crate::chrome::paper_name(app))).size(13.0).color(pal.muted));
                let (d, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(d.center(), 3.5, if app.dirty { egui::Color32::from_rgb(0xE0, 0x9A, 0x1F) } else { egui::Color32::from_rgb(0x2E, 0xA0, 0x5A) });
                ui.label(RichText::new(if app.dirty { "Not saved" } else { "Saved" }).size(13.0).color(pal.muted));
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::chrome::window_buttons(ui, &pal);
            ui.add_space(4.0);
            if ui.add_enabled_ui(app.enabled(&Act::Print), |ui| w::primary_icon(ui, Icon::Print, "Print")).inner.on_hover_text("Print (Ctrl+P)").clicked() {
                out = Some(Act::Print);
            }
            let share = w::icon_text_button(ui, Icon::Share, "Share").on_hover_text("Save it to email, text or post");
            egui::Popup::from_toggle_button_response(&share).show(|ui| {
                ui.set_min_width(200.0);
                for (l, a) in [("Save as PDF…", Act::SavePdf), ("Save as Picture…", Act::ExportPicture)] {
                    if ui.add(egui::Button::new(l).frame(false)).clicked() {
                        out = Some(a);
                        ui.close();
                    }
                }
            });
            let (look_icon, tip) = if app.settings.look == theme::Look::Light { (Icon::Moon, "Switch to dark mode") } else { (Icon::Sun, "Switch to light mode") };
            if icons::button(ui, look_icon, tip, true).clicked() {
                out = Some(Act::ToggleLook);
            }
            for (ic, tip, act) in [(Icon::Redo, "Redo (Ctrl+Y)", Act::Redo), (Icon::Undo, "Undo (Ctrl+Z)", Act::Undo)] {
                if icons::button(ui, ic, tip, app.enabled(&act)).clicked() {
                    out = Some(act);
                }
            }
            ui.add_space(8.0);
            // search in the middle, as wide as there is room for
            let room = (ui.available_width() - 24.0).clamp(220.0, 560.0);
            crate::chrome::search_box(ui, app, &mut out, room, "Search pictures, tools, menus, help");
        });
    });
    out
}

pub fn rail(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    // In a short window the entries move closer together, so Settings
    // still fits at the foot.
    let room = ui.available_height() - 16.0;
    let h = (room / (RAIL.len() + 1) as f32 - 4.0).clamp(54.0, 66.0);
    ui.add_space(6.0);
    for (i, (label, icon)) in RAIL.iter().enumerate() {
        let on = app.modern_drawer == Some(i);
        if rail_item(ui, app, label, *icon, on, "", h) {
            app.modern_drawer = if on { None } else { Some(i) };
        }
        ui.add_space(4.0);
    }
    // Settings, at the foot of the rail; lit while its window is open.
    let mut out = None;
    ui.add_space((ui.available_height() - h - 10.0).max(0.0));
    let open = app.dialogs.iter().any(|d| matches!(d, crate::dialogs::Dialog::Settings));
    if rail_item(ui, app, "Settings", Icon::Settings, open, "Look, layout, saving and more", h) && !open {
        out = Some(Act::Settings);
    }
    out
}

/// One entry in the rail: its icon on a pill (filled when it's the one
/// chosen), its name below. Returns whether it was clicked.
fn rail_item(ui: &mut egui::Ui, app: &App, label: &str, icon: Icon, on: bool, tip: &str, height: f32) -> bool {
    let pal = theme::palette(app.settings.look);
    let t = theme::tones(app.settings.look);
    let (r, resp) = ui.allocate_exact_size(vec2(72.0, height), Sense::click());
    // the chosen one: a pill in the text color behind its icon
    let pill = egui::Rect::from_center_size(r.center_top() + vec2(0.0, 20.0), vec2(56.0, 34.0));
    if on {
        ui.painter().rect_filled(pill, 17.0, pal.text);
    } else if resp.hovered() {
        ui.painter().rect_filled(pill, 17.0, t.button);
    }
    icons::paint(ui.painter(), egui::Rect::from_center_size(pill.center(), vec2(22.0, 22.0)), icon, if on { pal.panel } else { pal.text });
    let font = if on { egui::FontId::new(13.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())) } else { egui::FontId::proportional(13.0) };
    ui.painter().text(r.center_bottom() - vec2(0.0, (height - 54.0).clamp(1.0, 6.0)), egui::Align2::CENTER_BOTTOM, label, font, pal.text);
    crate::widgets::named(&resp, egui::WidgetType::Button, Some(on), label);
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    resp.clicked()
}

/// One choice in a drawer: a tinted square with its icon, then its name
/// and what it does.
pub(crate) fn tile(ui: &mut egui::Ui, icon: Icon, hue: egui::Color32, label: &str, sub: &str) -> bool {
    let look = if ui.visuals().dark_mode { theme::Look::Dark } else { theme::Look::Light };
    let pal = theme::palette(look);
    let t = theme::tones(look);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 14.0, if resp.is_pointer_button_down_on() { t.button_hover } else { t.button });
    }
    let (fill, ink) = theme::chip_colors(look, hue);
    let sq = egui::Rect::from_min_size(r.left_top() + vec2(8.0, 8.0), vec2(42.0, 42.0));
    ui.painter().rect_filled(sq, 12.0, fill);
    icons::paint(ui.painter(), sq.shrink(10.0), icon, ink);
    ui.painter().text(r.left_top() + vec2(62.0, 11.0), egui::Align2::LEFT_TOP, label, egui::FontId::new(15.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.text);
    // a long description ends in "…" at the tile's edge
    let mut job = egui::text::LayoutJob::simple_singleline(sub.to_string(), egui::FontId::proportional(13.0), pal.muted);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 70.0);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(r.left_top() + vec2(62.0, 31.0), g, pal.muted);
    ui.add_space(2.0);
    resp.clicked()
}

pub fn drawer(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let Some(k) = app.modern_drawer else { return None };
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(RAIL[k].0).size(24.0).bold());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, Icon::ChevronLeft, "Close this panel", true).clicked() {
                app.modern_drawer = None;
            }
        });
    });
    ui.add_space(8.0);
    drawer_body(ui, app, k)
}

/// What's in drawer `k` (see RAIL), without its title.
pub fn drawer_body(ui: &mut egui::Ui, app: &mut App, k: usize) -> Option<Act> {
    let mut out = None;
    if k == 3 {
        // Search straight from here: one step to Google Images.
        let r = crate::widgets::search(ui, &mut app.picture_words, "Find pictures online", ui.available_width());
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !app.picture_words.trim().is_empty() {
            out = Some(Act::SearchPictures(app.picture_words.clone()));
        }
        ui.add_space(10.0);
    }
    if k == 8 {
        // Everything, as in the Classic tool panel.
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(a) = crate::chrome::all_tools(ui, app) {
                out = Some(a);
            }
        });
        return out;
    }
    let hue = theme::HUES[k % theme::HUES.len()];
    let mut shape_pick: Option<Act> = None;
    let mut t = |ui: &mut egui::Ui, l: &str, s: &str, a: Act| {
        if tile(ui, crate::chrome::tool_icon(l), hue, l, s) {
            out = Some(a);
        }
    };
    let list = egui::ScrollArea::vertical().show(ui, |ui| match k {
        0 => {
            t(ui, "New design", "Card, sign, banner, label and more", Act::NewProject);
            t(ui, "New tab", "Another project side by side", Act::NewTab);
            t(ui, "Open", "A saved or older project", Act::Open);
            t(ui, "Page color", "Background color for this page", Act::Backdrop);
            t(ui, "Page gradient", "Colors that blend across the page", Act::PageGradient);
            t(ui, "Add a page", "Another page or panel", Act::AddPanel);
        }
        1 => {
            t(ui, "Shapes", "28 shapes, from stars to clouds", Act::MoreShapes);
            t(ui, "Borders", "16 page borders you can adjust", Act::Borders);
            t(ui, "Seal", "An award seal", Act::Seal);
            t(ui, "Number", "A number in a circle", Act::Number);
            t(ui, "Line", "A straight line", Act::Line);
            t(ui, "Table", "Rows and columns to type in", Act::InsertTable);
        }
        2 => {
            t(ui, "Add a headline", "Big decorative title", Act::Headline);
            t(ui, "Add a text box", "Words you can type", Act::TextBox);
            t(ui, "Text in a shape", "Words that follow a shape", Act::TextInShape);
            t(ui, "Add a table", "Rows and columns to type in", Act::InsertTable);
            t(ui, "Signature", "Your name in handwriting", Act::Signature);
            t(ui, "Initial capital", "A fancy first letter", Act::InitialCap);
            t(ui, "More fonts", "Free fonts online", Act::GetFonts);
        }
        3 => {
            t(ui, "Google Images", "Find photos and clip art", Act::Gallery(1));
            t(ui, if app.phone { "From this device" } else { "From my computer" }, "A picture file", Act::PictureFromFile);
            t(ui, "Create with AI", "Describe it, get a picture", Act::AiPictures);
        }
        4 => {
            t(ui, "My Art", "Pictures you saved", Act::MyArt);
            t(ui, "Save selected picture", "Keep it for later", Act::SaveToMyArt);
            if ui.button("Open the My Art folder").clicked() {
                crate::library::open_folder();
            }
        }
        5 => {
            // the shapes as a grid of tiles
            let look = app.settings.look;
            let tn = theme::tones(look);
            let (fill, ink) = theme::chip_colors(look, hue);
            let side = ((ui.available_width() - 16.0) / 3.0).floor().max(70.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for o in [Outline::Rectangle, Outline::Ellipse, Outline::Star, Outline::Heart, Outline::Arrow, Outline::Cloud, Outline::Lightning] {
                    let (r, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
                    ui.painter().rect_filled(r, 16.0, if resp.hovered() { tn.button_hover } else { fill });
                    let icon = match o {
                        Outline::Rectangle => Icon::Rectangle,
                        Outline::Ellipse => Icon::Oval,
                        Outline::Star => Icon::Star,
                        Outline::Heart => Icon::Heart,
                        Outline::Arrow => Icon::Arrow,
                        Outline::Cloud => Icon::Cloud,
                        Outline::Lightning => Icon::Lightning,
                        _ => crate::chrome::tool_icon(o.label()),
                    };
                    icons::paint(ui.painter(), egui::Rect::from_center_size(r.center() - vec2(0.0, 8.0), vec2(30.0, 30.0)), icon, ink);
                    ui.painter().text(r.center_bottom() - vec2(0.0, 10.0), egui::Align2::CENTER_BOTTOM, o.label().split_whitespace().next().unwrap_or(""), egui::FontId::proportional(13.0), ink);
                    if resp.on_hover_text(format!("Add a {}", o.label().to_lowercase())).clicked() {
                        shape_pick = Some(Act::Shape(o));
                    }
                }
            });
            ui.add_space(10.0);
            t(ui, "Draw a Line", "A straight line", Act::Line);
            t(ui, "More Shapes...", "28 shapes, from stars to clouds", Act::MoreShapes);
        }
        6 => {
            t(ui, "Shadow", "A shadow behind it", Act::Shadow);
            t(ui, "Glow", "A soft glow around it", Act::Glow);
            t(ui, "Frame", "An outline around it", Act::Frame);
            t(ui, "Gradient", "Colors that blend into each other", Act::Gradient);
            t(ui, "Photo Editor", "Crop, color, cut out, remove background", Act::Photo(0));
        }
        _ => {
            t(ui, "Print", "Printer, copies, quality", Act::Print);
            t(ui, "Preview", "See it before printing", Act::PrintPreview);
            t(ui, "Save as PDF", "To email or print elsewhere", Act::SavePdf);
            t(ui, "Save as picture", "PNG or JPEG", Act::ExportPicture);
        }
    });
    crate::phone::scrolled(ui, &list);
    if shape_pick.is_some() {
        out = shape_pick;
    }
    out
}
