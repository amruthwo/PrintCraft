//! More pop-up windows: settings, help, tabs and pages, save reminders,
//! recovery, shapes, borders, signatures, AI pictures and printing.

use crate::fonts::Bold as _;
use eframe::egui::{self, Color32, RichText, TextureHandle};

use crate::app::{Act, App};
use crate::dialogs::{Dialog, window};
use crate::export::PrintOptions;
use crate::model::*;

pub struct BorderState {
    pub style: u8,
    pub line: Rgba,
    pub fill: Rgba,
    pub thickness: f32,
    pub inset: f32,
    pub previews: Vec<Option<TextureHandle>>,
    /// On a phone: which tab is open, whether it has looked at the page's
    /// border yet, and whether this touch already has its undo step.
    pub tab: usize,
    pub looked: bool,
    pub touched: bool,
}

pub struct PrintState {
    pub opts: PrintOptions,
    pub printers: Vec<String>,
    pub which: u8,
    pub range: String,
    pub quality: u8,
    pub pages: Vec<TextureHandle>,
    pub at: usize,
    pub preview_key: Option<PrintOptions>,
    pub zoom: f32,
}

pub struct AiState {
    pub prompt: String,
    pub key: String,
    pub provider: String,
    pub job: Option<crate::ai::Slot>,
    pub error: Option<String>,
}

pub struct SignatureState {
    pub name: String,
    pub family: String,
    pub size: f32,
    pub color: Rgba,
}

impl Dialog {
    pub fn borders() -> Self {
        Dialog::Borders(Box::new(BorderState { style: 0, line: Rgba::hex("#2f6fb0"), fill: Rgba::hex("#f2b631"), thickness: 18.0, inset: 0.25, previews: Vec::new(), tab: 0, looked: false, touched: false }))
    }
    pub fn ai() -> Self {
        Dialog::Ai(Box::new(AiState { prompt: String::new(), key: String::new(), provider: String::new(), job: None, error: None }))
    }
    pub fn print_window(preview_first: bool) -> Self {
        Dialog::PrintPro(Box::new(PrintState {
            opts: PrintOptions::default(),
            printers: crate::export::printers(),
            which: 0,
            range: String::new(),
            quality: 1,
            pages: Vec::new(),
            at: 0,
            preview_key: None,
            zoom: 1.0,
        }))
    }
    pub fn signature() -> Self {
        Dialog::Signature(Box::new(SignatureState { name: "Your Name".into(), family: crate::fonts::SCRIPT_FAMILY.into(), size: 32.0, color: Rgba::hex("#1d3f8a") }))
    }
}

fn preview_of(app: &App, ctx: &egui::Context, item: &Item, ppi: f32, name: String) -> Option<TextureHandle> {
    let r = crate::raster::render_item(item, &app.doc, &app.fonts, &app.pics, ppi)?;
    let rgba = crate::raster::pixmap_to_rgba(&r.pixmap);
    Some(ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([r.pixmap.width() as usize, r.pixmap.height() as usize], &rgba), egui::TextureOptions::LINEAR))
}

