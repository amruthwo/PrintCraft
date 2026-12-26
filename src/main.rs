//! PrintCraft: make cards, signs, banners, labels and more, then print them.
//!
//! Usage: `printcraft [project file]` or `printcraft --screenshot out.png`.

// A window app on Windows: no black console window behind it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// The browser version leaves out the desktop-only parts (command line,
// printers, folders), so some code is unused there.
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]

mod app;
mod calendar;
mod canvas;
mod colors;
mod effects;
mod help;
mod kind_icons;
mod library;
mod recovery;
mod ai;
mod windows;
mod widgets;
mod modern;
mod phone;
mod phone_tools;
mod ring;
mod cli;
mod chrome;
mod dialogs;
#[cfg(not(target_arch = "wasm32"))]
mod drop;
mod export;
mod fonts;
#[cfg(not(target_arch = "wasm32"))]
mod gfx;
mod gradient;
mod paragraph;
mod icons;
#[cfg(target_os = "macos")]
mod macdrop;
#[cfg(target_os = "macos")]
mod macopen;
#[cfg(target_os = "windows")]
mod winassoc;
#[cfg(target_os = "windows")]
mod windrop;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod waydrop;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod x11drop;
#[cfg(target_os = "windows")]
mod winprint;
mod kinds;
mod legacy;
mod model;
mod online;
mod heal;
mod photo;
mod photo_editor;
mod merge;
mod platform;
mod report;
mod update;
mod raster;
mod sample;
mod table;
mod templates;
mod settings;
mod theme;
#[cfg(test)]
mod sweep;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;

use app::{Act, App};

const SCREENSHOT_FRAMES: u32 = 120;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let mut args = std::env::args_os().skip(1);
    let mut screenshot = None;
    let mut open = None;
    while let Some(a) = args.next() {
        if a == "--screenshot" {
            screenshot = args.next().map(PathBuf::from);
        } else if a == "--print-test" {
            // printcraft --print-test ["Printer name"]
            let printer = args.next().map(|s| s.to_string_lossy().into_owned());
            std::process::exit(match cli::print_test(printer) {
                Ok(msg) => {
                    println!("{msg}");
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            });
        } else if a == "--export" {
            // printcraft --export <project> <out.png|out.pdf>
            let (Some(src), Some(dst)) = (args.next(), args.next()) else {
                eprintln!("usage: printcraft --export <project> <out.png|out.pdf>");
                std::process::exit(2);
            };
            std::process::exit(match cli::export(PathBuf::from(src), PathBuf::from(dst)) {
                Ok(msg) => {
                    println!("{msg}");
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            });
        } else if a == "--design-sheet" {
            // printcraft --design-sheet <out.png>: every ready-made design on one picture
            let Some(out) = args.next() else {
                eprintln!("usage: printcraft --design-sheet <out.png>");
                std::process::exit(2);
            };
            std::process::exit(match cli::design_sheet(PathBuf::from(out)) {
                Ok(msg) => {
                    println!("{msg}");
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            });
        } else if a == "--pack-sheet" {
            // printcraft --pack-sheet <content folder> [more folders...] <out.png>
            let rest: Vec<PathBuf> = args.by_ref().map(PathBuf::from).collect();
            std::process::exit(match cli::pack_sheet(&rest) {
                Ok(msg) => {
                    println!("{msg}");
                    0
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            });
        } else {
            open = Some(PathBuf::from(a));
        }
    }

    // Windows: a watcher makes sure a crashing graphics driver can't stop
    // PrintCraft from starting (see gfx.rs).
    #[cfg(target_os = "windows")]
    if screenshot.is_none()
        && let Some(code) = gfx::watch()
    {
        std::process::exit(code);
    }
    #[cfg(target_os = "windows")]
    if screenshot.is_none() {
        winassoc::offer_for_older_projects();
    }
    let graphics = gfx::choose();

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon_light.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("PrintCraft")
        .with_app_id("printcraft")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([900.0, 600.0])
        // PrintCraft draws its own title bar (menus and window buttons share
        // one row) to save room.
        .with_decorations(false)
        .with_transparent(false);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    gfx::configure(&mut options, graphics);
    if screenshot.is_some() {
        options.viewport = options.viewport.with_active(false);
        phone::TOUCH.store(std::env::var("PRINTCRAFT_TOUCH").is_ok(), std::sync::atomic::Ordering::Relaxed);
        // PRINTCRAFT_SIZE=390x844 pictures a phone-sized window.
        if let Some((w, h)) = std::env::var("PRINTCRAFT_SIZE").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))) {
            options.viewport = options.viewport.with_min_inner_size([w, h]).with_inner_size([w, h]);
        }
        #[cfg(target_os = "windows")]
        {
            options.viewport = options.viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            options.event_loop_builder = Some(Box::new(|b| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                b.with_activate_ignoring_other_apps(false);
            }));
        }
    }
    #[cfg(target_os = "macos")]
    if screenshot.is_none() {
        macopen::install();
    }
    if screenshot.is_none() {
        gfx::starting(graphics);
    }
    let result = eframe::run_native("PrintCraft", options, Box::new(move |cc| Ok(Box::new(Shell::new(cc, screenshot, open)))));
    if let Err(e) = &result {
        gfx::log(&format!("The window couldn't open: {e}"));
    }
    result
}

