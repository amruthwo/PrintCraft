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
        Dialog::Borders(Box::new(BorderState {
            style: 0,
            line: Rgba::hex("#2f6fb0"),
            fill: Rgba::hex("#f2b631"),
            thickness: 18.0,
            inset: 0.25,
            previews: Vec::new(),
        }))
    }
    pub fn ai() -> Self {
        Dialog::Ai(Box::new(AiState {
            prompt: String::new(),
            key: String::new(),
            provider: String::new(),
            job: None,
            error: None,
        }))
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
        Dialog::Signature(Box::new(SignatureState {
            name: "Your Name".into(),
            family: crate::fonts::SCRIPT_FAMILY.into(),
            size: 32.0,
            color: Rgba::hex("#1d3f8a"),
        }))
    }
}

fn preview_of(
    app: &App,
    ctx: &egui::Context,
    item: &Item,
    ppi: f32,
    name: String,
) -> Option<TextureHandle> {
    let r = crate::raster::render_item(item, &app.doc, &app.fonts, &app.pics, ppi)?;
    let rgba = crate::raster::pixmap_to_rgba(&r.pixmap);
    Some(ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(
            [r.pixmap.width() as usize, r.pixmap.height() as usize],
            &rgba,
        ),
        egui::TextureOptions::LINEAR,
    ))
}