/// Shows the windows this module owns. Returns None for other dialogs.
pub fn show(ctx: &egui::Context, app: &mut App, d: &mut Dialog, acts: &mut Vec<Act>) -> Option<bool> {
    let mut open = true;
    let mut close = false;
    match d {
        Dialog::Help { query } => {
            window("Help Topics").open(&mut open).default_size([560.0, 520.0]).show(ctx, |ui| {
                crate::widgets::search(ui, query, "What do you need help with?", ui.available_width());
                ui.add_space(10.0);
                let q = query.to_lowercase();
                let words: Vec<&str> = q.split_whitespace().collect();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut any = false;
                    for (title, body) in crate::help::topics(app.phone) {
                        let text = format!("{title} {body}").to_lowercase();
                        if words.iter().all(|w| text.contains(w)) {
                            any = true;
                            egui::CollapsingHeader::new(RichText::new(title).bold().size(15.0)).default_open(!words.is_empty()).show(ui, |ui| {
                                ui.label(body);
                            });
                        }
                    }
                    if !any {
                        ui.add_space(20.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("No help topic matches").size(16.0).bold());
                            ui.label(RichText::new("Try fewer or different words.").color(ui.visuals().weak_text_color()));
                        });
                    }
                });
            });
        }
        Dialog::Settings => settings(ctx, app, &mut open),
        Dialog::Components(st) => component_sheet(ctx, app, st, &mut open),
        #[cfg(not(target_arch = "wasm32"))]
        Dialog::DropOnPicture { drop, target, at, remember } => {
            let mut choice = None;
            window("Picture dropped on a picture").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
                crate::phone::set_width(ui, 420.0);
                ui.label("You let go of a picture on top of one that's already on the page.");
                ui.add_space(12.0);
                if crate::widgets::choice_card(ui, crate::icons::Icon::Replace, "Swap the pictures", "The new one takes the old one's place, size and frame").clicked() {
                    choice = Some(crate::model::DropOnPicture::Swap);
                }
                if crate::widgets::choice_card(ui, crate::icons::Icon::Plus, "Add it separately", "Both stay; the new one goes on top, where you let go").clicked() {
                    choice = Some(crate::model::DropOnPicture::Add);
                }
                ui.add_space(10.0);
                crate::widgets::check(ui, remember, "Do this every time in this design");
                hint(ui, "You can change this later in Settings, under Pictures.");
            });
            if let Some(c) = choice {
                if *remember {
                    app.doc.drop_on_picture = Some(c);
                    app.dirty = true;
                }
                let d = std::mem::take(&mut **drop);
                let swap = (c == crate::model::DropOnPicture::Swap).then_some(*target);
                app.finish_drop(d, *at, swap, ctx);
                close = true;
            }
        }
        Dialog::RenameTab { index, name } | Dialog::RenamePage { index, name } => {
            let page = matches!(d, Dialog::RenamePage { .. });
            let (index, name) = match d {
                Dialog::RenameTab { index, name } | Dialog::RenamePage { index, name } => (*index, name),
                _ => unreachable!(),
            };
            let mut ok = false;
            window(if page { "Rename Page" } else { "Rename Tab" }).open(&mut open).resizable(false).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(name).desired_width(ui.available_width().min(340.0)));
                r.request_focus();
                ok = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let (yes, no) = crate::widgets::footer_end(ui, "Rename", !name.trim().is_empty(), Some("Cancel"), |_| {});
                ok |= yes;
                close |= no;
            });
            if ok {
                if page {
                    if index < app.doc.panels.len() {
                        app.checkpoint();
                        app.doc.panels[index].name = name.clone();
                    }
                } else {
                    app.rename_tab(index, name.clone());
                }
                close = true;
            }
        }
        Dialog::ConfirmCloseTab(i) => {
            let i = *i;
            let name = app.tab_views().get(i).map(|t| t.0.clone()).unwrap_or_default();
            window("Save changes?").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
                ui.label(format!("“{name}” has changes that aren't saved yet."));
                let mut dont = false;
                let (save, cancel) = crate::widgets::footer_end(ui, "Save", true, Some("Cancel"), |ui| {
                    dont = crate::widgets::tertiary(ui, "Don't Save").clicked();
                });
                if save {
                    app.switch_tab(i);
                    app.save(ctx, false);
                    if !app.dirty {
                        app.close_tab(app.active);
                    } else if app.saving.is_some() {
                        app.close_when_saved = true;
                    }
                    close = true;
                }
                if dont {
                    app.close_tab(i);
                    close = true;
                }
                close |= cancel;
            });
        }
        Dialog::ConfirmQuit => {
            let unsaved = app.unsaved();
            window("Save before closing?").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
                ui.label("These projects have changes that aren't saved yet:");
                for n in &unsaved {
                    ui.label(RichText::new(format!("  •  {n}")).bold());
                }
                hint(ui, "PrintCraft also keeps a safety copy, offered back next time if you don't save.");
                let mut without = false;
                let (save_all, cancel) = crate::widgets::footer_end(ui, "Save All", true, Some("Cancel"), |ui| {
                    without = crate::widgets::tertiary(ui, "Close Without Saving").clicked();
                });
                close |= cancel;
                {
                    if save_all {
                        for i in 0..app.tabs.len() {
                            app.switch_tab(i);
                            if app.dirty {
                                app.save(ctx, false);
                            }
                        }
                        if app.unsaved().is_empty() {
                            app.quit = true;
                        }
                        close = true;
                    }
                    if without {
                        for t in &app.tabs {
                            crate::recovery::forget(t.recovery_id);
                        }
                        crate::recovery::forget(app.recovery_id);
                        app.quit = true;
                        close = true;
                    }
                }
            });
        }
        Dialog::Recover(list) => {
            let mut done = false;
            window("Bring back your work?").open(&mut open).resizable(false).show(ctx, |ui| {
                ui.label(if crate::platform::in_app() { "These projects weren't saved when you left. PrintCraft kept them for you:" } else { "PrintCraft didn't close normally last time. These projects were saved for you:" });
                let mut restore = None;
                let mut discard = None;
                ui.add_space(8.0);
                for (k, (id, name, doc)) in list.iter().enumerate() {
                    let t = crate::theme::tones(app.settings.look);
                    egui::Frame::new().fill(t.button).corner_radius(14.0).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                        crate::phone::set_width(ui, 440.0);
                        let end = crate::widgets::button_width(ui, "Bring Back", false, false) + crate::widgets::button_width(ui, "Throw Away", false, false).max(80.0) + ui.spacing().item_spacing.x;
                        crate::widgets::row_with_end(ui, end, |ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(name).bold());
                                ui.label(RichText::new(doc.kind.label()).color(ui.visuals().weak_text_color()));
                            });
                        }, |ui| {
                            if ui.button("Bring Back").clicked() {
                                restore = Some(k);
                            }
                            if crate::widgets::tertiary(ui, "Throw Away").clicked() {
                                discard = Some((k, *id));
                            }
                        });
                    });
                    ui.add_space(6.0);
                }
                if let Some(k) = restore {
                    let (id, name, doc) = list.remove(k);
                    app.open_tab(doc, None, true);
                    app.rename_tab(app.active, format!("{name} (recovered)"));
                    crate::recovery::forget(id);
                }
                if let Some((k, id)) = discard {
                    list.remove(k);
                    crate::recovery::forget(id);
                }
                if crate::widgets::footer_end(ui, "Bring Back All", true, None, |_| {}).0 {
                    for (id, name, doc) in list.drain(..) {
                        app.open_tab(doc, None, true);
                        app.rename_tab(app.active, format!("{name} (recovered)"));
                        crate::recovery::forget(id);
                    }
                }
                done = list.is_empty();
            });
            close |= done;
        }
        Dialog::Shapes => {
            let mut pick = None;
            window("Shapes").open(&mut open).default_size([520.0, 520.0]).show(ctx, |ui| {
                let is_text = matches!(app.first_selected().map(|i| &i.content), Some(Content::Text { .. }));
                hint(ui, if is_text { "Pick a shape for the selected text; the words will follow it." } else { if app.phone { "Tap a shape to put it on the page." } else { "Click a shape to put it on the page." } });
                ui.add_space(8.0);
                let fill = app.fill_color;
                let line = app.line_color;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let tile = crate::phone::tile_width(ui, 96.0);
                        for o in Outline::ALL {
                            let key = egui::Id::new(("shape-prev", o.label(), fill.0, fill.1, fill.2));
                            let tex: Option<TextureHandle> = ui.ctx().data(|d| d.get_temp(key)).or_else(|| {
                                let mut it = Item::new(0, Frame::new(0.0, 0.0, 0.7, 0.7), Content::Shape { outline: o });
                                it.fill = if fill.is_clear() { Rgba::hex("#2f8fd8") } else { fill };
                                it.stroke = line;
                                it.stroke_pt = 1.5;
                                let t = preview_of(app, ctx, &it, 100.0, format!("shape-{}", o.label()));
                                if let Some(t) = &t {
                                    ui.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
                                }
                                t
                            });
                            let (r, resp) = ui.allocate_exact_size(egui::vec2(tile, 104.0), egui::Sense::click());
                            let v = ui.visuals();
                            crate::widgets::chosen_tile(ui, r, 14.0, false, resp.hovered());
                            if let Some(t) = tex {
                                ui.painter().image(t.id(), egui::Rect::from_center_size(r.center_top() + egui::vec2(0.0, 42.0), egui::vec2(70.0, 70.0)), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            ui.painter().text(r.center_bottom() - egui::vec2(0.0, 6.0), egui::Align2::CENTER_BOTTOM, o.label(), egui::FontId::proportional(11.5), v.text_color());
                            if resp.clicked() {
                                pick = Some((o, is_text));
                            }
                        }
                    });
                });
            });
            if let Some((o, is_text)) = pick {
                // one is all most people came for
                open = false;
                if is_text {
                    app.checkpoint();
                    let ids = app.selected.clone();
                    for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
                        if let Content::Text { shape, .. } = &mut it.content {
                            *shape = Some(o);
                            if it.fill.is_clear() {
                                it.fill = Rgba::WHITE;
                            }
                        }
                    }
                } else {
                    acts.push(Act::Shape(o));
                }
            }
        }
        Dialog::Borders(b) => borders(ctx, app, b, &mut open),
        Dialog::Signature(s) => {
            let mut add = false;
            window("Signature").open(&mut open).resizable(false).show(ctx, |ui| {
                crate::phone::set_width(ui, 440.0);
                let look = TextLook { family: s.family.clone(), size: s.size, color: s.color, ..Default::default() };
                let it = Item::new(0, Frame::new(0.0, 0.0, 4.0, s.size / 72.0 * 1.6 + 0.1), Content::Text { text: s.name.clone(), look, shape: None, fit: false, runs: Vec::new() });
                let t = crate::theme::tones(app.settings.look);
                egui::Frame::new().fill(t.button).corner_radius(16.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        egui::Frame::new().fill(Color32::WHITE).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                            match preview_of(app, ctx, &it, 90.0, "sig-preview".into()) {
                                Some(t) => {
                                    ui.add(egui::Image::new(&t).max_width(ui.available_width().min(380.0)).max_height(110.0));
                                }
                                None => {
                                    ui.allocate_space(egui::vec2(ui.available_width().min(380.0), 60.0));
                                }
                            }
                        });
                    });
                });
                ui.add_space(14.0);
                let wide = if app.phone { (ui.available_width() - 125.0).min(300.0) } else { 300.0 };
                egui::Grid::new("signature-rows").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(wide));
                    ui.end_row();
                    ui.label("Handwriting");
                    egui::ComboBox::from_id_salt("sigfont").selected_text(s.family.clone()).width(wide).show_ui(ui, |ui| {
                        let script_like = ["script", "hand", "brush", "signature", "pacifico", "satisfy", "allura", "vibes", "cursive", "caveat", "kalam", "sacramento", "parisienne", "tangerine", "z003", "chancery"];
                        for f in app.fonts.families() {
                            let l = f.to_lowercase();
                            if script_like.iter().any(|k| l.contains(k))
                                && ui.selectable_label(f == s.family, &f).clicked()
                            {
                                s.family = f;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Size");
                    crate::widgets::slider(ui, &mut s.size, 14.0..=72.0, |s| s.suffix(" pt"));
                    ui.end_row();
                    ui.label("Ink");
                    crate::dialogs::color_only(ui, &mut app.settings, &mut app.eyedropper, "Ink", &mut s.color);
                    ui.end_row();
                });
                hint(ui, "More handwriting: Online › Online Fonts (try Great Vibes, Pacifico, Satisfy or Allura).");
                add = crate::widgets::footer_end(ui, "Add to Page", !s.name.trim().is_empty(), None, |_| {}).0;
            });
            if add {
                let look = TextLook { family: s.family.clone(), size: s.size, color: s.color, ..Default::default() };
                let h = s.size / 72.0 * 1.6 + 0.1;
                app.add_item(4.0, h, Content::Text { text: s.name.clone(), look, shape: None, fit: false, runs: Vec::new() });
                close = true;
            }
        }
        Dialog::Ai(a) => ai_window(ctx, app, a, &mut open),
        Dialog::Shortcuts => shortcuts(ctx, app, &mut open, &mut close),
        Dialog::PrintPro(p) => print_window(ctx, app, p, &mut open, &mut close),
        _ => return None,
    }
    Some(open && !close)
}