/// The browser version: draws into the page's `printcraft` canvas (see
/// web/index.html; built with `trunk build --release web/index.html`).
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
        // Phones and tablets: the finger is the main pointer, not a mouse.
        let fingers = web_sys::window().and_then(|w| w.match_media("(pointer: coarse)").ok().flatten()).is_some_and(|m| m.matches());
        phone::TOUCH.store(fingers, std::sync::atomic::Ordering::Relaxed);
        let Some(canvas) = doc.get_element_by_id("printcraft").and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok()) else { return };
        // Only ask for what the graphics chip has: many tablets' stop at 4096.
        let mut options = eframe::WebOptions::default();
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
            let base = setup.device_descriptor.clone();
            setup.device_descriptor = std::sync::Arc::new(move |adapter: &eframe::wgpu::Adapter| {
                let mut d = base(adapter);
                d.required_limits = d.required_limits.or_worse_values_from(&adapter.limits());
                d
            });
        }
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                options,
                Box::new(|cc| {
                    crate::platform::listen_for_pasted_pictures(&cc.egui_ctx);
                    let shell = Shell::new(cc, None, None);
                    shell.app.online.bring_back_fonts(&cc.egui_ctx);
                    crate::platform::listen_to_app(&cc.egui_ctx);
                    Ok(Box::new(shell))
                }),
            )
            .await;
        if let Some(loading) = doc.get_element_by_id("loading") {
            match started {
                Ok(()) => loading.remove(),
                Err(e) => loading.set_inner_html(&format!("<p>PrintCraft couldn't start in this browser.</p><pre>{e:?}</pre>")),
            }
        }
    });
}

struct Shell {
    /// When the screen was last touched, until the design is kept safe
    /// (Android app).
    touched: Option<f64>,
    /// The field being typed in, and what it asked of the keyboard.
    typing_in: Option<(egui::Id, egui::output::IMEOutput)>,
    /// Undo steps then: a picture can arrive without a touch.
    steps: usize,
    app: App,
    shot: Arc<Mutex<Option<Result<(), String>>>>,
    icon: Option<egui::TextureHandle>,
    icon_dark: Option<egui::TextureHandle>,
    /// The look the window icon was last set for.
    shown_look: Option<theme::Look>,
    /// Frames drawn so far, until the window counts as started (gfx.rs).
    frames: u32,
}

/// egui's text editor has terminal-style keys of its own: Ctrl+U, K, W and H
/// delete words, before `shortcuts` gets to see them. It only knows them by
/// `ctrl`, and shortcuts go by `command`, so these arrive without `ctrl`.
/// (On a Mac, Control+K and the like are normal typing keys and stay.)
fn keep_shortcuts_from_deleting(ctx: &egui::Context) {
    use egui::Key;
    ctx.input_mut(|i| {
        for e in &mut i.events {
            if let egui::Event::Key { key: Key::U | Key::K | Key::W | Key::H, modifiers, .. } = e
                && modifiers.command
            {
                modifiers.ctrl = false;
            }
        }
    });
}