/// Shows the windows this module owns. Returns None for other dialogs.
pub fn show(
    ctx: &egui::Context,
    app: &mut App,
    d: &mut Dialog,
    acts: &mut Vec<Act>,
) -> Option<bool> {
    let mut open = true;
    let mut close = false;
    match d {
        Dialog::Help { query } => {
            window("Help Topics")
                .open(&mut open)
                .default_size([560.0, 520.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("🔍");
                        ui.add(
                            egui::TextEdit::singleline(query)
                                .hint_text("What do you need help with?")
                                .desired_width(f32::INFINITY),
                        );
                    });
                    ui.separator();
                    let q = query.to_lowercase();
                    let words: Vec<&str> = q.split_whitespace().collect();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let mut any = false;
                        for (title, body) in crate::help::TOPICS {
                            let text = format!("{title} {body}").to_lowercase();
                            if words.iter().all(|w| text.contains(w)) {
                                any = true;
                                egui::CollapsingHeader::new(RichText::new(title).bold().size(15.0))
                                    .default_open(!words.is_empty())
                                    .show(ui, |ui| {
                                        ui.label(body);
                                    });
                            }
                        }
                        if !any {
                            ui.label("No help topic matches. Try fewer or different words.");
                        }
                    });
                });
        }
        Dialog::Settings => settings(ctx, app, &mut open),
        Dialog::Components(st) => component_sheet(ctx, app, st, &mut open),
        #[cfg(not(target_arch = "wasm32"))]
        Dialog::DropOnPicture {
            drop,
            target,
            at,
            remember,
        } => {
            let mut choice = None;
            window("Picture dropped on a picture").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
                ui.label("You let go of a picture on top of one that's already on the page.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let big = egui::vec2(170.0, 34.0);
                    if ui.add(egui::Button::new(RichText::new("Swap pictures").bold()).min_size(big)).on_hover_text("The new picture takes the old one's place and size, keeping its frame, shadow and turn.").clicked() {
                        choice = Some(crate::model::DropOnPicture::Swap);
                    }
                    if ui.add(egui::Button::new("Add it separately").min_size(big)).on_hover_text("Both pictures stay; the new one goes on top, where you let go.").clicked() {
                        choice = Some(crate::model::DropOnPicture::Add);
                    }
                });
                ui.add_space(8.0);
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
                Dialog::RenameTab { index, name } | Dialog::RenamePage { index, name } => {
                    (*index, name)
                }
                _ => unreachable!(),
            };
            let mut ok = false;
            window(if page { "Rename Page" } else { "Rename Tab" })
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    let r = ui.text_edit_singleline(name);
                    r.request_focus();
                    ok = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        ok |= ui.button("OK").clicked();
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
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
            let name = app
                .tab_views()
                .get(i)
                .map(|t| t.0.clone())
                .unwrap_or_default();
            window("Save changes?")
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label(format!("“{name}” has changes that aren't saved yet."));
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Save").bold())
                                    .min_size(egui::vec2(90.0, 28.0)),
                            )
                            .clicked()
                        {
                            app.switch_tab(i);
                            app.save(ctx, false);
                            if !app.dirty {
                                app.close_tab(app.active);
                            }
                            close = true;
                        }
                        if ui.button("Don't Save").clicked() {
                            app.close_tab(i);
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
        }
        Dialog::ConfirmQuit => {
            let unsaved = app.unsaved();
            window("Save before closing?").open(&mut open).resizable(false).collapsible(false).show(ctx, |ui| {
                ui.label("These projects have changes that aren't saved yet:");
                for n in &unsaved {
                    ui.label(format!("  • {n}"));
                }
                ui.label(RichText::new("PrintCraft also keeps a safety copy, offered back next time if you don't save.").weak());
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Save All").bold()).min_size(egui::vec2(100.0, 28.0))).clicked() {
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
                    if ui.button("Close Without Saving").clicked() {
                        for t in &app.tabs {
                            crate::recovery::forget(t.recovery_id);
                        }
                        crate::recovery::forget(app.recovery_id);
                        app.quit = true;
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        }
        Dialog::Recover(list) => {
            let mut done = false;
            window("Bring back your work?").open(&mut open).resizable(false).show(ctx, |ui| {
                ui.label("PrintCraft didn't close normally last time. These projects were saved for you:");
                let mut restore = None;
                let mut discard = None;
                for (k, (id, name, doc)) in list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("• {name} ({})", doc.kind.label()));
                        if ui.button("Bring Back").clicked() {
                            restore = Some(k);
                        }
                        if ui.button("Throw Away").clicked() {
                            discard = Some((k, *id));
                        }
                    });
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
                ui.add_space(6.0);
                if ui.button("Bring Back All").clicked() {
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
            window("Shapes")
                .open(&mut open)
                .default_size([520.0, 520.0])
                .show(ctx, |ui| {
                    let is_text = matches!(
                        app.first_selected().map(|i| &i.content),
                        Some(Content::Text { .. })
                    );
                    ui.label(if is_text {
                        "Pick a shape for the selected text; the words will follow it."
                    } else {
                        "Click a shape to put it on the page."
                    });
                    let fill = app.fill_color;
                    let line = app.line_color;
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for o in Outline::ALL {
                                let key = egui::Id::new((
                                    "shape-prev",
                                    o.label(),
                                    fill.0,
                                    fill.1,
                                    fill.2,
                                ));
                                let tex: Option<TextureHandle> =
                                    ui.ctx().data(|d| d.get_temp(key)).or_else(|| {
                                        let mut it = Item::new(
                                            0,
                                            Frame::new(0.0, 0.0, 0.7, 0.7),
                                            Content::Shape { outline: o },
                                        );
                                        it.fill = if fill.is_clear() {
                                            Rgba::hex("#2f8fd8")
                                        } else {
                                            fill
                                        };
                                        it.stroke = line;
                                        it.stroke_pt = 1.5;
                                        let t = preview_of(
                                            app,
                                            ctx,
                                            &it,
                                            100.0,
                                            format!("shape-{}", o.label()),
                                        );
                                        if let Some(t) = &t {
                                            ui.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
                                        }
                                        t
                                    });
                                let (r, resp) = ui.allocate_exact_size(
                                    egui::vec2(96.0, 104.0),
                                    egui::Sense::click(),
                                );
                                let v = ui.visuals();
                                ui.painter().rect_filled(
                                    r,
                                    8.0,
                                    if resp.hovered() {
                                        v.widgets.hovered.weak_bg_fill
                                    } else {
                                        v.widgets.inactive.weak_bg_fill
                                    },
                                );
                                if let Some(t) = tex {
                                    ui.painter().image(
                                        t.id(),
                                        egui::Rect::from_center_size(
                                            r.center_top() + egui::vec2(0.0, 42.0),
                                            egui::vec2(70.0, 70.0),
                                        ),
                                        egui::Rect::from_min_max(
                                            egui::pos2(0.0, 0.0),
                                            egui::pos2(1.0, 1.0),
                                        ),
                                        Color32::WHITE,
                                    );
                                }
                                ui.painter().text(
                                    r.center_bottom() - egui::vec2(0.0, 6.0),
                                    egui::Align2::CENTER_BOTTOM,
                                    o.label(),
                                    egui::FontId::proportional(11.5),
                                    v.text_color(),
                                );
                                if resp.clicked() {
                                    pick = Some((o, is_text));
                                }
                            }
                        });
                    });
                });
            if let Some((o, is_text)) = pick {
                if is_text {
                    app.checkpoint();
                    let ids = app.selected.clone();
                    for it in app
                        .page_mut()
                        .items
                        .iter_mut()
                        .filter(|i| ids.contains(&i.id))
                    {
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
                ui.label("Type the name to write:");
                ui.text_edit_singleline(&mut s.name);
                ui.horizontal(|ui| {
                    ui.label("Handwriting:");
                    egui::ComboBox::from_id_salt("sigfont").selected_text(s.family.clone()).width(200.0).show_ui(ui, |ui| {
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
                });
                ui.horizontal(|ui| {
                    crate::widgets::slider(ui, &mut s.size, 14.0..=72.0, |s| s.text("Size"));
                    crate::dialogs::color_row(ui, &mut app.settings, &mut app.eyedropper, "Ink", &mut s.color);
                });
                ui.label(RichText::new("More handwriting fonts: Online > Online Fonts (try Great Vibes, Pacifico, Satisfy or Allura).").weak().size(12.0));
                let look = TextLook { family: s.family.clone(), size: s.size, color: s.color, ..Default::default() };
                let it = Item::new(0, Frame::new(0.0, 0.0, 4.0, s.size / 72.0 * 1.6 + 0.1), Content::Text { text: s.name.clone(), look, shape: None, fit: false, runs: Vec::new() });
                if let Some(t) = preview_of(app, ctx, &it, 90.0, "sig-preview".into()) {
                    egui::Frame::new().fill(Color32::WHITE).corner_radius(8.0).inner_margin(8.0).show(ui, |ui| {
                        ui.add(egui::Image::new(&t).max_width(380.0));
                    });
                }
                add = ui.add(egui::Button::new("Add to Page").min_size(egui::vec2(110.0, 28.0))).clicked();
            });
            if add {
                let look = TextLook {
                    family: s.family.clone(),
                    size: s.size,
                    color: s.color,
                    ..Default::default()
                };
                let h = s.size / 72.0 * 1.6 + 0.1;
                app.add_item(
                    4.0,
                    h,
                    Content::Text {
                        text: s.name.clone(),
                        look,
                        shape: None,
                        fit: false,
                        runs: Vec::new(),
                    },
                );
                close = true;
            }
        }
        Dialog::Ai(a) => ai_window(ctx, app, a, &mut open),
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
    .filter(|(_, n)| desktop || !matches!(*n, "Updates" | "Troubleshooting"))
    .collect();
    app.settings_section = app.settings_section.min(sections.len() - 1);
    let pal = crate::theme::palette(app.settings.look);
    window("Settings").open(open).default_size([780.0, 540.0]).show(ctx, |ui| {
        let mut changed = false;
        let mut refit = false;
        let mut check_now = false;
        egui::Panel::left("settings-sections").resizable(false).exact_size(190.0).show(ui, |ui| {
            ui.add_space(4.0);
            for (k, (icon, name)) in sections.iter().enumerate() {
                let on = app.settings_section == k;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(176.0, 42.0), egui::Sense::click());
                let v = ui.visuals();
                if on {
                    ui.painter().rect_filled(r, 8.0, pal.accent);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 8.0, v.widgets.hovered.weak_bg_fill);
                }
                let ink = if on { pal.accent_text } else { v.text_color() };
                let icon_r = egui::Rect::from_center_size(r.left_center() + egui::vec2(24.0, 0.0), egui::vec2(24.0, 24.0));
                crate::icons::paint(ui.painter(), icon_r, *icon, ink);
                ui.painter().text(r.left_center() + egui::vec2(46.0, 0.0), egui::Align2::LEFT_CENTER, *name, egui::FontId::proportional(15.5), ink);
                if resp.clicked() {
                    app.settings_section = k;
                }
                ui.add_space(4.0);
            }
        });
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
                            changed |= crate::widgets::check(ui, &mut s.follow_system, "Same as my computer").changed();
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
                        card(ui, "Accent colour", "The colour of the open section, the selected buttons and the main buttons.", |ui| {
                            ui.horizontal(|ui| {
                                for a in crate::theme::Accent::ALL {
                                    let (on_light, on_dark) = a.colours();
                                    let colour = if s.look == crate::theme::Look::Light { on_light } else { on_dark };
                                    let (r, resp) = ui.allocate_exact_size(egui::vec2(76.0, 64.0), egui::Sense::click());
                                    let chosen = s.accent == a;
                                    if resp.hovered() || chosen {
                                        ui.painter().rect_filled(r, 10.0, ui.visuals().widgets.hovered.weak_bg_fill);
                                    }
                                    let dot = r.center_top() + egui::vec2(0.0, 22.0);
                                    ui.painter().circle_filled(dot, 15.0, colour);
                                    if chosen {
                                        ui.painter().circle_stroke(dot, 19.0, egui::Stroke::new(2.0, colour));
                                        ui.painter().text(dot, egui::Align2::CENTER_CENTER, "✔", egui::FontId::proportional(14.0), if s.look == crate::theme::Look::Light { egui::Color32::WHITE } else { egui::Color32::from_rgb(0x1C, 0x1B, 0x1B) });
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
                        card(ui, "Layout", "Where the tools are.", |ui| {
                            changed |= crate::widgets::radio_value(ui, &mut s.modern, false, "Classic: a tool panel on the left and toolbars along the top").changed();
                            ui.add_space(4.0);
                            changed |= crate::widgets::radio_value(ui, &mut s.modern, true, "Modern: a side bar with big buttons").changed();
                        });
                        card(ui, "Rulers", "Inch marks along the top and left of the page.", |ui| {
                            changed |= crate::widgets::check(ui, &mut s.show_rulers, "Show rulers").changed();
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
                            changed |= crate::widgets::check(ui, &mut s.show_printable, "Show the dotted line").changed();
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
                            changed |= crate::widgets::check(ui, &mut s.snap_grid, "Also snap to the ruler marks (every 1/16 inch)").changed();
                            hint(ui, "Hold Alt while dragging to move freely.");
                        });
                        card(ui, "Guidelines", "Click a ruler to add a line you can line things up against. Guidelines never print.", |ui| {
                            changed |= crate::widgets::check(ui, &mut s.show_guides, "Show guidelines").changed();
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
                                changed |= ui.add(egui::TextEdit::singleline(&mut s.ai_key).password(true).desired_width(260.0)).changed();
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
                            changed |= crate::widgets::check(ui, &mut s.check_updates, "Look for a new version once a day").changed();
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
    card(
        ui,
        "Drawing the window",
        "If PrintCraft's window flickers, shows scrambled pictures, or closes as it starts, try safe drawing. It doesn't use the graphics chip, so it's a little slower.",
        |ui| {
            let mut mode = crate::gfx::saved();
            let was = mode;
            crate::widgets::radio_value(ui, &mut mode, Mode::Auto, "Automatic (recommended)");
            ui.add_space(4.0);
            crate::widgets::radio_value(ui, &mut mode, Mode::Software, "Safe drawing");
            if mode != was {
                crate::gfx::save(mode);
            }
            hint(
                ui,
                "Takes effect the next time PrintCraft starts. PrintCraft also switches to safe drawing by itself if its window fails to open.",
            );
        },
    );
    card(
        ui,
        "Start-up log",
        "Notes about how PrintCraft started: the graphics chip, its driver, and anything that went wrong. Help > Report a Problem includes it.",
        |ui| {
            if let Some(p) = crate::gfx::log_path()
                && ui.button("Open the start-up log").clicked()
            {
                crate::platform::open_path(&p);
            }
        },
    );
}

#[cfg(target_arch = "wasm32")]
fn troubleshooting(_ui: &mut egui::Ui) {}

fn borders(ctx: &egui::Context, app: &mut App, b: &mut BorderState, open: &mut bool) {
    let mut add = false;
    window("Borders")
        .open(open)
        .default_size([620.0, 600.0])
        .show(ctx, |ui| {
            ui.label("Pick a border, then adjust its colors and thickness.");
            let mut redo = b.previews.len() != crate::raster::BORDER_NAMES.len();
            ui.horizontal(|ui| {
                redo |= crate::dialogs::color_row(
                    ui,
                    &mut app.settings,
                    &mut app.eyedropper,
                    "Main color",
                    &mut b.line,
                );
                redo |= crate::dialogs::color_row(
                    ui,
                    &mut app.settings,
                    &mut app.eyedropper,
                    "Second color",
                    &mut b.fill,
                );
            });
            redo |= crate::widgets::slider(ui, &mut b.thickness, 6.0..=60.0, |s| {
                s.text("Thickness (points)")
            })
            .changed();
            crate::widgets::slider(ui, &mut b.inset, 0.0..=1.0, |s| {
                s.text("Distance from the paper edge (in)")
            });
            if redo {
                b.previews = crate::raster::BORDER_NAMES
                    .iter()
                    .enumerate()
                    .map(|(k, n)| {
                        let mut it = Item::new(
                            0,
                            Frame::new(0.0, 0.0, 1.5, 1.9),
                            Content::Border { style: k as u8 },
                        );
                        it.stroke = b.line;
                        it.fill = b.fill;
                        it.stroke_pt = b.thickness * 0.35;
                        preview_of(app, ctx, &it, 70.0, format!("border-{n}"))
                    })
                    .collect();
            }
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (k, n) in crate::raster::BORDER_NAMES.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(
                                egui::vec2(120.0, 160.0),
                                egui::Sense::click(),
                            );
                            let v = ui.visuals();
                            let on = b.style as usize == k;
                            ui.painter().rect_filled(
                                r,
                                8.0,
                                if on {
                                    v.selection.bg_fill.gamma_multiply(0.35)
                                } else if resp.hovered() {
                                    v.widgets.hovered.weak_bg_fill
                                } else {
                                    v.widgets.inactive.weak_bg_fill
                                },
                            );
                            if let Some(Some(t)) = b.previews.get(k) {
                                let img = egui::Rect::from_center_size(
                                    r.center_top() + egui::vec2(0.0, 68.0),
                                    egui::vec2(98.0, 124.0),
                                );
                                ui.painter().rect_filled(img, 2.0, Color32::WHITE);
                                ui.painter().image(
                                    t.id(),
                                    img,
                                    egui::Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            }
                            ui.painter().text(
                                r.center_bottom() - egui::vec2(0.0, 5.0),
                                egui::Align2::CENTER_BOTTOM,
                                *n,
                                egui::FontId::proportional(11.5),
                                v.text_color(),
                            );
                            if resp.clicked() {
                                b.style = k as u8;
                            }
                            if resp.double_clicked() {
                                add = true;
                            }
                        }
                    });
                });
            ui.horizontal(|ui| {
                add |= ui
                    .add(egui::Button::new("Add Border").min_size(egui::vec2(110.0, 28.0)))
                    .clicked();
                let has = app
                    .first_selected()
                    .is_some_and(|i| matches!(i.content, Content::Border { .. }));
                if ui
                    .add_enabled(has, egui::Button::new("Change Selected Border"))
                    .clicked()
                {
                    app.checkpoint();
                    let ids = app.selected.clone();
                    let (st, line, fill, th) = (b.style, b.line, b.fill, b.thickness);
                    for it in app
                        .page_mut()
                        .items
                        .iter_mut()
                        .filter(|i| ids.contains(&i.id))
                    {
                        if let Content::Border { style } = &mut it.content {
                            *style = st;
                            it.stroke = line;
                            it.fill = fill;
                            it.stroke_pt = th;
                        }
                    }
                }
            });
        });
    if add {
        app.checkpoint();
        let id = app.doc.fresh_id();
        let (w, h) = (app.doc.width, app.doc.height);
        let m = b.inset.min(w.min(h) / 3.0);
        let mut it = Item::new(
            id,
            Frame::new(m, m, w - 2.0 * m, h - 2.0 * m),
            Content::Border { style: b.style },
        );
        it.stroke = b.line;
        it.fill = b.fill;
        it.stroke_pt = b.thickness;
        app.page_mut().items.insert(0, it);
        app.selected = vec![id];
    }
}

fn ai_window(ctx: &egui::Context, app: &mut App, a: &mut AiState, open: &mut bool) {
    if a.provider.is_empty() && a.key.is_empty() {
        a.provider = if app.settings.ai_provider == "openai" {
            "openai".into()
        } else {
            "gemini".into()
        };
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
    window("AI Pictures").open(open).default_size([520.0, 420.0]).show(ctx, |ui| {
        ui.label("Describe the picture you'd like, and it will be drawn for you.");
        ui.horizontal(|ui| {
            ui.label("Service:");
            crate::widgets::radio_value(ui, &mut a.provider, "gemini".to_string(), "Google Gemini");
            crate::widgets::radio_value(ui, &mut a.provider, "openai".to_string(), "OpenAI (paid)");
        });
        let needs_key = true;
        if needs_key && a.key.trim().is_empty() {
            egui::Frame::new().fill(ui.visuals().widgets.inactive.weak_bg_fill).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
                ui.label(RichText::new("One-time setup").bold());
                if a.provider == "openai" {
                    ui.label("1. Click the button to open OpenAI in your browser and sign in.\n2. Create a key and copy it.\n3. Paste it below. (OpenAI charges a few cents per picture.)");
                } else {
                    ui.label("1. Click the button to open Google AI Studio in your browser and sign in with your Google account.\n2. Click \"Create API key\" and copy it.\n3. Paste it below. It's free to start with.");
                }
                if ui.button("Open the sign-in page").clicked() {
                    crate::ai::open_in_browser(if a.provider == "openai" { crate::ai::OPENAI_KEY_PAGE } else { crate::ai::GEMINI_KEY_PAGE });
                }
            });
        }
        if needs_key {
            ui.horizontal(|ui| {
                ui.label("Key:");
                ui.add(egui::TextEdit::singleline(&mut a.key).password(true).desired_width(280.0));
                if ui.button("Paste").clicked()
                    && let Some(t) = crate::platform::clipboard_text()
                {
                    a.key = t.trim().to_string();
                }
            });
        }
        ui.add_space(6.0);
        ui.label("Your picture:");
        ui.add(egui::TextEdit::multiline(&mut a.prompt).hint_text("e.g. a watercolor of a red barn with sunflowers, white background").desired_rows(3).desired_width(f32::INFINITY));
        if let Some(e) = &a.error {
            ui.colored_label(Color32::from_rgb(200, 60, 60), e.as_str());
        }
        ui.horizontal(|ui| {
            let busy = a.job.is_some();
            if busy {
                ui.spinner();
                ui.label("Drawing… this can take up to a minute.");
            } else if ui.add_enabled(!a.prompt.trim().is_empty() && (!needs_key || !a.key.trim().is_empty()), egui::Button::new("Create Picture").min_size(egui::vec2(130.0, 28.0))).clicked() {
                app.settings.ai_provider = a.provider.clone();
                app.settings.ai_key = a.key.trim().to_string();
                app.settings.save();
                a.error = None;
                a.job = Some(crate::ai::generate(&a.provider, &a.key, &a.prompt, ctx));
            }
        });
        ui.label(RichText::new("Pictures are also saved to My Art. Your key stays on this computer and is only sent to the service you chose.").weak().size(12.0));
    });
}

fn print_window(
    ctx: &egui::Context,
    app: &mut App,
    p: &mut PrintState,
    open: &mut bool,
    close: &mut bool,
) {
    if p.preview_key.is_none() && app.doc.kind == crate::kinds::Kind::IronOn {
        p.opts.mirror = true;
    }
    let sheets = crate::export::arranged_sheets(&app.doc, &p.opts);
    p.opts.dpi = [150.0, 200.0, 300.0][p.quality as usize];
    p.opts.sheets = match p.which {
        1 => (0..sheets.len())
            .filter(|i| sheets[*i].places.iter().any(|pl| pl.panel == app.panel))
            .collect(),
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
                Some(ctx.load_texture(
                    format!("print-sheet{i}"),
                    egui::ColorImage::from_rgba_unmultiplied(
                        [pm.width() as usize, pm.height() as usize],
                        &rgba,
                    ),
                    egui::TextureOptions::LINEAR,
                ))
            })
            .collect();
        p.at = p.at.min(p.pages.len().saturating_sub(1));
        p.preview_key = Some(key);
    }
    let mut go = false;
    let mut test = false;
    window("Print").open(open).default_size([900.0, 640.0]).show(ctx, |ui| {
        egui::Panel::left("print-options").exact_size(300.0).resizable(false).show(ui, |ui| {
            ui.heading(app.doc.kind.label());
            ui.label(RichText::new(format!("{} sheet{} of paper", sheets.len(), if sheets.len() == 1 { "" } else { "s" })).weak());
            ui.add_space(6.0);
            ui.label(RichText::new("Printer").bold());
            let current = p.opts.printer.clone().unwrap_or_else(|| "System default".into());
            egui::ComboBox::from_id_salt("printer").selected_text(current).width(260.0).show_ui(ui, |ui| {
                if ui.selectable_label(p.opts.printer.is_none(), "System default").clicked() {
                    p.opts.printer = None;
                }
                for pr in &p.printers {
                    if ui.selectable_label(p.opts.printer.as_deref() == Some(pr.as_str()), pr).clicked() {
                        p.opts.printer = Some(pr.clone());
                    }
                }
            });
            #[cfg(target_os = "windows")]
            {
                let tuned = p.opts.driver.as_ref().is_some_and(|(pr, _)| Some(pr.as_str()) == p.opts.printer.as_deref() || p.opts.printer.is_none());
                if ui.button(if tuned { "Printer settings… (changed)" } else { "Printer settings…" }).on_hover_text("The printer's own choices: paper tray, paper type, print quality").clicked() {
                    if let Err(e) = crate::winprint::printer_settings(&mut p.opts, sheets.first()) {
                        app.toast = Some((e, ctx.input(|i| i.time) + 6.0));
                    }
                }
            }
            crate::widgets::stepper(ui, &mut p.opts.copies, 1, 99, "Copies:");
            ui.add_space(6.0);
            ui.label(RichText::new("What to print").bold());
            crate::widgets::radio_value(ui, &mut p.which, 0, "Everything");
            crate::widgets::radio_value(ui, &mut p.which, 1, "Just the page I'm on");
            ui.horizontal(|ui| {
                crate::widgets::radio_value(ui, &mut p.which, 2, "Sheets:");
                ui.add_enabled(p.which == 2, egui::TextEdit::singleline(&mut p.range).hint_text("e.g. 1-2, 4").desired_width(100.0));
            });
            if crate::merge::has_fields(&app.doc) {
                ui.add_space(6.0);
                ui.label(RichText::new("Address merge").bold());
                if app.settings.contacts.is_empty() {
                    ui.label(RichText::new("Add people in the Address Book to print one for each of them.").weak().size(12.0));
                } else {
                    ui.label(RichText::new("Print one for each person ticked:").weak().size(12.0));
                    ui.horizontal(|ui| {
                        if ui.small_button("Everyone").clicked() {
                            p.opts.merge = app.settings.contacts.clone();
                        }
                        if ui.small_button("No one").clicked() {
                            p.opts.merge.clear();
                        }
                    });
                    egui::ScrollArea::vertical().id_salt("merge-people").max_height(130.0).show(ui, |ui| {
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
                        ui.label(RichText::new("No one ticked: the «fields» print as they are.").weak().size(12.0));
                    }
                }
            }
            ui.add_space(6.0);
            ui.label(RichText::new("Quality").bold());
            ui.horizontal(|ui| {
                crate::widgets::radio_value(ui, &mut p.quality, 0, "Draft");
                crate::widgets::radio_value(ui, &mut p.quality, 1, "Normal");
                crate::widgets::radio_value(ui, &mut p.quality, 2, "Best");
            });
            crate::widgets::check(ui, &mut p.opts.gray, "Black and white (saves color ink)");
            let mut fit = p.opts.fit_margin.is_some();
            if crate::widgets::check(ui, &mut fit, "Shrink to fit the printable area").on_hover_text("Use if edges get cut off").changed() {
                p.opts.fit_margin = fit.then_some(app.settings.printable_margin);
            }
            if matches!(app.doc.kind, crate::kinds::Kind::Label | crate::kinds::Kind::BusinessCard | crate::kinds::Kind::CardQuarter | crate::kinds::Kind::CardHalf | crate::kinds::Kind::NoteCard) {
                crate::widgets::check(ui, &mut p.opts.cut_marks, "Add cut marks");
            }
            crate::widgets::check(ui, &mut p.opts.two_sided, "Print on both sides (if your printer can)");
            if p.opts.two_sided {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    crate::widgets::radio_value(ui, &mut p.opts.short_edge, false, "Flip on long edge");
                    crate::widgets::radio_value(ui, &mut p.opts.short_edge, true, "Flip on short edge");
                });
                ui.label(RichText::new("Long edge: turn pages like a book. Short edge: flip up like a notepad (used for folded cards).").weak().size(12.0));
            }
            if matches!(app.doc.kind, crate::kinds::Kind::Label | crate::kinds::Kind::BusinessCard) {
                crate::widgets::stepper(ui, &mut p.opts.start_at, 1, 80, "Start at position:").then(|| ());
                ui.label(RichText::new("Use the rest of a partly used sheet: count across, then down.").weak().size(12.0));
            }
            egui::CollapsingHeader::new("More printing choices").show(ui, |ui| {
                crate::widgets::check(ui, &mut p.opts.mirror, "Mirror (for iron-on transfers)");
                crate::widgets::check(ui, &mut p.opts.reverse, "Print the last sheet first");
                ui.label("Line-up adjustment (if prints come out shifted):");
                ui.horizontal(|ui| {
                    crate::widgets::number(ui, &mut p.opts.nudge.0, -0.5..=0.5, 0.01, |d| d.speed(0.01).prefix("Right ").suffix(" in"));
                    crate::widgets::number(ui, &mut p.opts.nudge.1, -0.5..=0.5, 0.01, |d| d.speed(0.01).prefix("Down ").suffix(" in"));
                });
            });
            if matches!(app.doc.kind, crate::kinds::Kind::CardHalf | crate::kinds::Kind::NoteCard) && !p.opts.two_sided {
                ui.label(RichText::new("Tip: after the first sheet prints, put it back in blank side up for the inside.").weak().size(12.0));
            }
            if app.doc.kind == crate::kinds::Kind::NoteCard {
                ui.label(RichText::new("Two cards print on each sheet: cut it in half, then fold each card.").weak().size(12.0));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                go = ui.add(egui::Button::new(RichText::new("🖨 Print").size(16.0).bold()).min_size(egui::vec2(110.0, 34.0))).clicked();
                if ui.button("Cancel").clicked() {
                    *close = true;
                }
            });
            ui.add_space(6.0);
            if ui.button("Save as PDF Instead...").clicked() {
                match crate::platform::save_file("My Project.pdf", &[("PDF", &["pdf"])], |_| crate::export::pdf_bytes(&app.doc, &app.fonts, &app.pics, &p.opts)) {
                    Ok(Some(_)) => app.notify("Saved as PDF.", ctx),
                    Ok(None) => {}
                    Err(e) => app.notify(e, ctx),
                }
            }
            test = ui.button("Print a Test Page").on_hover_text("Shows how close to the edge your printer can print").clicked();
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(p.at > 0, egui::Button::new("◀")).clicked() {
                    p.at -= 1;
                }
                ui.label(format!("Sheet {} of {}", (p.at + 1).min(p.pages.len()), p.pages.len()));
                if ui.add_enabled(p.at + 1 < p.pages.len(), egui::Button::new("▶")).clicked() {
                    p.at += 1;
                }
                ui.separator();
                if ui.button("−").on_hover_text("Smaller").clicked() {
                    p.zoom = (p.zoom / 1.25).max(0.5);
                }
                ui.label(format!("{:.0}%", p.zoom * 100.0));
                if ui.button("+").on_hover_text("Bigger").clicked() {
                    p.zoom = (p.zoom * 1.25).min(4.0);
                }
                if ui.button("Fit").clicked() {
                    p.zoom = 1.0;
                }
            });
            // Fit the whole sheet in the space left (zoom 100% = fits).
            let thumbs = if p.pages.len() > 1 { 90.0 } else { 0.0 };
            let avail = ui.available_size() - egui::vec2(24.0, 30.0 + thumbs);
            egui::ScrollArea::both().max_height(avail.y + 24.0).show(ui, |ui| {
                if let Some(t) = p.pages.get(p.at) {
                    let s = t.size_vec2();
                    let k = (avail.x / s.x).min(avail.y / s.y).max(0.05) * p.zoom;
                    egui::Frame::new().fill(Color32::from_gray(150)).inner_margin(10.0).show(ui, |ui| {
                        let (r, _) = ui.allocate_exact_size(s * k, egui::Sense::hover());
                        ui.painter().rect_filled(r.translate(egui::vec2(3.0, 4.0)), 0.0, Color32::from_black_alpha(80));
                        ui.painter().image(t.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        // Printable area.
                        let m = app.settings.printable_margin * 60.0 * k;
                        if app.settings.show_printable && m > 0.0 {
                            ui.painter().rect_stroke(r.shrink(m), 0.0, egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(200, 60, 60, 140)), egui::StrokeKind::Middle);
                        }
                    });
                }
            });
            if p.pages.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for (i, t) in p.pages.iter().enumerate() {
                        let r = ui.add(egui::Button::image(egui::Image::new(t).max_height(70.0)).selected(i == p.at));
                        if r.clicked() {
                            p.at = i;
                        }
                    }
                });
            }
        });
    });
    if go {
        match crate::export::print_with(&app.doc, &app.fonts, &app.pics, &p.opts) {
            Ok(m) => app.notify(m, ctx),
            Err(e) => app
                .dialogs
                .push(Dialog::message("Printing didn't work", &e)),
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
    colour: usize,
    combo: usize,
    bold: bool,
}

impl Default for ComponentDemo {
    fn default() -> Self {
        Self {
            seg: 1,
            chip: 0,
            switch_on: true,
            switch_off: false,
            check: true,
            radio: 0,
            text: "Spring Bake Sale".into(),
            search: String::new(),
            size: 18.0,
            copies: 2,
            colour: 2,
            combo: 0,
            bold: true,
        }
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
    window("Components")
        .open(open)
        .default_size([1180.0, 860.0])
        .show(ctx, |ui| {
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
                    let _ = ui.button("🔍 Find pictures");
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
                    if ui
                        .add(egui::Button::selectable(st.bold, RichText::new("B").bold()))
                        .clicked()
                    {
                        st.bold = !st.bold;
                    }
                    let _ = ui.add(egui::Button::selectable(
                        false,
                        RichText::new("I").italics(),
                    ));
                    let _ = ui.add(egui::Button::selectable(
                        false,
                        RichText::new("U").underline(),
                    ));
                });
                heading(ui, "ONE OF A FEW");
                w::segmented(ui, &mut st.seg, &["Left", "Middle", "Right"]);
                heading(ui, "CHIPS");
                ui.horizontal_wrapped(|ui| {
                    for (i, c) in ["All", "Cards", "Signs", "Labels", "Calendars"]
                        .iter()
                        .enumerate()
                    {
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
                w::section_bar(
                    ui,
                    Icon::Picture,
                    egui::Color32::from_rgb(58, 154, 217),
                    "Pictures",
                    false,
                );
                ui.add_space(4.0);
                w::section_bar(
                    ui,
                    Icon::Letter,
                    egui::Color32::from_rgb(242, 182, 49),
                    "Text Tools",
                    true,
                );
                ui.label(RichText::new("  Insert Text Box").size(13.0));
                ui.label(RichText::new("  Insert Headline").size(13.0));

                let ui = &mut cols[1];
                heading(ui, "TYPING");
                ui.add(egui::TextEdit::singleline(&mut st.text).desired_width(260.0));
                w::search(ui, &mut st.search, "Search tools, settings, help", 260.0);
                heading(ui, "LISTS");
                egui::ComboBox::from_id_salt("demo-combo")
                    .width(200.0)
                    .selected_text(["Letter", "A4", "Legal"][st.combo])
                    .show_ui(ui, |ui| {
                        for (i, n) in ["Letter", "A4", "Legal"].iter().enumerate() {
                            ui.selectable_value(&mut st.combo, i, *n);
                        }
                    });
                heading(ui, "NUMBERS");
                w::stepper(ui, &mut st.copies, 1, 99, "Copies");
                w::slider(ui, &mut st.size, 6.0..=96.0, |s| {
                    s.text("Size").suffix(" pt")
                });
                heading(ui, "CHOICES");
                crate::widgets::check(ui, &mut st.check, "Show the dotted line");
                crate::widgets::radio_value(
                    ui,
                    &mut st.radio,
                    0,
                    "Every page, one above the other",
                );
                crate::widgets::radio_value(ui, &mut st.radio, 1, "Every page, side by side");
                w::switch(ui, &mut st.switch_on, "Snap to the ruler marks");
                w::switch(ui, &mut st.switch_off, "Show guidelines");
                heading(ui, "COLOURS");
                ui.horizontal(|ui| {
                    let colours = [
                        (0xE6, 0x3B, 0x3B),
                        (0xF2, 0xB6, 0x31),
                        (0x0F, 0x6E, 0x6A),
                        (0x2E, 0x4F, 0xD8),
                        (0x7A, 0x2E, 0x8C),
                        (0x1C, 0x1B, 0x1B),
                        (0xFF, 0xFF, 0xFF),
                    ];
                    for (i, (r, g, b)) in colours.iter().enumerate() {
                        if w::swatch(
                            ui,
                            egui::Color32::from_rgb(*r, *g, *b),
                            st.colour == i,
                            "A colour",
                        )
                        .clicked()
                        {
                            st.colour = i;
                        }
                    }
                });

                let ui = &mut cols[2];
                heading(ui, "CARDS");
                w::card(
                    ui,
                    "Snapping",
                    "While you drag, things pull toward the page edges and each other.",
                    |ui| {
                        w::switch(ui, &mut st.switch_on, "Snap");
                        w::hint(ui, "Hold Alt while dragging to move freely.");
                    },
                );
                heading(ui, "A SMALL WINDOW'S BUTTONS");
                egui::Frame::new()
                    .fill(ui.visuals().window_fill)
                    .stroke(egui::Stroke::new(
                        1.0,
                        crate::theme::tones(app.settings.look).line,
                    ))
                    .corner_radius(16)
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Save changes?").size(16.0).bold());
                        ui.label("“Bake sale” has changes that aren't saved yet.");
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            w::primary(ui, "Save");
                            let _ = ui.button("Don't Save");
                            w::tertiary(ui, "Cancel");
                        });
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