/// Settings: sections down the left, each setting in its own card with a
/// line saying what it does.
fn settings(ctx: &egui::Context, app: &mut App, open: &mut bool) {
    use crate::icons::Icon;
    let desktop = !crate::platform::WEB;
    let sections: Vec<(Icon, &str)> = [
        (Icon::Sun, "Look"),
        (Icon::New, "Pages"),
        (Icon::Wand, "Lining Up"),
        (Icon::Save, "Safety"),
        (Icon::Picture, "Pictures"),
        (Icon::Cloud, "Updates"),
        (Icon::Help, "Troubleshooting"),
    ]
    .into_iter()
    .filter(|(_, n)| match *n { "Updates" => crate::update::wanted_here(), "Troubleshooting" => desktop, _ => true })
    .collect();
    app.settings_section = app.settings_section.min(sections.len() - 1);
    let pal = crate::theme::palette(app.settings.look);
    window("Settings").open(open).default_size([780.0, 540.0]).show(ctx, |ui| {
        let mut changed = false;
        let mut refit = false;
        let mut check_now = false;
        if crate::phone::narrow(ui) {
            ui.horizontal_wrapped(|ui| {
                for (k, (_, name)) in sections.iter().enumerate() {
                    if crate::widgets::chip(ui, name, app.settings_section == k).clicked() {
                        app.settings_section = k;
                    }
                }
            });
            ui.add_space(8.0);
        } else {
        egui::Panel::left("settings-sections").resizable(false).exact_size(196.0).show(ui, |ui| {
            ui.add_space(4.0);
            for (k, (icon, name)) in sections.iter().enumerate() {
                if crate::widgets::nav_item(ui, *icon, name, app.settings_section == k).clicked() {
                    app.settings_section = k;
                }
            }
        });
        }
        let section = sections[app.settings_section].1;
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(2.0);
                ui.label(RichText::new(section).size(22.0).bold());
                ui.add_space(10.0);
                let s = &mut app.settings;
                match section {
                    "Look" => {
                        card(ui, "Light or dark", "How PrintCraft's own windows look. Your projects always print in their real colors.", |ui| {
                            changed |= crate::widgets::switch(ui, &mut s.follow_system, "Same as my computer").changed();
                            ui.add_enabled_ui(!s.follow_system, |ui| {
                                ui.horizontal(|ui| {
                                    let mut look = s.look;
                                    changed |= crate::widgets::radio_value(ui, &mut look, crate::theme::Look::Light, "Light").changed();
                                    ui.add_space(12.0);
                                    changed |= crate::widgets::radio_value(ui, &mut look, crate::theme::Look::Dark, "Dark").changed();
                                    if look != s.look {
                                        s.look = look;
                                        crate::theme::apply(ctx, look);
                                    }
                                });
                            });
                        });
                        card(ui, "Accent color", "The color of the open section, the selected buttons and the main buttons.", |ui| {
                            ui.horizontal(|ui| {
                                let w = ((ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0).min(76.0);
                                for a in crate::theme::Accent::ALL {
                                    let (on_light, on_dark) = a.colors();
                                    let color = if s.look == crate::theme::Look::Light { on_light } else { on_dark };
                                    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 64.0), egui::Sense::click());
                                    let chosen = s.accent == a;
                                    if resp.hovered() || chosen {
                                        ui.painter().rect_filled(r, 10.0, ui.visuals().widgets.hovered.weak_bg_fill);
                                    }
                                    let dot = r.center_top() + egui::vec2(0.0, 22.0);
                                    ui.painter().circle_filled(dot, 15.0, color);
                                    if chosen {
                                        ui.painter().circle_stroke(dot, 19.0, egui::Stroke::new(2.0, color));
                                        crate::icons::paint(ui.painter(), egui::Rect::from_center_size(dot, egui::vec2(16.0, 16.0)), crate::icons::Icon::Check, if s.look == crate::theme::Look::Light { egui::Color32::WHITE } else { egui::Color32::from_rgb(0x1C, 0x1B, 0x1B) });
                                    }
                                    ui.painter().text(r.center_bottom() - egui::vec2(0.0, 10.0), egui::Align2::CENTER_CENTER, a.name(), egui::FontId::proportional(13.5), ui.visuals().text_color());
                                    if resp.clicked() && !chosen {
                                        s.accent = a;
                                        crate::theme::set_accent(a);
                                        crate::theme::apply(ctx, s.look);
                                        changed = true;
                                    }
                                }
                            });
                        });
                        // A phone or tablet has just the one.
                        if !crate::phone::TOUCH.load(std::sync::atomic::Ordering::Relaxed) {
                            card(ui, "Layout", "Where the tools are.", |ui| {
                                let before = if s.touch { 2 } else { usize::from(s.modern) };
                                let mut which = before;
                                for (k, words) in ["Classic: a tool panel on the left and toolbars along the top", "Modern: a side bar with big buttons", "Touch: like on a tablet, with large buttons and menus for fingers (a mouse works too)"].into_iter().enumerate() {
                                    if k > 0 {
                                        ui.add_space(4.0);
                                    }
                                    crate::widgets::radio_value(ui, &mut which, k, words);
                                }
                                if which != before {
                                    (s.modern, s.touch) = (which == 1, which == 2);
                                    changed = true;
                                }
                            });
                        }
                        card(ui, "Rulers", "Inch marks along the top and left of the page.", |ui| {
                            changed |= crate::widgets::switch(ui, if app.phone { &mut s.touch_rulers } else { &mut s.show_rulers }, "Show rulers").changed();
                        });
                    }
                    "Pages" => {
                        card(ui, "Showing pages", "For projects with more than one page, like cards and calendars.", |ui| {
                            let was = (s.legacy_pages, s.tile_pages);
                            let mut how = if s.legacy_pages { 2 } else if s.tile_pages { 1 } else { 0 };
                            changed |= crate::widgets::radio_value(ui, &mut how, 0, "Every page, one above the other").changed();
                            ui.add_space(4.0);
                            changed |= crate::widgets::radio_value(ui, &mut how, 1, "Every page, side by side").changed();
                            ui.add_space(4.0);
                            changed |= crate::widgets::radio_value(ui, &mut how, 2, "One page at a time, with page buttons along the bottom").changed();
                            s.legacy_pages = how == 2;
                            s.tile_pages = how == 1;
                            refit |= was != (s.legacy_pages, s.tile_pages);
                        });
                        card(ui, "Printable area", "Most home printers can't print right up to the edge of the paper. A dotted line shows where printing stops.", |ui| {
                            changed |= crate::widgets::switch(ui, &mut s.show_printable, "Show the dotted line").changed();
                            ui.horizontal(|ui| {
                                ui.label("My printer leaves");
                                changed |= crate::widgets::number(ui, &mut s.printable_margin, 0.0..=1.0, 0.01, |d| d.speed(0.01).suffix(" in")).changed();
                                ui.label("blank at the edges");
                            });
                            hint(ui, "Not sure? Print a test page from the Print window.");
                        });
                    }
                    "Lining Up" => {
                        card(ui, "Snapping", "While you drag, things pull toward the page edges, the middle and each other, so they line up neatly.", |ui| {
                            changed |= crate::widgets::slider(ui, &mut s.snap_strength, 0.0..=20.0, |s| s.text("Strength (0 = off)")).changed();
                            ui.add_space(4.0);
                            changed |= crate::widgets::switch(ui, &mut s.snap_grid, if app.phone { "Snap to every 1/16 inch" } else { "Also snap to the ruler marks (every 1/16 inch)" }).changed();
                            if !app.phone {
                                hint(ui, "Hold Alt while dragging to move freely.");
                            }
                        });
                        card(ui, "Guidelines", if app.phone { "Show the rulers, then tap one to add a line you can line things up against. Guidelines never print." } else { "Click a ruler to add a line you can line things up against. Guidelines never print." }, |ui| {
                            changed |= crate::widgets::switch(ui, &mut s.show_guides, "Show guidelines").changed();
                        });
                    }
                    "Safety" => {
                        card(ui, "Safety copies", "If PrintCraft or the computer stops unexpectedly, your work is offered back the next time you start.", |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Save a safety copy every");
                                changed |= crate::widgets::number(ui, &mut s.autosave_minutes, 1..=30, 1.0, |d| d).changed();
                                ui.label("minutes");
                            });
                        });
                        card(ui, "Undo", "How many changes Edit > Undo (Ctrl+Z) can take back.", |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Remember the last");
                                changed |= crate::widgets::number(ui, &mut s.undo_steps, crate::effects::UNDO_MINIMUM..=500, 1.0, |d| d).changed();
                                ui.label("changes");
                            });
                        });
                    }
                    "Pictures" => {
                        card(ui, "My Art", "Pictures you saved for reuse. In the Pictures window, right-click one to delete it.", |ui| {
                            if desktop {
                                hint(ui, &format!("Folder: {}", crate::library::dir().display()));
                                if ui.button("Open the My Art folder").clicked() {
                                    crate::library::open_folder();
                                }
                            }
                        });
                        if desktop {
                            card(ui, "Dropping a picture onto a picture", "When you drag a picture onto one already on the page. This choice is saved with the design that's open now.", |ui| {
                                use crate::model::DropOnPicture;
                                let mut c = app.doc.drop_on_picture;
                                crate::widgets::radio_value(ui, &mut c, None, "Ask each time");
                                ui.add_space(4.0);
                                crate::widgets::radio_value(ui, &mut c, Some(DropOnPicture::Swap), "Swap pictures: the new one takes the old one's place");
                                ui.add_space(4.0);
                                crate::widgets::radio_value(ui, &mut c, Some(DropOnPicture::Add), "Add it separately, where I let go");
                                if c != app.doc.drop_on_picture {
                                    app.doc.drop_on_picture = c;
                                    app.dirty = true;
                                }
                            });
                        }
                        card(ui, "AI pictures", "Tools > AI Pictures draws a picture from a description. It needs a key from one of these services.", |ui| {
                            ui.horizontal(|ui| {
                                changed |= crate::widgets::radio_value(ui, &mut s.ai_provider, String::new(), "Google Gemini").changed();
                                ui.add_space(12.0);
                                changed |= crate::widgets::radio_value(ui, &mut s.ai_provider, "openai".to_string(), "OpenAI").changed();
                            });
                            ui.horizontal(|ui| {
                                ui.label("Key:");
                                changed |= ui.add(egui::TextEdit::singleline(&mut s.ai_key).password(true).desired_width((ui.available_width() - 96.0).min(260.0))).changed();
                                if ui.button("Remove").clicked() {
                                    s.ai_key.clear();
                                    changed = true;
                                }
                            });
                            hint(ui, "Your key stays on this computer.");
                        });
                    }
                    "Updates" => {
                        card(ui, "New versions", &format!("You have PrintCraft {}.", crate::update::current_version()), |ui| {
                            changed |= crate::widgets::switch(ui, &mut s.check_updates, "Look for a new version once a day").changed();
                            ui.add_space(4.0);
                            if ui.button("Check Now").clicked() {
                                check_now = true;
                            }
                        });
                    }
                    _ => troubleshooting(ui),
                }
            });
        });
        if changed {
            app.settings.save();
        }
        if refit {
            app.fit_pending = true;
        }
        if check_now {
            let st = crate::update::UpdateState::checking(ctx);
            app.dialogs.push(Dialog::Update(Box::new(st)));
        }
    });
}