impl Shell {
    fn shortcuts(&mut self, ctx: &egui::Context) -> Vec<Act> {
        let typing = self.app.editing.is_some() || ctx.egui_wants_keyboard_input();
        let control_focused = ctx.memory(|m| m.focused().is_some());
        let mut acts = Vec::new();
        ctx.input_mut(|i| {
            use egui::{Key, KeyboardShortcut as K, Modifiers as M};
            let cmd = M::COMMAND;
            let shift_cmd = M::COMMAND | M::SHIFT;
            if i.consume_shortcut(&K::new(shift_cmd, Key::G)) {
                acts.push(Act::Ungroup);
            }
            for (k, a) in [(K::new(cmd, Key::T), Act::NewTab), (K::new(cmd, Key::W), Act::CloseTab(self.app.active)), (K::new(cmd, Key::G), Act::Group)] {
                if i.consume_shortcut(&k) {
                    acts.push(a);
                }
            }
            let table: [(K, Act); 13] = [
                (K::new(cmd, Key::N), Act::NewProject),
                (K::new(cmd, Key::O), Act::Open),
                (K::new(cmd, Key::S), Act::Save),
                (K::new(cmd, Key::P), Act::Print),
                (K::new(cmd, Key::Z), Act::Undo),
                (K::new(cmd, Key::Y), Act::Redo),
                (K::new(cmd, Key::D), Act::Duplicate),
                (K::new(cmd, Key::F), Act::Fit),
                (K::new(cmd, Key::B), Act::Bold),
                (K::new(cmd, Key::I), Act::Italic),
                (K::new(cmd, Key::U), Act::Underline),
                (K::new(M::NONE, Key::F1), Act::HelpTopics),
                (K::new(cmd, Key::A), Act::SelectAll),
            ];
            for (k, a) in table {
                let text_key = matches!(a, Act::SelectAll | Act::Undo | Act::Redo);
                if (!typing || !text_key) && i.consume_shortcut(&k) {
                    acts.push(a);
                }
            }
            // Ctrl + / Ctrl − / Ctrl 0 zoom the page, not the whole window.
            if i.consume_key(cmd, Key::Plus) || i.consume_key(cmd, Key::Equals) || i.consume_key(M::COMMAND | M::SHIFT, Key::Equals) {
                acts.push(Act::ZoomIn);
            }
            if i.consume_key(cmd, Key::Minus) {
                acts.push(Act::ZoomOut);
            }
            if i.consume_key(cmd, Key::Num0) {
                acts.push(Act::Fit);
            }
            if !typing {
                if i.consume_key(M::NONE, Key::Delete) || i.consume_key(M::NONE, Key::Backspace) {
                    acts.push(if self.app.guide_sel.is_some() { Act::DeleteGuide } else { Act::Delete });
                }
                if self.app.guide_sel.is_some() && i.consume_key(M::NONE, Key::Escape) {
                    self.app.guide_sel = None;
                }
                for (key, dx, dy) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] {
                    // A focused slider or control uses the arrow keys itself.
                    if !control_focused && i.consume_key(M::NONE, key) {
                        self.app.nudge(dx * app::NUDGE, dy * app::NUDGE);
                    }
                }
                if i.consume_key(M::NONE, Key::Plus) || i.consume_key(M::NONE, Key::Equals) {
                    acts.push(Act::ZoomIn);
                }
                if i.consume_key(M::NONE, Key::Minus) {
                    acts.push(Act::ZoomOut);
                }
            }
            let mut paste = false;
            for e in &i.events {
                match e {
                    egui::Event::Copy if !typing => acts.push(Act::Copy),
                    egui::Event::Cut if !typing => acts.push(Act::Cut),
                    egui::Event::Paste(t) if !typing => {
                        self.app.pasted_text = Some(t.clone());
                        paste = true;
                    }
                    // A copied picture with no text beside it (Windows: Copy
                    // Image in a web browser, the Snipping Tool).
                    egui::Event::PasteImage(_) if !typing => paste = true,
                    egui::Event::Key { key: Key::V, pressed: true, modifiers, .. } if !typing && modifiers.command => paste = true,
                    // Copied files (File Explorer) bring no paste event at
                    // all, so letting go of Ctrl+V pastes if nothing did.
                    egui::Event::Key { key: Key::V, pressed: false, modifiers, .. } if !typing && modifiers.command && i.time - self.app.last_paste > 1.0 => paste = true,
                    _ => {}
                }
            }
            if paste {
                self.app.last_paste = i.time;
                acts.push(Act::Paste);
            }
        });
        acts
    }

    /// Opening the problem report: a picture of the window first (with the
    /// menus closed and before the form is on screen), then the form.
    fn report_step(&mut self, ctx: &egui::Context) {
        match self.app.report_stage {
            2 => {
                self.app.report_stage = 1;
                *self.app.report_shot.lock().unwrap() = None;
                let slot = self.app.report_shot.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                    *slot.lock().unwrap() = Some((*img).clone());
                })));
                ctx.request_repaint();
            }
            1 => {
                self.app.report_stage = 0;
                let st = crate::report::ReportState::new(&self.app);
                self.app.dialogs.push(dialogs::Dialog::Report(Box::new(st)));
            }
            _ => {}
        }
    }

    /// Moving by keyboard with a window open: if the focus has landed on
    /// the screen behind it, move it to the window's first control.
    fn focus_into_front_window(&self, ctx: &egui::Context) {
        let shown = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("focus-ring-shown"))).unwrap_or(false);
        if !shown || self.app.dialogs.is_empty() {
            return;
        }
        let Some(front) = ctx.memory(|m| m.areas().top_layer_id(egui::Order::Middle)) else { return };
        if let Some(id) = ctx.memory(|m| m.focused())
            && let Some(r) = ctx.read_response(id)
            && r.layer_id.order <= egui::Order::Middle
            && r.layer_id != front
        {
            ctx.memory_mut(|m| {
                m.surrender_focus(id);
                m.move_focus(egui::FocusDirection::Next);
            });
        }
    }

    /// Moving around with Tab rings the control that has the keyboard
    /// focus, whatever kind it is; a click puts the ring away again.
    fn focus_ring(&self, ctx: &egui::Context) {
        let key = egui::Id::new("focus-ring-shown");
        let mut shown = ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);

        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            shown = true;
        }
        if ctx.input(|i| i.pointer.any_pressed()) {
            shown = false;
        }
        ctx.data_mut(|d| d.insert_temp(key, shown));
        if shown
            && let Some(id) = ctx.memory(|m| m.focused())
            && let Some(r) = ctx.read_response(id)
        {
            // While moving by keyboard, Tab stays inside the front window.
            if !self.app.dialogs.is_empty()
                && let Some(front) = ctx.memory(|m| m.areas().top_layer_id(egui::Order::Middle))
            {
                ctx.memory_mut(|m| m.set_modal_layer(front));
            }
            let ink = theme::palette(self.app.settings.look).text;
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("focus-ring")));
            painter.rect_stroke(r.rect.expand(3.0), 10.0, egui::Stroke::new(2.0, ink), egui::StrokeKind::Outside);
            ctx.request_repaint();
        }
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some((path, frames)) = self.app.screenshot.as_mut() else { return };
        *frames += 1;
        ctx.request_repaint();
        // PRINTCRAFT_FRAMES waits longer, for things that come from the internet
        let wait = std::env::var("PRINTCRAFT_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(SCREENSHOT_FRAMES);
        if *frames == wait {
            let path = path.clone();
            let slot = self.shot.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let r = image::RgbaImage::from_raw(img.size[0] as u32, img.size[1] as u32, img.as_raw().to_vec())
                    .ok_or_else(|| "bad screenshot".to_string())
                    .and_then(|im| {
                        if let Some(dir) = path.parent() {
                            let _ = std::fs::create_dir_all(dir);
                        }
                        im.save(&path).map_err(|e| e.to_string())
                    });
                *slot.lock().unwrap() = Some(r);
            })));
        }
        let done = self.shot.lock().unwrap().take();
        if let Some(r) = done {
            if let Err(e) = r {
                eprintln!("screenshot failed: {e}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if *frames > wait + 600 {
            eprintln!("screenshot timed out");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// Edge zones for resizing the window (it has no system frame).
fn resize_edges(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let r = ctx.content_rect();
    let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let m = 6.0;
    let (l, rt, t, b) = (p.x < r.left() + m, p.x > r.right() - m, p.y < r.top() + m, p.y > r.bottom() - m);
    use egui::{CursorIcon as C, ResizeDirection as D};
    let dir = match (l, rt, t, b) {
        (true, _, true, _) => Some((D::NorthWest, C::ResizeNwSe)),
        (_, true, true, _) => Some((D::NorthEast, C::ResizeNeSw)),
        (true, _, _, true) => Some((D::SouthWest, C::ResizeNeSw)),
        (_, true, _, true) => Some((D::SouthEast, C::ResizeNwSe)),
        (true, ..) => Some((D::West, C::ResizeHorizontal)),
        (_, true, ..) => Some((D::East, C::ResizeHorizontal)),
        (_, _, true, _) => Some((D::North, C::ResizeVertical)),
        (_, _, _, true) => Some((D::South, C::ResizeVertical)),
        _ => None,
    };
    if let Some((d, c)) = dir {
        ctx.set_cursor_icon(c);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
        }
    }
}

impl Shell {
    fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>, open: Option<PathBuf>) -> Self {
        let load = |bytes: &[u8], name: &str| {
            image::load_from_memory(bytes).ok().map(|i| {
                let i = i.thumbnail(64, 64).to_rgba8();
                cc.egui_ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()), egui::TextureOptions::LINEAR)
            })
        };
        let icon_dark = load(include_bytes!("../assets/icon_dark.png"), "app-icon-dark");
        let icon = load(include_bytes!("../assets/icon_light.png"), "app-icon");
        #[cfg(target_os = "macos")]
        macopen::set_context(&cc.egui_ctx);
        #[cfg(not(target_arch = "wasm32"))]
        drop::set_context(&cc.egui_ctx);
        // Windows: our own drop target, which also takes pictures from web browsers.
        #[cfg(target_os = "windows")]
        windrop::install(cc);
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        waydrop::install(cc);
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        x11drop::install(cc);
        #[cfg(target_os = "macos")]
        macdrop::install(cc);
        Shell { app: App::new(&cc.egui_ctx, screenshot, open), shot: Arc::new(Mutex::new(None)), icon, icon_dark, touched: None, typing_in: None, steps: 0, shown_look: None, frames: 0 }
    }

    /// Files dropped in the browser are read there, then arrive with the
    /// chosen files.
    #[cfg(target_arch = "wasm32")]
    fn dropped(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        if !files.is_empty() {
            crate::platform::take_dropped(files, ctx);
        }
        self.drop_hint(ctx);
    }

    /// Files dragged in from the file manager: pictures go on the page,
    /// projects open in a tab.
    #[cfg(not(target_arch = "wasm32"))]
    fn dropped(&mut self, ctx: &egui::Context) {
        // Files through winit's own drop handling (Mac and X11), placed where
        // the mouse is.
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        if !files.is_empty() {
            let mut d = crate::drop::Dropped::default();
            for f in files {
                let path = f.path().to_path_buf();
                if !path.as_os_str().is_empty() {
                    d.files.push(path);
                } else if let Ok(bytes) = f.bytes() {
                    d.picture = Some(("Dropped picture".into(), bytes.to_vec()));
                }
            }
            let spot = ctx.input(|i| i.pointer.latest_pos()).and_then(|p| crate::canvas::drop_spot(ctx, &self.app, p));
            self.app.drop_at(d, spot, ctx);
        }
        crate::drop::set_window_scale(ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0));
        // Drags our own drop code understood (pictures from web browsers…),
        // placed where they were let go.
        for d in crate::drop::take() {
            let spot = d.at.and_then(|(x, y)| {
                // window units -> egui points (PrintCraft's own zoom)
                let native = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0);
                let k = native / ctx.pixels_per_point();
                crate::canvas::drop_spot(ctx, &self.app, egui::pos2(x * k, y * k))
            });
            self.app.drop_at(d, spot, ctx);
        }
        self.drop_hint(ctx);
    }

    fn drop_hint(&self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        let ours = crate::drop::hovering();
        #[cfg(target_arch = "wasm32")]
        let ours = false;
        if ours || !ctx.input(|i| i.raw.hovered_files.is_empty()) {
            let pal = theme::palette(self.app.settings.look);
            egui::Area::new(egui::Id::unique("drop-hint")).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)).show(ctx, |ui| {
                egui::Frame::new().fill(pal.accent).corner_radius(14.0).inner_margin(egui::Margin::symmetric(26, 18)).show(ui, |ui| {
                    ui.label(egui::RichText::new("Drop to add it to your project").color(pal.accent_text).size(20.0));
                });
            });
        }
    }

    /// Safety copies of changed tabs, and a save reminder on close.
    /// The on-screen keyboard leaves little room, and the field being typed
    /// in can be out of sight until the page has moved. egui then stops
    /// asking for the keyboard, which closes it, and it never stays open. So
    /// keep asking for as long as the same field has the focus.
    fn keep_keyboard(&mut self, ctx: &egui::Context) {
        let field = ctx.memory(|m| m.focused());
        ctx.output_mut(|o| match (o.ime, self.typing_in, field) {
            (Some(ime), _, Some(f)) => self.typing_in = Some((f, ime)),
            (None, Some((was, ime)), Some(f)) if was == f && phone::TOUCH.load(std::sync::atomic::Ordering::Relaxed) => o.ime = Some(ime),
            _ => self.typing_in = None,
        });
    }

    fn safety(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let every = self.app.settings.autosave_minutes.max(1) as f64 * 60.0;
        // Android may end the app without a word, so there a changed design
        // is kept as soon as the finger rests.
        if crate::platform::in_app() {
            let steps = self.app.undo.len();
            if ctx.input(|i| i.pointer.any_down() || !i.events.is_empty()) || steps != self.steps {
                self.steps = steps;
                self.touched = Some(now);
            }
            if let Some(t) = self.touched.filter(|_| self.app.dirty) {
                if now - t > 1.5 {
                    self.touched = None;
                    crate::recovery::write(self.app.recovery_id, &self.app.display_name(), &self.app.doc);
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                }
            }
        }
        if self.app.screenshot.is_none() && now - self.app.last_autosave > every {
            self.app.last_autosave = now;
            if self.app.dirty {
                crate::recovery::write(self.app.recovery_id, &self.app.display_name(), &self.app.doc);
            }
            for (i, t) in self.app.tabs.iter().enumerate() {
                if i != self.app.active && t.dirty {
                    let name = t.name.clone().unwrap_or_else(|| "Untitled".into());
                    crate::recovery::write(t.recovery_id, &name, &t.doc);
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.app.quit && self.app.screenshot.is_none() && !self.app.unsaved().is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.app.dialogs.iter().any(|d| matches!(d, dialogs::Dialog::ConfirmQuit)) {
                self.app.dialogs.push(dialogs::Dialog::ConfirmQuit);
            }
        }
        if self.app.quit {
            crate::recovery::forget(self.app.recovery_id);
            for t in &self.app.tabs {
                if !t.dirty {
                    crate::recovery::forget(t.recovery_id);
                }
            }
        }
    }
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
        self.keep_keyboard(ui.ctx());
    }

    /// Check pictures: the real pointer is ignored, and PRINTCRAFT_TABS=<n>
    /// presses Tab n times (for checking the focus ring's look).
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // A check picture ignores wherever the real mouse pointer happens to
        // be, so no stray hover or tooltip gets into it.
        if self.app.screenshot.is_some() {
            raw_input.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::MouseMoved(_)));
            raw_input.events.push(egui::Event::PointerGone);
        }
        if let Some((_, frames)) = &self.app.screenshot
            && let Some(n) = std::env::var("PRINTCRAFT_TABS").ok().and_then(|v| v.parse::<u32>().ok())
            && (6..6 + 2 * n).contains(frames)
        {
            let pressed = frames % 2 == 0;
            raw_input.events.push(egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
        }
    }
}