use crate::widgets::{card, hint};

#[cfg(not(target_arch = "wasm32"))]
fn troubleshooting(ui: &mut egui::Ui) {
    use crate::gfx::Mode;
    card(ui, "Drawing the window", "If PrintCraft's window flickers, shows scrambled pictures, or closes as it starts, try safe drawing. It doesn't use the graphics chip, so it's a little slower.", |ui| {
        let mut mode = crate::gfx::saved();
        let was = mode;
        crate::widgets::radio_value(ui, &mut mode, Mode::Auto, "Automatic (recommended)");
        ui.add_space(4.0);
        crate::widgets::radio_value(ui, &mut mode, Mode::Software, "Safe drawing");
        if mode != was {
            crate::gfx::save(mode);
        }
        hint(ui, "Takes effect the next time PrintCraft starts. PrintCraft also switches to safe drawing by itself if its window fails to open.");
    });
    card(ui, "Start-up log", "Notes about how PrintCraft started: the graphics chip, its driver, and anything that went wrong. Help > Report a Problem includes it.", |ui| {
        if let Some(p) = crate::gfx::log_path()
            && ui.button("Open the start-up log").clicked()
        {
            crate::platform::open_path(&p);
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn troubleshooting(_ui: &mut egui::Ui) {}

fn border_previews(ctx: &egui::Context, app: &App, b: &BorderState) -> Vec<Option<TextureHandle>> {
    crate::raster::BORDER_NAMES
        .iter()
        .enumerate()
        .map(|(k, n)| {
            let mut it = Item::new(0, Frame::new(0.0, 0.0, 1.5, 1.9), Content::Border { style: k as u8 });
            it.stroke = b.line;
            it.fill = b.fill;
            it.stroke_pt = b.thickness * 0.35;
            preview_of(app, ctx, &it, 70.0, format!("border-{n}"))
        })
        .collect()
}

/// How far in from the page's edge a border goes.
fn border_frame(app: &App, inset: f32) -> Frame {
    let (w, h) = (app.doc.width, app.doc.height);
    let m = inset.min(w.min(h) / 3.0);
    Frame::new(m, m, w - 2.0 * m, h - 2.0 * m)
}

/// Borders on a phone: half the screen, and the border goes on the page (and
/// changes there) as you choose, instead of when you press a button.
fn borders_phone(ctx: &egui::Context, app: &mut App, b: &mut BorderState, open: &mut bool) {
    let is_border = |i: &Item| matches!(i.content, Content::Border { .. });
    // The one that's picked, or else the one the page has.
    let target = app.first_selected().filter(|i| is_border(i)).or_else(|| app.page().items.iter().find(|i| is_border(i))).cloned();
    if !b.looked {
        b.looked = true;
        if let Some(it) = &target
            && let Content::Border { style } = it.content
        {
            (b.style, b.line, b.fill, b.thickness) = (style, it.stroke, it.fill, it.stroke_pt);
            b.inset = it.frame.x.clamp(0.0, 1.0);
        }
    }
    if !ctx.input(|i| i.pointer.any_down()) {
        b.touched = false;
    }
    let has = target.is_some();
    let (mut change, mut moved, mut remove, mut done) = (false, false, false, false);
    if b.previews.len() != crate::raster::BORDER_NAMES.len() {
        b.previews = border_previews(ctx, app, b);
    }
    window("Borders").live(true).open(open).show(ctx, |ui| {
        crate::widgets::segmented_wide(ui, &mut b.tab, &["Style", "Color & Size"]);
        ui.add_space(10.0);
        if b.tab == 0 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                let tile = crate::phone::tile_width(ui, 84.0);
                for (k, n) in crate::raster::BORDER_NAMES.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(tile, 112.0), egui::Sense::click());
                    let on = has && b.style as usize == k;
                    crate::widgets::chosen_tile(ui, r, 12.0, on, resp.hovered());
                    if let Some(Some(t)) = b.previews.get(k) {
                        let img = egui::Rect::from_center_size(r.center_top() + egui::vec2(0.0, 48.0), egui::vec2(63.0, 80.0));
                        ui.painter().rect_filled(img, 2.0, Color32::WHITE);
                        ui.painter().image(t.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.painter().text(r.center_bottom() - egui::vec2(0.0, 6.0), egui::Align2::CENTER_BOTTOM, *n, egui::FontId::proportional(11.0), ui.visuals().text_color());
                    crate::widgets::named(&resp, egui::WidgetType::Button, Some(on), n);
                    if resp.clicked() {
                        b.style = k as u8;
                        change = true;
                    }
                }
            });
        } else {
            let mut look = false;
            egui::Grid::new("border-looks").num_columns(2).spacing([16.0, 12.0]).show(ui, |ui| {
                ui.label("Main color");
                look |= crate::dialogs::color_only(ui, &mut app.settings, &mut app.eyedropper, "Main color", &mut b.line);
                ui.end_row();
                ui.label("Second color");
                look |= crate::dialogs::color_only(ui, &mut app.settings, &mut app.eyedropper, "Second color", &mut b.fill);
                ui.end_row();
                ui.label("Thickness");
                look |= crate::widgets::slider(ui, &mut b.thickness, 6.0..=60.0, |s| s.suffix(" pt")).changed();
                ui.end_row();
                ui.label("From the edge");
                moved = crate::widgets::slider(ui, &mut b.inset, 0.0..=1.0, |s| s.suffix(" in")).changed();
                ui.end_row();
            });
            if look {
                b.previews.clear();
            }
            change |= look | moved;
            crate::widgets::hint(ui, "Most printers leave about ¼ inch blank at the edges.");
        }
        (done, _) = crate::widgets::footer_end(ui, "Done", true, None, |ui| {
            remove = has && crate::widgets::tertiary(ui, "Remove Border").clicked();
        });
    });
    if (change || remove) && !b.touched {
        // One drag of a slider is one step to undo.
        app.checkpoint();
        b.touched = true;
    }
    let place = border_frame(app, b.inset);
    if remove {
        let id = target.map(|i| i.id);
        app.page_mut().items.retain(|i| Some(i.id) != id);
        app.selected.retain(|s| Some(*s) != id);
    } else if change {
        let id = target.as_ref().map(|i| i.id).unwrap_or_else(|| {
            let id = app.doc.fresh_id();
            app.page_mut().items.insert(0, Item::new(id, place, Content::Border { style: b.style }));
            id
        });
        if let Some(it) = app.page_mut().items.iter_mut().find(|i| i.id == id) {
            it.content = Content::Border { style: b.style };
            (it.stroke, it.fill, it.stroke_pt) = (b.line, b.fill, b.thickness);
            if moved {
                it.frame = place;
            }
        }
    }
    if done {
        *open = false;
    }
}

fn borders(ctx: &egui::Context, app: &mut App, b: &mut BorderState, open: &mut bool) {
    if app.phone {
        return borders_phone(ctx, app, b, open);
    }
    let mut add = false;
    window("Borders").open(open).default_size([820.0, 600.0]).min_size([600.0, 420.0]).show(ctx, |ui| {
        let has = app.first_selected().is_some_and(|i| matches!(i.content, Content::Border { .. }));
        let mut change = false;
        let (main, _) = crate::widgets::footer(ui, "borders", if has { "Change Border" } else { "Add Border" }, true, None, |ui| {
            if has && crate::widgets::tertiary(ui, "Add Another").clicked() {
                add = true;
            }
        });
        if main {
            if has { change = true } else { add = true }
        }
        if change {
            app.checkpoint();
            let ids = app.selected.clone();
            let (st, line, fill, th) = (b.style, b.line, b.fill, b.thickness);
            for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
                if let Content::Border { style } = &mut it.content {
                    *style = st;
                    it.stroke = line;
                    it.fill = fill;
                    it.stroke_pt = th;
                }
            }
        }
        let mut redo = b.previews.len() != crate::raster::BORDER_NAMES.len();
        crate::phone::options(ui, "border-options", 270.0, 0.5, |ui| {
            ui.spacing_mut().slider_width = 120.0;
            crate::widgets::heading(ui, "Colors");
            egui::Grid::new("border-colors").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Main");
                redo |= crate::dialogs::color_only(ui, &mut app.settings, &mut app.eyedropper, "Main color", &mut b.line);
                ui.end_row();
                ui.label("Second");
                redo |= crate::dialogs::color_only(ui, &mut app.settings, &mut app.eyedropper, "Second color", &mut b.fill);
                ui.end_row();
            });
            ui.add_space(16.0);
            crate::widgets::heading(ui, "Thickness");
            redo |= crate::widgets::slider(ui, &mut b.thickness, 6.0..=60.0, |s| s.suffix(" pt")).changed();
            ui.add_space(16.0);
            crate::widgets::heading(ui, "Distance from the edge");
            crate::widgets::slider(ui, &mut b.inset, 0.0..=1.0, |s| s.suffix(" in"));
            crate::widgets::hint(ui, "Most printers leave about ¼ inch blank at the edges.");
        });
        if redo {
            b.previews = border_previews(ctx, app, b);
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                    let tile = crate::phone::tile_width(ui, 120.0);
                    for (k, n) in crate::raster::BORDER_NAMES.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(tile, 164.0), egui::Sense::click());
                        let v = ui.visuals();
                        let on = b.style as usize == k;
                        crate::widgets::chosen_tile(ui, r, 14.0, on, resp.hovered());
                        if let Some(Some(t)) = b.previews.get(k) {
                            let img = egui::Rect::from_center_size(r.center_top() + egui::vec2(0.0, 70.0), egui::vec2(96.0, 122.0));
                            ui.painter().rect_filled(img, 2.0, Color32::WHITE);
                            ui.painter().image(t.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        ui.painter().text(r.center_bottom() - egui::vec2(0.0, 7.0), egui::Align2::CENTER_BOTTOM, *n, egui::FontId::proportional(12.5), v.text_color());
                        if resp.clicked() {
                            b.style = k as u8;
                        }
                        if resp.double_clicked() {
                            add = true;
                        }
                    }
                });
            });
        });
    });
    if add {
        app.checkpoint();
        let id = app.doc.fresh_id();
        let mut it = Item::new(id, border_frame(app, b.inset), Content::Border { style: b.style });
        it.stroke = b.line;
        it.fill = b.fill;
        it.stroke_pt = b.thickness;
        app.page_mut().items.insert(0, it);
        app.selected = vec![id];
    }
}

fn ai_window(ctx: &egui::Context, app: &mut App, a: &mut AiState, open: &mut bool) {
    if a.provider.is_empty() && a.key.is_empty() {
        a.provider = if app.settings.ai_provider == "openai" { "openai".into() } else { "gemini".into() };
        a.key = app.settings.ai_key.clone();
    }
    let mut result = None;
    if let Some(job) = &a.job
        && let Some(r) = job.lock().unwrap().take()
    {
        result = Some(r);
    }
    if let Some(r) = result {
        a.job = None;
        match r {
            Ok(bytes) => {
                let name: String = a.prompt.chars().take(40).collect();
                let _ = crate::library::save(&name, &bytes, "Made with AI");
                app.add_picture_bytes(&name, bytes, "Made with AI", ctx);
            }
            Err(e) => a.error = Some(e),
        }
    }
    window("AI Pictures").open(open).default_size([600.0, 540.0]).show(ctx, |ui| {
        let needs_key = true;
        let busy = a.job.is_some();
        let can = !busy && !a.prompt.trim().is_empty() && (!needs_key || !a.key.trim().is_empty());
        let (go, _) = crate::widgets::footer(ui, "ai", "Create Picture", can, None, |ui| {
            if busy {
                ui.spinner();
                ui.label("Drawing… this can take up to a minute.");
            }
        });
        if go {
            app.settings.ai_provider = a.provider.clone();
            app.settings.ai_key = a.key.trim().to_string();
            app.settings.save();
            a.error = None;
            a.job = Some(crate::ai::generate(&a.provider, &a.key, &a.prompt, ctx));
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            crate::widgets::heading(ui, "Describe your picture");
            ui.add(egui::TextEdit::multiline(&mut a.prompt).hint_text("e.g. a watercolor of a red barn with sunflowers, white background").desired_rows(3).desired_width(f32::INFINITY));
            if let Some(e) = &a.error {
                ui.add_space(4.0);
                ui.colored_label(Color32::from_rgb(0xC4, 0x2B, 0x1C), e.as_str());
            }
            crate::widgets::hint(ui, "Pictures are also saved to My Art.");
            ui.add_space(16.0);
            crate::widgets::heading(ui, "Drawing service");
            let mut which = usize::from(a.provider == "openai");
            if crate::widgets::segmented(ui, &mut which, &["Google Gemini (free to start)", "OpenAI (paid)"]) {
                a.provider = if which == 1 { "openai".into() } else { "gemini".into() };
            }
            ui.add_space(10.0);
            if needs_key && a.key.trim().is_empty() {
                let steps: [&str; 3] = if a.provider == "openai" {
                    ["Open OpenAI in your web browser and sign in.", "Create a key and copy it.", "Paste it below. OpenAI charges a few cents per picture."]
                } else {
                    ["Open Google AI Studio in your web browser and sign in with your Google account.", "Click \"Create API key\" and copy it.", "Paste it below. It's free to start with."]
                };
                crate::widgets::card(ui, "One-time setup", "", |ui| {
                    let pal = crate::theme::palette(app.settings.look);
                    for (n, step) in steps.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 12.0, pal.text);
                            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{}", n + 1), egui::FontId::new(13.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.panel);
                            ui.add_space(4.0);
                            ui.add(egui::Label::new(*step).wrap());
                        });
                        ui.add_space(4.0);
                    }
                    ui.add_space(4.0);
                    if crate::widgets::icon_text_button(ui, crate::icons::Icon::NewTab, "Open the Sign-in Page").clicked() {
                        crate::ai::open_in_browser(if a.provider == "openai" { crate::ai::OPENAI_KEY_PAGE } else { crate::ai::GEMINI_KEY_PAGE });
                    }
                });
            }
            if needs_key {
                ui.horizontal(|ui| {
                    ui.label("Key");
                    ui.add_space(8.0);
                    ui.add(egui::TextEdit::singleline(&mut a.key).password(true).desired_width((ui.available_width() - 84.0).min(300.0)));
                    if ui.button("Paste").clicked()
                        && let Some(t) = crate::platform::clipboard_text()
                    {
                        a.key = t.trim().to_string();
                    }
                });
                crate::widgets::hint(ui, "Your key stays on this computer and is only sent to the service you chose.");
            }
        });
    });
}