impl Shell {
    /// One frame of the whole app. The test sweep (sweep.rs) calls this
    /// without a window.
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        keep_shortcuts_from_deleting(&ctx);
        self.focus_into_front_window(&ctx);
        // Files opened from Finder (double-click, Open With, the Dock icon)
        #[cfg(target_os = "macos")]
        for path in macopen::take() {
            self.app.open_path(path);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.frames < 3 {
            self.frames += 1;
            if self.frames == 3 {
                gfx::started();
                if gfx::quit_when_up() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            } else {
                ctx.request_repaint();
            }
        }
        // Follow the computer's light/dark setting when asked to.
        if self.app.settings.follow_system
            && self.app.screenshot.is_none()
            && let Some(t) = ctx.system_theme()
        {
            let want = if t == egui::Theme::Dark { theme::Look::Dark } else { theme::Look::Light };
            if want != self.app.settings.look {
                self.app.set_look(&ctx, want);
            }
        }
        // The icon that suits the look, in the title bar and for the window.
        if self.shown_look != Some(self.app.settings.look) {
            self.shown_look = Some(self.app.settings.look);
            #[cfg(not(target_arch = "wasm32"))]
            {
                let bytes: &[u8] = if self.app.settings.look == theme::Look::Dark { include_bytes!("../assets/icon_dark.png") } else { include_bytes!("../assets/icon_light.png") };
                if let Ok(i) = eframe::icon_data::from_png_bytes(bytes) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(i))));
                }
            }
        }
        let icon = if self.app.settings.look == theme::Look::Dark { self.icon_dark.clone().or(self.icon.clone()) } else { self.icon.clone() };
        let app = &mut self.app;
        app.hint.clear();
        let was_typing = app.editing.is_some();
        let mut acts = Vec::new();
        let pal = theme::palette(app.settings.look);
        let bar = |m: (i8, i8)| egui::Frame::new().fill(pal.panel).inner_margin(egui::Margin::symmetric(m.0, m.1));

        // A phone-sized window gets the phone layout, whichever is chosen.
        phone::CHOSEN.store(app.settings.touch, std::sync::atomic::Ordering::Relaxed);
        let phone = phone::on(&ctx);
        if phone != app.phone {
            app.phone = phone;
            app.fit_pending = true;
            app.modern_drawer = None;
            // a long press shouldn't take as long as the usual 0.8 seconds
            ctx.options_mut(|o| o.input_options.max_click_duration = if phone { 0.5 } else { 0.8 });
            if !phone {
                app.sheet = None;
                app.tool = None;
                app.ring = None;
            }
        }
        // Fingers scroll and swipe; they don't select a window's words.
        if ctx.global_style().interaction.selectable_labels == phone {
            ctx.all_styles_mut(|s| s.interaction.selectable_labels = !phone);
        }
        let mut buttons_at = egui::Rect::NOTHING;
        if phone {
            // Tools for what's selected, or the five main buttons.
            let tools = if app.sheet.is_none() { phone_tools::buttons(app) } else { None };
            if !tools.as_ref().is_some_and(|l| app.tool.is_some_and(|t| l.contains(&phone_tools::Button::Open(t)) || l.contains(&phone_tools::Button::Open(phone_tools::Tool::More)))) {
                app.tool = None;
            }
            let side = phone::sideways(&ctx);
            // Turned: show the whole page again, at its new size.
            let turned = egui::Id::new("phone-side");
            if ctx.data(|d| d.get_temp(turned)) != Some(side) {
                ctx.data_mut(|d| d.insert_temp(turned, side));
                app.fit_pending = true;
                app.type_view = None;
                app.tool_view = None;
            }
            let buttons = |ui: &mut egui::Ui, app: &mut App| match &tools {
                Some(list) => phone_tools::bar(ui, app, list),
                None => {
                    phone::bottom_bar(ui, app);
                    None
                }
            };
            let covered = phone::covered(&ctx);
            app.covered = covered.is_some();
            if let (Some(r), true) = (covered, side) {
                // a panel that changes the page is there instead
                egui::Panel::left("phone-covered-side").resizable(false).exact_size(r.width()).show(ui, |_| {});
            } else if side {
                // Held sideways: the buttons run down the left, full height.
                buttons_at = egui::Panel::left("phone-column").resizable(false).exact_size(phone::COLUMN).frame(bar((4, 4))).show(ui, |ui| acts.extend(buttons(ui, app))).response.rect;
            }
            // With the keyboard up too, the words need every bit of height.
            if !(side && app.editing.is_some() && ctx.content_rect().height() < 300.0) {
                egui::Panel::top("titlebar").frame(bar((8, if side { 1 } else { 4 }))).show(ui, |ui| {
                    acts.extend(phone::top_bar(ui, app));
                });
            }
            let room = ui.available_height();
            if let (Some(r), false) = (covered, side) {
                egui::Panel::bottom("phone-covered").resizable(false).exact_size(r.height()).show(ui, |_| {});
            } else if !side {
                buttons_at = egui::Panel::bottom("phone-buttons").frame(bar((6, 6))).show(ui, |ui| acts.extend(buttons(ui, app))).response.rect;
            }
            if let Some(tool) = app.tool.filter(|_| covered.is_none()) {
                let free = ui.available_rect_before_wrap();
                let place = if side { free.with_max_x(free.left() + phone::side_width(&ctx)) } else { free.with_min_y(free.bottom() - phone_tools::panel_height(tool, room)) };
                let (by, gone) = phone::swipe(&ctx, tool.name(), side, ui.layer_id(), place);
                if gone {
                    app.tool = None;
                }
                // Swiped, it gets smaller while what's in it slides along whole.
                let left = |whole: f32| (whole - by).max(1.0);
                let panel = if side { egui::Panel::left("phone-tool-side").exact_size(left(place.width())) } else { egui::Panel::bottom("phone-tool").exact_size(left(place.height())) };
                panel.resizable(false).frame(bar((0, 0))).show(ui, |ui| {
                    let seen = ui.max_rect();
                    let whole = place.translate(if side { egui::vec2(-by, 0.0) } else { egui::vec2(0.0, by) });
                    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(whole.shrink2(egui::vec2(14.0, 8.0))));
                    inside.set_clip_rect(seen);
                    phone::grip(&inside, whole, side);
                    acts.extend(phone_tools::panel(&mut inside, app, tool));
                    ui.allocate_rect(seen, egui::Sense::hover());
                });
            }
        } else if app.settings.modern {
            // One bar across the top; formatting floats over the selection.
            egui::Panel::top("titlebar").frame(egui::Frame::new().fill(pal.panel).inner_margin(egui::Margin { left: 12, right: 0, top: 4, bottom: 4 })).show(ui, |ui| {
                acts.extend(modern::top_bar(ui, app, icon.as_ref()));
            });
        } else {
            egui::Panel::top("titlebar").frame(egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin { left: 8, right: 0, top: 2, bottom: 2 })).show(ui, |ui| {
                acts.extend(chrome::title_bar(ui, app, icon.as_ref()));
            });
            egui::Panel::top("toolbars").frame(bar((10, 5))).show(ui, |ui| {
                acts.extend(chrome::standard_bar(ui, app));
                ui.add_space(3.0);
                acts.extend(chrome::text_bar(ui, app));
            });
        }
        if !app.settings.modern && !phone {
            egui::Panel::bottom("status").frame(bar((12, 6))).show(ui, |ui| {
                acts.extend(chrome::status_bar(ui, app));
            });
        }
        if phone {
            // no side panels: the page gets the whole width
        } else if app.settings.modern {
            egui::Panel::left("rail").resizable(false).exact_size(86.0).frame(egui::Frame::new().fill(pal.panel).inner_margin(egui::Margin::symmetric(7, 8))).show(ui, |ui| {
                acts.extend(modern::rail(ui, app));
            });
            if app.modern_drawer.is_some() {
                egui::Panel::left("drawer").resizable(false).exact_size(320.0).frame(bar((14, 10))).show(ui, |ui| {
                    acts.extend(modern::drawer(ui, app));
                });
            }
        } else {
            egui::Panel::left("tools").resizable(false).exact_size(260.0).frame(bar((10, 4))).show(ui, |ui| {
                acts.extend(chrome::tool_panel(ui, app));
            });
        }
        // Modern shows the tabs only when more than one project is open.
        // A phone lists them under the project's name instead.
        if !phone && (!app.settings.modern || app.tab_views().len() > 1) {
        egui::Panel::top("tabs").frame(egui::Frame::new().fill(pal.panel).inner_margin(egui::Margin { left: 12, right: 12, top: 8, bottom: 8 })).show(ui, |ui| {
            acts.extend(chrome::tab_bar(ui, app));
        });
        }
        // Legacy Pages: one page at a time with page buttons along the
        // bottom. Otherwise every page is laid out in the workspace.
        if app.settings.legacy_pages {
            egui::Panel::bottom("pages").frame(egui::Frame::new().fill(pal.workspace).inner_margin(egui::Margin::symmetric(10, 4))).show(ui, |ui| {
                acts.extend(chrome::page_tabs(ui, app));
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.workspace)).show(ui, |ui| {
            acts.extend(canvas::show(ui, app));
        });
        if phone {
            acts.extend(phone::sheet(&ctx, app, buttons_at));
            if app.screenshot.is_some() && app.ring.is_none() && std::env::var("PRINTCRAFT_OPEN").is_ok_and(|v| v == "ring") {
                ring::pose(app, ctx.content_rect().center(), ctx.content_rect(), "Align");
            }
            acts.extend(ring::show(&ctx, app));
        }
        acts.extend(dialogs::show_all(&ctx, app));

        if app.toast_until_click && ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.time) > 1.0 {
            app.toast = None;
            app.toast_until_click = false;
        }
        if let Some((msg, until)) = app.toast.clone() {
            if ctx.input(|i| i.time) > until {
                app.toast = None;
            } else {
                egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -56.0)).show(&ctx, |ui| {
                    egui::Frame::new().fill(pal.accent).corner_radius(12.0).inner_margin(egui::Margin::symmetric(18, 10)).show(ui, |ui| {
                        ui.label(egui::RichText::new(msg).color(pal.accent_text).size(15.0));
                    });
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }

        acts.extend(self.shortcuts(&ctx));
        // For checking a window's look: PRINTCRAFT_OPEN=tool:<words> runs the
        // first tool (or menu item) whose name has those words, once.
        static TOOL_OPENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if let Ok(v) = std::env::var("PRINTCRAFT_OPEN")
            && let Some(words) = v.strip_prefix("tool:")
            && !TOOL_OPENED.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            let w = words.to_lowercase();
            if let Some((_, a, _)) = chrome::search_index().into_iter().find(|(t, _, _)| t.to_lowercase().contains(&w)) {
                acts.push(a);
            }
        }
        // For checking its look: PRINTCRAFT_OPEN=color:<0 swatches, 1 custom,
        // 2 goes with> shows the color chooser as if a color button were open.
        if let Ok(v) = std::env::var("PRINTCRAFT_OPEN")
            && let Some(tab) = v.strip_prefix("color:").and_then(|t| t.parse::<usize>().ok())
        {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("color-chooser-tab"), tab));
            let current = crate::model::Rgba::hex("#d1495b");
            egui::Area::new(egui::Id::new("color-preview")).fixed_pos(egui::pos2(380.0, 110.0)).order(egui::Order::Foreground).show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let _ = crate::colors::chooser(ui, "preview", "Fill color", current, &mut self.app.settings, true);
                });
            });
        }
        for a in acts {
            self.app.run(a, &ctx);
        }
        // Typing just began on a phone: draw again right now, so the keyboard
        // is asked for within the tap (browsers ignore it later).
        if self.app.phone && self.app.editing.is_some() && !was_typing {
            ctx.request_discard("typing began");
        }
        self.dropped(&ctx);
        self.app.poll_picked(&ctx);
        self.app.poll_app(&ctx);
        if !crate::platform::WEB {
            resize_edges(&ctx);
        }
        self.safety(&ctx);
        self.app.poll_library();
        self.app.poll_update();
        self.app.check_replace_target();
        self.report_step(&ctx);
        // Make sure fonts used on this page are loaded for typing.
        if self.app.editing.is_some()
            && let Some(l) = self.app.shown_look()
        {
            self.app.fonts.ensure(&ctx, &l.family, l.bold, l.italic);
        }
        self.focus_ring(&ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.app.title()));
        if self.app.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.screenshot_step(&ctx);
    }
}