fn print_window(ctx: &egui::Context, app: &mut App, p: &mut PrintState, open: &mut bool, close: &mut bool) {
    if p.preview_key.is_none() && app.doc.kind == crate::kinds::Kind::IronOn {
        p.opts.mirror = true;
    }
    let sheets = crate::export::arranged_sheets(&app.doc, &p.opts);
    p.opts.dpi = [150.0, 200.0, 300.0][p.quality as usize];
    p.opts.sheets = match p.which {
        1 => (0..sheets.len()).filter(|i| sheets[*i].places.iter().any(|pl| pl.panel == app.panel)).collect(),
        2 => parse_range(&p.range, sheets.len()),
        _ => Vec::new(),
    };
    // Rebuild the preview when anything that shows changes.
    let mut key = p.opts.clone();
    key.copies = 1;
    key.printer = None;
    key.dpi = 0.0;
    if p.preview_key.as_ref() != Some(&key) {
        let mut o = p.opts.clone();
        o.dpi = 60.0;
        p.pages = sheets
            .iter()
            .enumerate()
            .filter(|(i, _)| o.sheets.is_empty() || o.sheets.contains(i))
            .take(12)
            .filter_map(|(i, s)| {
                let pm = crate::export::finished_sheet(&app.doc, s, &app.fonts, &app.pics, &o)?;
                let rgba = crate::raster::pixmap_to_rgba(&pm);
                Some(ctx.load_texture(format!("print-sheet{i}"), egui::ColorImage::from_rgba_unmultiplied([pm.width() as usize, pm.height() as usize], &rgba), egui::TextureOptions::LINEAR))
            })
            .collect();
        p.at = p.at.min(p.pages.len().saturating_sub(1));
        p.preview_key = Some(key);
    }
    let mut go = false;
    let mut test = false;
    window("Print").open(open).default_size([1000.0, 680.0]).min_size([760.0, 520.0]).show(ctx, |ui| {
        let (print_now, cancel) = crate::widgets::footer(ui, "print", "Print", true, Some("Cancel"), |ui| {
            if crate::widgets::icon_text_button(ui, crate::icons::Icon::Download, "Save as PDF Instead").clicked() {
                match crate::platform::save_file("My Project.pdf", &[("PDF", &["pdf"])], |_| crate::export::pdf_bytes(&app.doc, &app.fonts, &app.pics, &p.opts)) {
                    Ok(Some(crate::platform::Saved::Asked)) => {}
                    Ok(Some(_)) => app.notify("Saved as PDF.", ctx),
                    Ok(None) => {}
                    Err(e) => app.notify(e, ctx),
                }
            }
            test = crate::widgets::tertiary(ui, "Print a Test Page").on_hover_text("Shows how close to the edge your printer can print").clicked();
        });
        go |= print_now;
        *close |= cancel;
        let muted = ui.visuals().weak_text_color();
        // One labeled row of the options column.
        fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(96.0, 34.0), egui::Sense::hover());
                ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(15.0), ui.visuals().text_color());
                add(ui);
            });
            ui.add_space(8.0);
        }
        crate::phone::options(ui, "print-options", 360.0, 0.55, |ui| {
          ui.scope(|ui| {
            ui.label(RichText::new(app.doc.kind.label()).size(20.0).bold());
            ui.label(RichText::new(format!("{} sheet{} of paper", sheets.len(), if sheets.len() == 1 { "" } else { "s" })).color(muted));
            ui.add_space(14.0);
            row(ui, "Printer", |ui| {
                let current = p.opts.printer.clone().unwrap_or_else(|| "System default".into());
                egui::ComboBox::from_id_salt("printer").selected_text(current).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
                    if ui.selectable_label(p.opts.printer.is_none(), "System default").clicked() {
                        p.opts.printer = None;
                    }
                    for pr in &p.printers {
                        if ui.selectable_label(p.opts.printer.as_deref() == Some(pr.as_str()), pr).clicked() {
                            p.opts.printer = Some(pr.clone());
                        }
                    }
                });
            });
            #[cfg(target_os = "windows")]
            {
                let tuned = p.opts.driver.as_ref().is_some_and(|(pr, _)| Some(pr.as_str()) == p.opts.printer.as_deref() || p.opts.printer.is_none());
                row(ui, "", |ui| {
                    if ui.button(if tuned { "Printer Settings… (changed)" } else { "Printer Settings…" }).on_hover_text("The printer's own choices: paper tray, paper type, print quality").clicked() {
                        if let Err(e) = crate::winprint::printer_settings(&mut p.opts, sheets.first()) {
                            app.toast = Some((e, ctx.input(|i| i.time) + 6.0));
                        }
                    }
                });
            }
            row(ui, "Copies", |ui| {
                crate::widgets::stepper(ui, &mut p.opts.copies, 1, 99, "");
            });
            row(ui, "Pages", |ui| {
                let mut w = p.which as usize;
                if crate::widgets::segmented(ui, &mut w, &["All", "This page", "Choose"]) {
                    p.which = w as u8;
                }
            });
            if p.which == 2 {
                row(ui, "", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut p.range).hint_text("Sheets, e.g. 1-2, 4").desired_width(ui.available_width() - 8.0));
                });
            }
            row(ui, "Quality", |ui| {
                let mut q = p.quality as usize;
                if crate::widgets::segmented(ui, &mut q, &["Draft", "Normal", "Best"]) {
                    p.quality = q as u8;
                }
            });
            row(ui, "Color", |ui| {
                let mut g = usize::from(p.opts.gray);
                if crate::widgets::segmented(ui, &mut g, &["Color", "Black & white"]) {
                    p.opts.gray = g == 1;
                }
            });
            ui.add_space(4.0);
            crate::widgets::switch(ui, &mut p.opts.two_sided, "Print on both sides (if your printer can)");
            if p.opts.two_sided {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(52.0);
                    let mut e = usize::from(p.opts.short_edge);
                    if crate::widgets::segmented(ui, &mut e, &["Flip on long edge", "Short edge"]) {
                        p.opts.short_edge = e == 1;
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(52.0);
                    ui.vertical(|ui| crate::widgets::hint(ui, "Long edge turns like a book; short edge flips up like a notepad (for folded cards)."));
                });
            }
            ui.add_space(6.0);
            let mut fit = p.opts.fit_margin.is_some();
            if crate::widgets::switch(ui, &mut fit, "Shrink to fit the printable area").on_hover_text("Use if edges get cut off").changed() {
                p.opts.fit_margin = fit.then_some(app.settings.printable_margin);
            }
            if matches!(app.doc.kind, crate::kinds::Kind::Label | crate::kinds::Kind::BusinessCard | crate::kinds::Kind::CardQuarter | crate::kinds::Kind::CardHalf | crate::kinds::Kind::NoteCard) {
                ui.add_space(6.0);
                crate::widgets::switch(ui, &mut p.opts.cut_marks, "Add cut marks");
            }
            if matches!(app.doc.kind, crate::kinds::Kind::Label | crate::kinds::Kind::BusinessCard) {
                ui.add_space(10.0);
                row(ui, "Start at", |ui| {
                    crate::widgets::stepper(ui, &mut p.opts.start_at, 1, 80, "");
                });
                crate::widgets::hint(ui, "To use the rest of a partly used sheet: count across, then down.");
            }
            if crate::merge::has_fields(&app.doc) {
                ui.add_space(16.0);
                crate::widgets::heading(ui, "Address merge");
                if app.settings.contacts.is_empty() {
                    crate::widgets::hint(ui, "Add people in the Address Book to print one for each of them.");
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("One for each person ticked").color(muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::widgets::chip(ui, "No one", false).clicked() {
                                p.opts.merge.clear();
                            }
                            if crate::widgets::chip(ui, "Everyone", false).clicked() {
                                p.opts.merge = app.settings.contacts.clone();
                            }
                        });
                    });
                    egui::ScrollArea::vertical().id_salt("merge-people").max_height(150.0).show(ui, |ui| {
                        for c in &app.settings.contacts {
                            let mut on = p.opts.merge.contains(c);
                            let name = if c.name.is_empty() { "(no name)" } else { c.name.as_str() };
                            if crate::widgets::check(ui, &mut on, name).changed() {
                                if on {
                                    p.opts.merge.push(c.clone());
                                } else {
                                    p.opts.merge.retain(|m| m != c);
                                }
                            }
                        }
                    });
                    if p.opts.merge.is_empty() {
                        crate::widgets::hint(ui, "No one ticked: the «fields» print as they are.");
                    }
                }
            }
            ui.add_space(14.0);
            egui::CollapsingHeader::new(RichText::new("More printing choices").bold()).show(ui, |ui| {
                crate::widgets::switch(ui, &mut p.opts.mirror, "Mirror (for iron-on transfers)");
                ui.add_space(4.0);
                crate::widgets::switch(ui, &mut p.opts.reverse, "Print the last sheet first");
                ui.add_space(8.0);
                ui.label("If prints come out shifted, move them:");
                ui.horizontal(|ui| {
                    crate::widgets::number(ui, &mut p.opts.nudge.0, -0.5..=0.5, 0.01, |d| d.speed(0.01).prefix("Right ").suffix(" in"));
                    crate::widgets::number(ui, &mut p.opts.nudge.1, -0.5..=0.5, 0.01, |d| d.speed(0.01).prefix("Down ").suffix(" in"));
                });
            });
            if matches!(app.doc.kind, crate::kinds::Kind::CardHalf | crate::kinds::Kind::NoteCard) && !p.opts.two_sided {
                ui.add_space(8.0);
                crate::widgets::hint(ui, "Tip: after the first sheet prints, put it back in blank side up for the inside.");
            }
            if app.doc.kind == crate::kinds::Kind::NoteCard {
                crate::widgets::hint(ui, "Two cards print on each sheet: cut it in half, then fold each card.");
            }
          });
        });
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            let t = crate::theme::tones(app.settings.look);
            let thumbs = if p.pages.len() > 1 { 96.0 } else { 0.0 };
            let full = ui.available_rect_before_wrap();
            let stage = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), full.bottom() - thumbs));
            ui.painter().rect_filled(stage, 16.0, t.button);
            // The sheet, fitted to the gray stage at 100%.
            let room = stage.shrink2(egui::vec2(28.0, 28.0)) - egui::Margin { left: 0, right: 0, top: 0, bottom: 44 };
            ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
                egui::ScrollArea::both().id_salt("print-preview").auto_shrink([false, false]).show(ui, |ui| {
                    if let Some(tex) = p.pages.get(p.at) {
                        let s = tex.size_vec2();
                        let k = (room.width() / s.x).min(room.height() / s.y).max(0.05) * p.zoom;
                        let size = s * k;
                        let pad = egui::vec2(((room.width() - size.x) / 2.0).max(0.0), ((room.height() - size.y) / 2.0).max(0.0));
                        ui.add_space(pad.y);
                        ui.horizontal(|ui| {
                            ui.add_space(pad.x);
                            let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                            ui.painter().rect_filled(r.translate(egui::vec2(0.0, 4.0)).expand(1.0), 2.0, Color32::from_black_alpha(40));
                            ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            // Printable area.
                            let m = app.settings.printable_margin * 60.0 * k;
                            if app.settings.show_printable && m > 0.0 {
                                ui.painter().rect_stroke(r.shrink(m), 0.0, egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(200, 60, 60, 140)), egui::StrokeKind::Middle);
                            }
                        });
                    }
                });
            });
            // Sheet arrows and zoom, in one pill under the sheet.
            let bar = egui::Rect::from_center_size(egui::pos2(stage.center().x, stage.bottom() - 30.0), egui::vec2(330.0, 40.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                crate::widgets::pill_group(ui, |ui| {
                    if ui.add_enabled_ui(p.at > 0, |ui| crate::widgets::toggle(ui, crate::widgets::Face::Icon(crate::icons::Icon::ChevronLeft), false, "Sheet before")).inner.clicked() {
                        p.at -= 1;
                    }
                    ui.label(RichText::new(format!("Sheet {} of {}", (p.at + 1).min(p.pages.len()), p.pages.len())).bold());
                    if ui.add_enabled_ui(p.at + 1 < p.pages.len(), |ui| crate::widgets::toggle(ui, crate::widgets::Face::Icon(crate::icons::Icon::ChevronRight), false, "Next sheet")).inner.clicked() {
                        p.at += 1;
                    }
                });
                ui.add_space(8.0);
                crate::widgets::pill_group(ui, |ui| {
                    if crate::widgets::toggle(ui, crate::widgets::Face::Icon(crate::icons::Icon::Minus), false, "Smaller").clicked() {
                        p.zoom = (p.zoom / 1.25).max(0.5);
                    }
                    if crate::widgets::toggle(ui, crate::widgets::Face::Words(&format!("{:.0}%", p.zoom * 100.0)), false, "Fit").clicked() {
                        p.zoom = 1.0;
                    }
                    if crate::widgets::toggle(ui, crate::widgets::Face::Icon(crate::icons::Icon::Plus), false, "Bigger").clicked() {
                        p.zoom = (p.zoom * 1.25).min(4.0);
                    }
                });
            });
            if p.pages.len() > 1 {
                let strip = egui::Rect::from_min_max(egui::pos2(full.left(), stage.bottom() + 10.0), full.max);
                ui.scope_builder(egui::UiBuilder::new().max_rect(strip), |ui| {
                    egui::ScrollArea::horizontal().id_salt("print-thumbs").show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, tex) in p.pages.iter().enumerate() {
                                let s = tex.size_vec2();
                                let size = s * (70.0 / s.y);
                                let (r, resp) = ui.allocate_exact_size(size + egui::vec2(12.0, 12.0), egui::Sense::click());
                                crate::widgets::chosen_tile(ui, r, 10.0, i == p.at, resp.hovered());
                                ui.painter().image(tex.id(), egui::Rect::from_center_size(r.center(), size), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                                if resp.clicked() {
                                    p.at = i;
                                }
                            }
                        });
                    });
                });
            }
        });
    });
    if go {
        match crate::export::print_with(&app.doc, &app.fonts, &app.pics, &p.opts) {
            Ok(m) => app.notify(m, ctx),
            Err(e) => app.dialogs.push(Dialog::message("Printing didn't work", &e)),
        }
        *close = true;
    }
    if test {
        let t = crate::export::test_page();
        let mut o = p.opts.clone();
        o.sheets.clear();
        o.fit_margin = None;
        match crate::export::print_with(&t, &app.fonts, &app.pics, &o) {
            Ok(m) => app.notify(format!("Test page: {m}"), ctx),
            Err(e) => app.notify(e, ctx),
        }
    }
}

fn parse_range(s: &str, n: usize) -> Vec<usize> {
    let mut v = Vec::new();
    for part in s.split(',') {
        let part = part.trim();
        if let Some((a, b)) = part.split_once('-') {
            if let (Ok(a), Ok(b)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
                v.extend((a.max(1)..=b.min(n)).map(|i| i - 1));
            }
        } else if let Ok(a) = part.parse::<usize>()
            && a >= 1
            && a <= n
        {
            v.push(a - 1);
        }
    }
    if v.is_empty() { (0..n).collect() } else { v }
}

/// What the component sheet's controls are set to.
pub struct ComponentDemo {
    seg: usize,
    chip: usize,
    switch_on: bool,
    switch_off: bool,
    check: bool,
    radio: u8,
    text: String,
    search: String,
    size: f32,
    copies: u32,
    color: usize,
    combo: usize,
    bold: bool,
}

impl Default for ComponentDemo {
    fn default() -> Self {
        Self { seg: 1, chip: 0, switch_on: true, switch_off: false, check: true, radio: 0, text: "Spring Bake Sale".into(), search: String::new(), size: 18.0, copies: 2, color: 2, combo: 0, bold: true }
    }
}

/// Every control in the current style, light or dark, for checking the look.
fn component_sheet(ctx: &egui::Context, app: &mut App, st: &mut ComponentDemo, open: &mut bool) {
    use crate::icons::Icon;
    use crate::widgets as w;
    let pal = crate::theme::palette(app.settings.look);
    let heading = |ui: &mut egui::Ui, t: &str| {
        ui.add_space(6.0);
        ui.label(RichText::new(t).size(13.0).bold().color(pal.muted));
        ui.add_space(4.0);
    };
    window("Components").open(open).default_size([1180.0, 860.0]).show(ctx, |ui| {
        ui.columns(3, |cols| {
            let ui = &mut cols[0];
            heading(ui, "BUTTONS");
            ui.horizontal(|ui| {
                w::primary(ui, "Print");
                let _ = ui.button("Preview");
                w::tertiary(ui, "Cancel");
            });
            ui.horizontal(|ui| {
                ui.add_enabled(false, egui::Button::new("Not yet"));
                let _ = crate::widgets::icon_text_button(ui, crate::icons::Icon::Search, "Find pictures");
            });
            heading(ui, "ICON BUTTONS");
            ui.horizontal(|ui| {
                w::icon_button(ui, Icon::New, false, "New");
                w::icon_button(ui, Icon::Open, false, "Open");
                w::icon_button(ui, Icon::Save, false, "Save");
                w::icon_button(ui, Icon::Print, false, "Print");
                w::icon_button(ui, Icon::Wand, true, "On");
            });
            heading(ui, "TOGGLE BUTTONS");
            ui.horizontal(|ui| {
                if ui.add(egui::Button::selectable(st.bold, RichText::new("B").bold())).clicked() {
                    st.bold = !st.bold;
                }
                let _ = ui.add(egui::Button::selectable(false, RichText::new("I").italics()));
                let _ = ui.add(egui::Button::selectable(false, RichText::new("U").underline()));
            });
            heading(ui, "ONE OF A FEW");
            w::segmented(ui, &mut st.seg, &["Left", "Middle", "Right"]);
            heading(ui, "CHIPS");
            ui.horizontal_wrapped(|ui| {
                for (i, c) in ["All", "Cards", "Signs", "Labels", "Calendars"].iter().enumerate() {
                    if w::chip(ui, c, st.chip == i).clicked() {
                        st.chip = i;
                    }
                }
            });
            heading(ui, "BADGES");
            ui.horizontal(|ui| {
                w::badge(ui, "New");
                w::badge(ui, "3 pages");
            });
            heading(ui, "SIDEBAR");
            ui.set_max_width(260.0);
            w::section_bar(ui, Icon::Picture, egui::Color32::from_rgb(58, 154, 217), "Pictures", false);
            ui.add_space(4.0);
            w::section_bar(ui, Icon::Letter, egui::Color32::from_rgb(242, 182, 49), "Text Tools", true);
            ui.label(RichText::new("  Insert Text Box").size(13.0));
            ui.label(RichText::new("  Insert Headline").size(13.0));

            let ui = &mut cols[1];
            heading(ui, "TYPING");
            ui.add(egui::TextEdit::singleline(&mut st.text).desired_width(ui.available_width().min(260.0)));
            w::search(ui, &mut st.search, "Search tools, settings, help", 260.0);
            heading(ui, "LISTS");
            egui::ComboBox::from_id_salt("demo-combo").width(200.0).selected_text(["Letter", "A4", "Legal"][st.combo]).show_ui(ui, |ui| {
                for (i, n) in ["Letter", "A4", "Legal"].iter().enumerate() {
                    ui.selectable_value(&mut st.combo, i, *n);
                }
            });
            heading(ui, "NUMBERS");
            w::stepper(ui, &mut st.copies, 1, 99, "Copies");
            w::slider(ui, &mut st.size, 6.0..=96.0, |s| s.text("Size").suffix(" pt"));
            heading(ui, "CHOICES");
            crate::widgets::check(ui, &mut st.check, "Show the dotted line");
            crate::widgets::radio_value(ui, &mut st.radio, 0, "Every page, one above the other");
            crate::widgets::radio_value(ui, &mut st.radio, 1, "Every page, side by side");
            w::switch(ui, &mut st.switch_on, "Snap to the ruler marks");
            w::switch(ui, &mut st.switch_off, "Show guidelines");
            heading(ui, "COLORS");
            ui.horizontal(|ui| {
                let colors = [(0xE6, 0x3B, 0x3B), (0xF2, 0xB6, 0x31), (0x0F, 0x6E, 0x6A), (0x2E, 0x4F, 0xD8), (0x7A, 0x2E, 0x8C), (0x1C, 0x1B, 0x1B), (0xFF, 0xFF, 0xFF)];
                for (i, (r, g, b)) in colors.iter().enumerate() {
                    if w::swatch(ui, egui::Color32::from_rgb(*r, *g, *b), st.color == i, "A color").clicked() {
                        st.color = i;
                    }
                }
            });

            let ui = &mut cols[2];
            heading(ui, "CARDS");
            w::card(ui, "Snapping", "While you drag, things pull toward the page edges and each other.", |ui| {
                w::switch(ui, &mut st.switch_on, "Snap");
                w::hint(ui, "Hold Alt while dragging to move freely.");
            });
            heading(ui, "A SMALL WINDOW'S BUTTONS");
            egui::Frame::new().fill(ui.visuals().window_fill).stroke(egui::Stroke::new(1.0, crate::theme::tones(app.settings.look).line)).corner_radius(16).inner_margin(16).show(ui, |ui| {
                ui.label(RichText::new("Save changes?").size(16.0).bold());
                ui.label("“Bake sale” has changes that aren't saved yet.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    w::primary(ui, "Save");
                    let _ = ui.button("Don't Save");
                    w::tertiary(ui, "Cancel");
                });
            });
            heading(ui, "ICONS");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                for icon in crate::icons::ALL {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r.shrink(5.0), *icon, pal.text);
                    resp.on_hover_text(format!("{icon:?}"));
                }
            });
            heading(ui, "TEXT");
            ui.label(RichText::new("Window title").size(22.0).bold());
            ui.label(RichText::new("Card title").size(16.0).bold());
            ui.label("Everyday text, for labels and descriptions.");
            ui.label(RichText::new("Quieter text, for what a setting does.").color(pal.muted));
            ui.hyperlink_to("A link", "https://amruthwo.github.io/PrintCraft/");
        });
    });
}

/// Getting around: a few tips, then the keyboard shortcuts with the keys
/// drawn as key caps.
fn shortcuts(ctx: &egui::Context, app: &mut App, open: &mut bool, close: &mut bool) {
    let mac = cfg!(target_os = "macos");
    let cmd = if mac { "⌘" } else { "Ctrl" };
    let tips: [(crate::icons::Icon, &str); 4] = [
        (crate::icons::Icon::Menu, "Open a tool group on the left, then click a tool."),
        (crate::icons::Icon::Arrow, "Click something on the page to pick it. Drag it to move it, drag the small circles to resize it, and the round handle at the top to turn it."),
        (crate::icons::Icon::Letter, "Double-click words to change them. The bar above the page sets the font, size and style."),
        (crate::icons::Icon::Elements, "Right-click anything for more choices."),
    ];
    let tips = if app.phone {
        [
            (crate::icons::Icon::Menu, "Tap something to pick it, and the buttons change to its tools. Tap an empty spot to get Add, Text, Photos, Design and More back."),
            (crate::icons::Icon::Arrow, "Drag something to move it. Drag its small circles to resize it, and the round handle above it to turn it."),
            (crate::icons::Icon::Letter, "Tap words twice to change them."),
            (crate::icons::Icon::Elements, "Hold a finger on anything for a ring of tools. Use two fingers to zoom and move the page, and swipe menus away."),
        ]
    } else {
        tips
    };
    let keys: Vec<(Vec<String>, &str)> = vec![
        (vec![cmd.into(), "Z".into()], "Undo"),
        (vec![cmd.into(), "Y".into()], "Redo"),
        (vec![cmd.into(), "C".into()], "Copy"),
        (vec![cmd.into(), "V".into()], "Paste"),
        (vec![cmd.into(), "D".into()], "Duplicate"),
        (vec!["Delete".into()], "Delete what's picked"),
        (vec!["←".into(), "→".into(), "↑".into(), "↓".into()], "Nudge what's picked"),
        (vec![cmd.into(), "A".into()], "Pick everything"),
        (vec![cmd.into(), "G".into()], "Group"),
        (vec![cmd.into(), "B".into()], "Bold"),
        (vec![cmd.into(), "I".into()], "Italic"),
        (vec![cmd.into(), "U".into()], "Underline"),
        (vec![cmd.into(), "+".into()], "Zoom in"),
        (vec![cmd.into(), "−".into()], "Zoom out"),
        (vec![cmd.into(), "0".into()], "Fit the page"),
        (vec![cmd.into(), "K".into()], "Search"),
        (vec![cmd.into(), "N".into()], "New project"),
        (vec![cmd.into(), "O".into()], "Open"),
        (vec![cmd.into(), "S".into()], "Save"),
        (vec![cmd.into(), "P".into()], "Print"),
        (vec![cmd.into(), "T".into()], "New tab"),
        (vec!["F1".into()], "Help topics"),
    ];
    window("Getting Around").open(open).default_size([640.0, 600.0]).show(ctx, |ui| {
        let (ok, _) = crate::widgets::footer(ui, "shortcuts", "OK", true, None, |ui| {
            if crate::widgets::tertiary(ui, "Help Topics").clicked() {
                app.dialogs.push(Dialog::Help { query: String::new() });
            }
        });
        *close |= ok;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let pal = crate::theme::palette(app.settings.look);
            let t = crate::theme::tones(app.settings.look);
            for (icon, tip) in tips {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 18.0, t.button);
                    crate::icons::paint(ui.painter(), egui::Rect::from_center_size(r.center(), egui::vec2(20.0, 20.0)), icon, pal.text);
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(tip).wrap());
                });
                ui.add_space(8.0);
            }
            if app.phone {
                return;
            }
            ui.add_space(8.0);
            crate::widgets::heading(ui, "Keyboard shortcuts");
            ui.add_space(4.0);
            ui.columns(2, |cols| {
                let half = keys.len().div_ceil(2);
                for (c, chunk) in keys.chunks(half).enumerate() {
                    let ui = &mut cols[c];
                    for (caps, what) in chunk {
                        ui.horizontal(|ui| {
                            ui.set_min_height(32.0);
                            for cap in caps {
                                let font = egui::FontId::new(13.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into()));
                                let w = ui.fonts_mut(|f| f.layout_no_wrap(cap.clone(), font.clone(), pal.text).size().x) + 16.0;
                                let (r, _) = ui.allocate_exact_size(egui::vec2(w.max(28.0), 26.0), egui::Sense::hover());
                                ui.painter().rect_filled(r.translate(egui::vec2(0.0, 2.0)), 6.0, t.edge);
                                ui.painter().rect_filled(r, 6.0, t.button);
                                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, cap, font, pal.text);
                            }
                            ui.add_space(6.0);
                            ui.label(*what);
                        });
                    }
                }
            });
        });
    });
}
