//! The windows that open over the editor.

use crate::fonts::Bold as _;
use std::collections::HashMap;

use eframe::egui::{self, Color32, RichText, TextureHandle};

use crate::app::{Act, App};
use crate::kinds::Kind;
use crate::model::*;
use crate::online::{Reply, WebPicture};

/// Google Images, opened in the person's web browser (Google only answers
/// real browsers). `kind` and the switches map to Google's own filters.
pub fn google_images_url(words: &str, kind: usize, free: bool, clear: bool) -> String {
    let q: String = words
        .trim()
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    if q.is_empty() {
        return "https://images.google.com/".into();
    }
    let mut tbs = Vec::new();
    match kind {
        1 => tbs.push("itp:clipart"),
        2 => tbs.push("itp:photo"),
        3 => tbs.push("itp:lineart"),
        _ => {}
    }
    if clear {
        tbs.push("ic:trans");
    }
    if free {
        tbs.push("sur:cl");
    }
    let mut url = format!("https://www.google.com/search?udm=2&q={q}");
    if !tbs.is_empty() {
        url.push_str("&tbs=");
        url.push_str(&tbs.join(","));
    }
    url
}

/// What's on the clipboard now: a fingerprint, plus a picture (RGBA) or a
/// picture address if there is one.
fn clipboard_look() -> Option<(u64, Option<(u32, u32, Vec<u8>)>, Option<String>)> {
    use std::hash::{Hash, Hasher};
    if crate::platform::WEB {
        return None;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some((w, ht, rgba)) = crate::platform::clipboard_image() {
        rgba.hash(&mut h);
        (w, ht).hash(&mut h);
        return Some((h.finish(), Some((w, ht, rgba)), None));
    }
    let t = crate::platform::clipboard_text().unwrap_or_default();
    t.hash(&mut h);
    let t1 = t.trim();
    let url = ((t1.starts_with("https://") || t1.starts_with("http://")) && !t1.contains(char::is_whitespace)).then(|| t1.to_string());
    Some((h.finish(), None, url))
}

use crate::settings::Contact;

pub struct GalleryState {
    pub tab: u8,
    pub words: String,
    pub pack: Option<usize>,
    pub hits: Vec<usize>,
    pub page: usize,
    pub thumbs: HashMap<usize, Option<TextureHandle>>,
    /// Google Images search: 0 any picture, 1 clip art, 2 photos, 3 line drawings.
    pub web_kind: usize,
    /// Only pictures with open (Creative Commons) licenses.
    pub web_free: bool,
    /// Only pictures with see-through backgrounds.
    pub web_clear: bool,
    /// Watching the clipboard for a picture copied in the web browser:
    /// what was there before, when it was last checked, and what came in.
    pub clip_seen: Option<u64>,
    pub clip_poll: f64,
    pub clip_pic: Option<(Vec<u8>, TextureHandle)>,
    pub clip_url: Option<String>,
    /// Searching in the web browser (copy a picture to bring it in)
    /// rather than PrintCraft's own Google Images window.
    pub in_browser: bool,
    /// Also save picked pictures to My Art.
    pub keep: bool,
    pub mine: Vec<std::path::PathBuf>,
    /// A My Art picture waiting for "Delete it?" to be answered.
    pub forget: Option<std::path::PathBuf>,
    pub searched: bool,
}

pub use crate::photo_editor::PhotoState;

/// Page Setup: the paper (or sheet, envelope, banner length) and direction.
pub struct PageSetupState {
    /// Index into kinds::PAPERS; PAPERS.len() means a custom size.
    pub paper: usize,
    pub custom: (f32, f32),
    pub landscape: bool,
    /// Scale and center what's on the pages to the new size.
    pub fit: bool,
    /// Label/card sheet or envelope size.
    pub option: usize,
    pub sheets: u32,
    pub tall: bool,
}

pub struct HeadlineState {
    pub edit: Option<u64>,
    pub text: String,
    pub look: TextLook,
    pub flair: Flair,
    pub warp: Warp,
    pub second: Rgba,
    pub outline: Rgba,
    pub stretch: bool,
    pub bend: f32,
    pub bulge: f32,
    pub preview: Option<(u64, TextureHandle)>,
}

pub enum Dialog {
    Welcome,
    /// A few tips and the keyboard shortcuts.
    Shortcuts,
    /// `option`: which label sheet or envelope size; `sheets`/`tall`: banners.
    /// `design`: 0 blank, n = the nth ready-made design for the kind.
    /// `cal`: the calendar maker's choices (calendars).
    NewProject { kind: Kind, landscape: bool, option: usize, sheets: u32, tall: bool, design: usize, cal: Box<crate::calendar::CalendarOptions> },
    /// Calendar Maker for the open calendar.
    CalendarMaker(Box<crate::calendar::CalendarOptions>),
    Message { title: String, body: String },
    Headline(Box<HeadlineState>),
    Gallery(Box<GalleryState>),
    Photo(Box<PhotoState>),
    PageSetup(Box<PageSetupState>),
    /// Where the new picture for Replace Picture comes from.
    ReplacePicture,
    /// Flourishes & Dividers to add to the page.
    Ornaments,
    Update(Box<crate::update::UpdateState>),
    Report(Box<crate::report::ReportState>),
    /// Shadow: amount = distance, angle, size = softness. Glow: size.
    /// Frame: style number.
    Effects { which: u8, amount: f32, angle: f32, size: f32, color: Rgba, style: u8 },
    TextShape,
    Backdrop,
    Paragraph,
    Gradient(Box<crate::gradient::State>),
    /// Insert Table, or Table Look.
    Table(crate::table::State),
    Print { copies: u32 },
    Preview { pages: Vec<TextureHandle>, at: usize },
    AddressBook { editing: Option<usize> },
    AddressPick,
    Reminders,
    ContentPacks,
    /// `style`: 0 for all, or one of online::FONT_STYLES counted from 1.
    Fonts { list: Vec<crate::online::WebFont>, filter: String, style: usize, error: Option<String>, previews: HashMap<String, FontPreview> },
    Help { query: String },
    Settings,
    RenameTab { index: usize, name: String },
    RenamePage { index: usize, name: String },
    ConfirmCloseTab(usize),
    ConfirmQuit,
    /// The open design uses fonts that aren't here.
    MissingFonts { missing: Vec<String>, stage: MissingFonts },
    Recover(Vec<(u64, String, Project)>),
    Shapes,
    Borders(Box<crate::windows::BorderState>),
    Signature(Box<crate::windows::SignatureState>),
    Ai(Box<crate::windows::AiState>),
    PrintPro(Box<crate::windows::PrintState>),
    /// Every control in the current style, for checking the look
    /// (PRINTCRAFT_OPEN=components).
    Components(Box<crate::windows::ComponentDemo>),
    /// A picture was dropped onto another: swap them, or add it?
    #[cfg(not(target_arch = "wasm32"))]
    DropOnPicture { drop: Box<crate::drop::Dropped>, target: u64, at: Option<(f32, f32)>, remember: bool },
}

impl Dialog {
    pub fn welcome() -> Self {
        Dialog::Welcome
    }
    pub fn new_project() -> Self {
        Dialog::NewProject { kind: Kind::CardQuarter, landscape: Kind::CardQuarter.default_landscape(), option: 0, sheets: 4, tall: false, design: 0, cal: Box::default() }
    }
    pub fn message(title: &str, body: &str) -> Self {
        Dialog::Message { title: title.into(), body: body.into() }
    }
    pub fn print() -> Self {
        Dialog::print_window(false)
    }
    pub fn gallery(tab: u8) -> Self {
        Dialog::Gallery(Box::new(GalleryState {
            tab,
            words: String::new(),
            pack: None,
            hits: Vec::new(),
            page: 0,
            thumbs: HashMap::new(),
            web_kind: 0,
            web_free: false,
            web_clear: false,
            clip_seen: None,
            clip_poll: -10.0,
            clip_pic: None,
            clip_url: None,
            forget: None,
            in_browser: false,
            keep: false,
            mine: crate::library::list(),
            searched: false,
        }))
    }
    /// Google Images in the web browser, watching the clipboard for a
    /// copied picture (when PrintCraft's own Google window can't open).
    pub fn google_in_browser(words: &str) -> Self {
        let mut d = Dialog::gallery(1);
        if let Dialog::Gallery(g) = &mut d {
            g.words = words.trim().to_string();
            g.in_browser = true;
            g.clip_seen = clipboard_look().map(|c| c.0);
            crate::platform::open_url(&google_images_url(&g.words, 0, false, false));
        }
        d
    }
    pub fn page_setup(app: &App) -> Self {
        let d = &app.doc;
        let paper = d.paper().unwrap_or((8.5, 11.0));
        let option = match d.kind {
            Kind::Envelope => crate::kinds::ENVELOPES.iter().position(|(_, w, h)| (w.max(*h) - d.width.max(d.height)).abs() < 0.02 && (w.min(*h) - d.width.min(d.height)).abs() < 0.02).unwrap_or(0),
            _ => crate::kinds::sheet_presets(d.kind).iter().position(|p| Some(&p.layout) == d.sheet.as_ref()).unwrap_or(0),
        };
        Dialog::PageSetup(Box::new(PageSetupState {
            paper: crate::kinds::paper_index(paper).unwrap_or(crate::kinds::PAPERS.len()),
            custom: (paper.0.min(paper.1), paper.0.max(paper.1)),
            landscape: d.width > d.height,
            fit: true,
            option,
            sheets: d.banner.as_ref().map(|b| b.sheets).unwrap_or(4),
            tall: d.banner.as_ref().is_some_and(|b| b.tall),
        }))
    }
    pub fn headline(_edit: Option<u64>, app: &App) -> Self {
        if let Some(it) = app.first_selected()
            && let Content::Headline { text, look, flair, warp, second, outline, stretch, bend, bulge } = &it.content
        {
            return Dialog::Headline(Box::new(HeadlineState {
                edit: Some(it.id),
                text: text.clone(),
                look: look.clone(),
                flair: *flair,
                warp: *warp,
                second: *second,
                outline: *outline,
                stretch: *stretch,
                bend: *bend,
                bulge: *bulge,
                preview: None,
            }));
        }
        Dialog::Headline(Box::new(HeadlineState {
            edit: None,
            text: "Headline".into(),
            look: TextLook { color: Rgba::hex("#d1495b"), bold: true, align: Align::Center, ..Default::default() },
            flair: Flair::BlendDown,
            warp: Warp::Straight,
            second: Rgba::hex("#f2b631"),
            outline: Rgba::hex("#5a1a12"),
            stretch: false,
            bend: 1.0,
            bulge: 0.0,
            preview: None,
        }))
    }
    pub fn effects(act: &Act) -> Self {
        use crate::effects as fx;
        let which = match act {
            Act::Shadow => 0,
            Act::Glow => 1,
            _ => 2,
        };
        let (size, color) = match which {
            0 => (fx::SHADOW_START_SOFTNESS, Rgba(0, 0, 0, (fx::SHADOW_START_STRENGTH * 120.0) as u8)),
            1 => (fx::GLOW_START_SIZE, Rgba::hex("#f2b631")),
            _ => (0.0, Rgba::BLACK),
        };
        Dialog::Effects { which, amount: fx::SHADOW_START_DISTANCE, angle: fx::SHADOW_START_ANGLE, size, color, style: fx::FrameStyle::Thin as u8 }
    }
    pub fn photo(item: u64, asset: u64, tab: u8, _app: &App, _ctx: &egui::Context) -> Self {
        Dialog::Photo(Box::new(PhotoState::new(item, asset, tab)))
    }
    pub fn preview(app: &App, ctx: &egui::Context) -> Self {
        let sheets = crate::export::sheets(&app.doc);
        let pages = sheets
            .iter()
            .take(8)
            .enumerate()
            .filter_map(|(i, s)| {
                let pm = crate::export::render_sheet(&app.doc, s, &app.fonts, &app.pics, 60.0)?;
                let rgba = crate::raster::pixmap_to_rgba(&pm);
                let img = egui::ColorImage::from_rgba_unmultiplied([pm.width() as usize, pm.height() as usize], &rgba);
                Some(ctx.load_texture(format!("sheet{i}"), img, egui::TextureOptions::LINEAR))
            })
            .collect();
        Dialog::Preview { pages, at: 0 }
    }
    pub fn fonts(app: &mut App, ctx: &egui::Context) -> Self {
        app.online.list_fonts(ctx);
        app.online.font_note.clear();
        Dialog::Fonts { list: Vec::new(), filter: String::new(), style: 0, error: None, previews: HashMap::new() }
    }
}

fn c32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

pub fn color_row(ui: &mut egui::Ui, settings: &mut crate::settings::Settings, dropper: &mut Option<u8>, label: &str, c: &mut Rgba) -> bool {
    ui.horizontal(|ui| {
        let mut wants = false;
        let changed = crate::colors::button(ui, label, label, c, settings, &mut wants);
        if wants {
            // The picked color lands in "Recently used" for this chooser.
            *dropper = Some(2);
        }
        changed
    })
    .inner
}

/// A color button with no words beside it, for rows that have their own
/// label. `id` keeps its "Recently used" list apart from the others.
pub fn color_only(ui: &mut egui::Ui, settings: &mut crate::settings::Settings, dropper: &mut Option<u8>, id: &str, c: &mut Rgba) -> bool {
    let mut wants = false;
    let changed = crate::colors::button(ui, id, "", c, settings, &mut wants);
    if wants {
        *dropper = Some(2);
    }
    changed
}

fn big_choice(ui: &mut egui::Ui, title: &str, sub: &str, color: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 72.0), egui::Sense::click());
    let v = ui.visuals();
    // a card, washed gray on hover (Gestalt)
    let t = crate::theme::tones(if v.dark_mode { crate::theme::Look::Dark } else { crate::theme::Look::Light });
    let fill = if resp.is_pointer_button_down_on() { t.button_hover } else if resp.hovered() { t.button } else { v.window_fill };
    ui.painter().rect_filled(rect, crate::theme::RADIUS_CARD, fill);
    ui.painter().rect_stroke(rect, crate::theme::RADIUS_CARD, egui::Stroke::new(1.0, if resp.hovered() { t.edge } else { t.line }), egui::StrokeKind::Inside);
    // A little picture for each choice, in the style of the project pictures.
    let pic = egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 8.0), egui::vec2(56.0, 56.0));
    ui.painter().rect_filled(pic, 12.0, color.gamma_multiply(0.2));
    crate::kind_icons::welcome(ui.painter(), pic.shrink(6.0), title, color);
    ui.painter().text(rect.min + egui::vec2(80.0, 15.0), egui::Align2::LEFT_TOP, title, egui::FontId::proportional(18.0), v.text_color());
    ui.painter().text(rect.min + egui::vec2(80.0, 40.0), egui::Align2::LEFT_TOP, sub, egui::FontId::proportional(13.5), v.weak_text_color());
    resp.clicked()
}

/// Show every open dialog; returns actions they ask for.
pub fn show_all(ctx: &egui::Context, app: &mut App) -> Vec<Act> {
    let mut acts = Vec::new();
    MIDDLE.with(|m| m.set(ctx.content_rect().center()));
    let mut dialogs = std::mem::take(&mut app.dialogs);
    drain_online(app, &mut dialogs, ctx);
    // Esc closes the front window (unless someone is typing in it); Enter
    // closes simple message windows. Popups close on Esc by themselves.
    let typing = ctx.egui_wants_keyboard_input();
    let popup_open = egui::Popup::is_any_open(ctx);
    if !typing && !popup_open && app.editing.is_none() {
        let (esc, enter) = ctx.input(|i| (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Enter)));
        let close_front = match dialogs.last() {
            Some(Dialog::Message { .. } | Dialog::Welcome) => esc || enter,
            Some(Dialog::Recover(_)) => false,
            Some(_) => esc,
            None => false,
        };
        if close_front {
            dialogs.pop();
        } else if esc && dialogs.is_empty() {
            app.selected.clear();
            app.eyedropper = None;
        }
    }
    let mut keep = Vec::new();
    for mut d in dialogs.drain(..) {
        if show(ctx, app, &mut d, &mut acts) {
            keep.push(d);
        }
    }
    keep.append(&mut app.dialogs);
    app.dialogs = keep;
    app.ask_about_fonts();
    acts
}

fn drain_online(app: &mut App, dialogs: &mut [Dialog], ctx: &egui::Context) {
    while let Ok(msg) = app.online.rx.try_recv() {
        app.online.busy = false;
        match msg {
            Reply::WebPick { src, alt } => {
                let words = app.online.web_words.trim().to_string();
                let name = if !alt.trim().is_empty() { alt.trim().chars().take(60).collect() } else if !words.is_empty() { words.clone() } else { "Picture".to_string() };
                let search = if words.is_empty() { "Google Images".to_string() } else { format!("a Google Images search for “{words}”") };
                if let Some(b64) = src.strip_prefix("data:").and_then(|d| d.split_once(";base64,")).map(|(_, b)| b) {
                    use base64::Engine;
                    match base64::engine::general_purpose::STANDARD.decode(b64.trim()) {
                        Ok(bytes) => {
                            let credit = format!("From {search}");
                            if app.online.web_keep {
                                let _ = crate::library::save(&name, &bytes, &credit);
                            }
                            app.add_picture_bytes(&name, bytes, &credit, ctx);
                            app.notify("Added the picture to your page.", ctx);
                        }
                        Err(_) => app.notify("That picture couldn't be read. Please try another.", ctx),
                    }
                } else {
                    app.notify("Getting the picture…", ctx);
                    app.keep_web = app.online.web_keep;
                    let credit = format!("From {search} ({src})");
                    app.online.fetch_picture(WebPicture { title: name, thumb_url: src.clone(), full_url: src, credit }, ctx);
                }
            }
            Reply::Full(r) => match r {
                Ok((pic, bytes)) => {
                    if std::mem::take(&mut app.keep_web) {
                        let _ = crate::library::save(&pic.title, &bytes, &pic.credit);
                    }
                    app.add_picture_bytes(&pic.title, bytes, &pic.credit, ctx)
                }
                Err(e) => {
                    // a drop's spot or swap shouldn't catch the next picture
                    app.place_at = None;
                    app.replace_target = None;
                    app.notify(e, ctx)
                }
            },
            Reply::Fonts(r) => {
                for d in dialogs.iter_mut() {
                    if let Dialog::Fonts { list, error, .. } = d {
                        match &r {
                            Ok(l) => *list = l.clone(),
                            Err(e) => *error = Some(e.clone()),
                        }
                    }
                }
            }
            Reply::FontPreview(id, bytes) => {
                let ink = Color32::WHITE; // tinted with the theme's text color when drawn
                let tex = crate::raster::text_image(&bytes, "Preview", 24.0, [ink.r(), ink.g(), ink.b()])
                    .map(|(w, h, rgba)| ctx.load_texture(format!("webfont-{id}"), egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba), egui::TextureOptions::LINEAR));
                for d in dialogs.iter_mut() {
                    if let Dialog::Fonts { previews, .. } = d {
                        previews.insert(id.clone(), tex.clone().map_or(FontPreview::Missing, FontPreview::Ready));
                    }
                }
            }
            Reply::FontSaved(r) => {
                match r {
                    Ok((name, faces, trouble)) => {
                        if let Some(p) = app.online.font_picks.get_mut(&name) {
                            *p = true;
                        }
                        let listed: Vec<String> = faces.into_iter().filter_map(|b| app.fonts.add(b)).collect();
                        for f in &listed {
                            app.font_previews.remove(f);
                        }
                        app.textures.clear();
                        let name = listed.into_iter().next().unwrap_or(name);
                        app.online.font_note = trouble.unwrap_or_else(|| format!("{name} is ready to use."));
                        app.notify(app.online.font_note.clone(), ctx);
                    }
                    Err(e) => {
                        app.online.font_picks.retain(|_, here| *here);
                        app.online.font_note = e.clone();
                        app.notify(e, ctx)
                    }
                }
            }
            Reply::MissingFonts(r) => {
                let window = dialogs.iter_mut().find_map(|d| match d {
                    Dialog::MissingFonts { stage, .. } => Some(stage),
                    _ => None,
                });
                let words = match r {
                    Err(e) => {
                        // worth asking again another time
                        app.fonts_asked.clear();
                        e
                    }
                    Ok(mut f) => {
                        let mut got = Vec::new();
                        for (name, faces) in f.got {
                            for b in faces {
                                if let Some(l) = app.fonts.add(b) {
                                    app.font_previews.remove(&l);
                                }
                            }
                            if app.fonts.knows(&name) { got.push(name) } else { f.not_listed.push(name) }
                        }
                        app.textures.clear();
                        for n in &f.failed {
                            app.fonts_asked.remove(n);
                        }
                        if !f.not_listed.is_empty() {
                            app.settings.fonts_not_online.extend(f.not_listed.iter().cloned());
                            app.settings.save();
                        }
                        let mut say = Vec::new();
                        if !got.is_empty() {
                            say.push(format!("Added {}.", listed(&got)));
                        }
                        if !f.failed.is_empty() {
                            say.push(format!("{} couldn't be downloaded. Please try again later.", listed(&f.failed)));
                        }
                        if !f.not_listed.is_empty() {
                            let (is, it) = if f.not_listed.len() == 1 { ("isn't", "it") } else { ("aren't", "them") };
                            say.push(format!("{} {is} among the free online fonts, so a plain font stands in. If you have {it} as a file, add {it} with Add a Font File in Online Fonts, or pick another font for those words.", listed(&f.not_listed)));
                        }
                        say.join("\n\n")
                    }
                };
                match window {
                    Some(stage) => *stage = MissingFonts::Done(words),
                    None => app.notify(words, ctx),
                }
            }
            Reply::KeptCopies(copies) => {
                let left: Vec<_> = copies.into_iter().filter_map(|(id, name, b)| Some((id, name, crate::model::Project::from_json(&b).ok()?))).collect();
                if !left.is_empty() {
                    app.dialogs.push(Dialog::Recover(left));
                }
            }
            Reply::KeptFonts(faces) => {
                app.online.fonts_back = true;
                for b in faces {
                    app.fonts.add(b);
                }
                app.textures.clear();
            }
        }
    }
}

/// How far getting a design's missing fonts is.
pub enum MissingFonts {
    Ask,
    Getting,
    /// What to say at the end.
    Done(String),
}

/// “A”, “B” and “C”.
pub fn listed(names: &[String]) -> String {
    let q: Vec<String> = names.iter().map(|n| format!("\u{201c}{n}\u{201d}")).collect();
    match q.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// How a font in the Online Fonts window looks, once it's here. `Missing`
/// is its own state so fonts that can't be shown don't hold up the rest.
pub enum FontPreview {
    Waiting,
    Ready(TextureHandle),
    Missing,
}

thread_local! {
    static MIDDLE: std::cell::Cell<egui::Pos2> = const { std::cell::Cell::new(egui::pos2(640.0, 400.0)) };
}

/// Pop-up windows open near the middle and can be dragged anywhere by
/// their title, so they never have to cover what you're changing.
///
/// On a phone they're panels instead (`phone::pop`): as tall as what's in
/// them, or nearly the whole screen for windows with a size of their own.
pub fn window(title: &str) -> Pop<'_> {
    let win = egui::Window::new(RichText::new(title).bold()).collapsible(false).resizable(true).pivot(egui::Align2::CENTER_CENTER).default_pos(MIDDLE.with(|m| m.get())).constrain(true);
    Pop { win, title: title.to_string(), open: None, full: false, live: false, order: egui::Order::Middle }
}

pub struct Pop<'a> {
    win: egui::Window<'a>,
    title: String,
    open: Option<&'a mut bool>,
    full: bool,
    live: bool,
    order: egui::Order,
}

impl<'a> Pop<'a> {
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }
    pub fn default_size(mut self, size: [f32; 2]) -> Self {
        self.win = self.win.default_size(size);
        self.full = true;
        self
    }
    pub fn min_size(mut self, size: [f32; 2]) -> Self {
        self.win = self.win.min_size(size);
        self
    }
    pub fn fixed_size(mut self, size: [f32; 2]) -> Self {
        self.win = self.win.fixed_size(size);
        self
    }
    pub fn default_width(mut self, width: f32) -> Self {
        self.win = self.win.default_width(width);
        self
    }
    pub fn resizable(mut self, on: bool) -> Self {
        self.win = self.win.resizable(on);
        self
    }
    pub fn collapsible(mut self, on: bool) -> Self {
        self.win = self.win.collapsible(on);
        self
    }
    pub fn order(mut self, order: egui::Order) -> Self {
        self.win = self.win.order(order);
        self.order = order;
        self
    }
    /// Its changes show on the page right away: a phone keeps the page in
    /// sight beside it.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }
    pub fn show(self, ctx: &egui::Context, add: impl FnOnce(&mut egui::Ui)) {
        if crate::phone::on(ctx) {
            let gone = crate::phone::pop(ctx, &self.title, self.full, self.live, self.order, add);
            if gone && let Some(open) = self.open {
                *open = false;
            }
            return;
        }
        let win = match self.open {
            Some(open) => self.win.open(open),
            None => self.win,
        };
        win.show(ctx, add);
    }
}

/// Returns false when the dialog closes.
fn show(ctx: &egui::Context, app: &mut App, d: &mut Dialog, acts: &mut Vec<Act>) -> bool {
    if let Some(keep) = crate::windows::show(ctx, app, d, acts) {
        return keep;
    }
    let mut open = true;
    let mut close = false;
    match d {
        Dialog::Welcome => {
            // Work brought back or shared from another app: straight to it.
            if crate::platform::in_app() && app.doc.panels.iter().any(|p| !p.items.is_empty()) {
                close = true;
            }
            let w = (ctx.content_rect().width() - 40.0).min(460.0); // phones are narrower
            window("Welcome to PrintCraft").open(&mut open).resizable(false).fixed_size([w, 330.0]).show(ctx, |ui| {
                ui.label(RichText::new("What would you like to do?").size(18.0));
                ui.add_space(8.0);
                if big_choice(ui, "Start a New Project", "Cards, signs, banners, labels and more", Color32::from_rgb(235, 106, 92)) {
                    acts.push(Act::NewProject);
                    close = true;
                }
                ui.add_space(6.0);
                if big_choice(ui, "Open a Saved Project", "Your PrintCraft designs and older projects", Color32::from_rgb(47, 143, 216)) {
                    acts.push(Act::Open);
                    close = true;
                }
                ui.add_space(6.0);
                if big_choice(ui, "Just Start Designing", "A blank sign you can change later", Color32::from_rgb(76, 182, 140)) {
                    close = true;
                }
            });
        }
        Dialog::NewProject { kind, landscape, option, sheets, tall, design, cal } => {
            let mut create = false;
            window("New Project").open(&mut open).default_size([1100.0, 700.0]).min_size([760.0, 480.0]).show(ctx, |ui| {
                // The page size for the choices so far, for the footer.
                let (pw, ph) = if kind.paper_use().is_some() {
                    let p = crate::kinds::PAPERS[(*option).min(crate::kinds::PAPERS.len() - 1)];
                    crate::kinds::page_for_paper(*kind, (p.1, p.2), *landscape)
                } else {
                    let (mut w, mut h) = kind.size();
                    if *landscape != kind.default_landscape() {
                        std::mem::swap(&mut w, &mut h);
                    }
                    (w, h)
                };
                let size_text = format!("{} × {} in", (pw * 100.0).round() / 100.0, (ph * 100.0).round() / 100.0);
                // Where it's narrow, first the kind and then its settings.
                let narrow = crate::phone::narrow(ui);
                let step = egui::Id::new("new-project-step");
                let frame = ctx.cumulative_frame_nr();
                let settings = ctx.data(|d| d.get_temp::<u64>(step)).is_some_and(|f| frame <= f + 2);
                if settings {
                    ctx.data_mut(|d| d.insert_temp(step, frame));
                }
                let (go, cancel) = crate::widgets::footer(ui, "new-project", "Create", true, Some(if narrow && settings { "Back" } else { "Cancel" }), |ui| {
                    ui.label(RichText::new(crate::kind_icons::short(*kind)).bold());
                    ui.label(RichText::new(format!("· {size_text}")).color(ui.visuals().weak_text_color()));
                });
                create |= go;
                if cancel && narrow && settings {
                    ctx.data_mut(|d| d.remove::<u64>(step));
                } else {
                    close |= cancel;
                }
                // The chosen kind's settings, on the right.
                let side = if narrow { ui.available_width() } else { 348.0 };
                if !narrow || settings {
                egui::Panel::right("new-project-details").resizable(false).show_separator_line(!narrow).exact_size(side).frame(egui::Frame::new().inner_margin(egui::Margin { left: if narrow { 0 } else { 18 }, right: 0, top: 0, bottom: 0 })).show(ui, |ui| {
                  egui::ScrollArea::vertical().id_salt("details").auto_shrink([false, false]).show(ui, |ui| {
                    crate::widgets::heading(ui, "Size");
                    let presets = crate::kinds::sheet_presets(*kind);
                    let field_w = ui.available_width() - 8.0;
                    if kind.paper_use().is_some() {
                        let papers = crate::kinds::PAPERS;
                        *option = (*option).min(papers.len() - 1);
                        egui::ComboBox::from_id_salt("paper").width(field_w).selected_text(papers[*option].0).show_ui(ui, |ui| {
                            for (i, p) in papers.iter().enumerate() {
                                ui.selectable_value(option, i, p.0);
                            }
                        });
                    } else if !presets.is_empty() {
                        *option = (*option).min(presets.len() - 1);
                        egui::ComboBox::from_id_salt("sheet").width(field_w).selected_text(presets[*option].label).show_ui(ui, |ui| {
                            for (i, p) in presets.iter().enumerate() {
                                ui.selectable_value(option, i, p.label);
                            }
                        });
                    } else if *kind == Kind::Envelope {
                        *option = (*option).min(crate::kinds::ENVELOPES.len() - 1);
                        egui::ComboBox::from_id_salt("envelope").width(field_w).selected_text(crate::kinds::ENVELOPES[*option].0).show_ui(ui, |ui| {
                            for (i, e) in crate::kinds::ENVELOPES.iter().enumerate() {
                                ui.selectable_value(option, i, e.0);
                            }
                        });
                    } else if *kind == Kind::Banner {
                        crate::widgets::stepper(ui, sheets, 1, 20, "Sheets of paper");
                        ui.add_space(6.0);
                        let mut up = usize::from(*tall);
                        if crate::widgets::segmented(ui, &mut up, &["Sideways sheets", "Upright sheets"]) {
                            *tall = up == 1;
                        }
                        let b = crate::model::BannerSetup { sheets: *sheets, tall: *tall };
                        let (seg, h) = Project::banner_segment(&b, crate::model::BANNER_MARGIN);
                        crate::widgets::hint(ui, &format!("A banner {:.1} × {:.1} in. The sheets overlap a little; trim and tape along the dashed lines.", seg * *sheets as f32, h));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let mut wide = usize::from(*landscape);
                        if crate::widgets::segmented_icons(ui, &mut wide, &[(Some(crate::icons::Icon::Portrait), "Tall"), (Some(crate::icons::Icon::Landscape), "Wide")]) {
                            *landscape = wide == 1;
                        }
                        ui.add_space(8.0);
                        ui.label(RichText::new(&size_text).color(ui.visuals().weak_text_color()));
                    });
                    ui.add_space(18.0);
                    if *kind == Kind::Calendar {
                        crate::widgets::heading(ui, "Your calendar");
                        calendar_options(ui, cal, *landscape);
                    } else {
                        // Ready-made designs for this kind, or a blank page.
                        let designs = crate::templates::for_kind(*kind);
                        if !designs.is_empty() {
                            crate::widgets::heading(ui, "Start with");
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                                if design_tile(ui, app, ctx, *design == 0, "Blank", None) {
                                    *design = 0;
                                }
                                for (i, d) in designs.iter().enumerate() {
                                    if design_tile(ui, app, ctx, *design == i + 1, d.name, Some(d)) {
                                        *design = i + 1;
                                    }
                                }
                            });
                        }
                    }
                  });
                });
                }
                if narrow && settings {
                    return;
                }
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                  egui::ScrollArea::vertical().id_salt("kinds").auto_shrink([false, false]).show(ui, |ui| {
                    crate::widgets::heading(ui, "What would you like to make?");
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                        let tile = crate::phone::tile_width(ui, 128.0);
                        for k in Kind::ALL.iter() {
                            let on = *kind == *k;
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(tile, 104.0), egui::Sense::click());
                            crate::widgets::named(&resp, egui::WidgetType::RadioButton, Some(on), crate::kind_icons::short(*k));
                            let v = ui.visuals();
                            crate::widgets::chosen_tile(ui, rect, 14.0, on, resp.hovered());
                            let pic = egui::Rect::from_min_max(rect.min + egui::vec2(10.0, 10.0), egui::pos2(rect.right() - 10.0, rect.bottom() - 32.0));
                            crate::kind_icons::paint(ui.painter(), pic, *k);
                            let label = egui::WidgetText::from(RichText::new(crate::kind_icons::short(*k)).size(12.5)).into_galley(ui, Some(egui::TextWrapMode::Truncate), rect.width() - 8.0, egui::TextStyle::Body);
                            ui.painter().galley(rect.center_bottom() - egui::vec2(label.size().x / 2.0, 24.0), label, v.text_color());
                            if resp.clicked() {
                                if narrow {
                                    ctx.data_mut(|d| d.insert_temp(step, frame));
                                }
                                *kind = *k;
                                *landscape = k.default_landscape();
                                *design = 0;
                                // Paper kinds start on their usual paper; others on their first size.
                                *option = Project::new(*k, *landscape).paper().and_then(crate::kinds::paper_index).unwrap_or(0);
                            }
                            if resp.double_clicked() {
                                create = true;
                            }
                        }
                    });
                  });
                });
            });
            if create {
                let mut p = Project::new(*kind, *landscape);
                let presets = crate::kinds::sheet_presets(*kind);
                if kind.paper_use().is_some() {
                    let paper = crate::kinds::PAPERS[(*option).min(crate::kinds::PAPERS.len() - 1)];
                    (p.width, p.height) = crate::kinds::page_for_paper(*kind, (paper.1, paper.2), *landscape);
                } else if let Some(pr) = presets.get(*option) {
                    p.width = pr.w;
                    p.height = pr.h;
                    p.sheet = Some(pr.layout.clone());
                } else if *kind == Kind::Envelope {
                    let (_, w, h) = crate::kinds::ENVELOPES[(*option).min(crate::kinds::ENVELOPES.len() - 1)];
                    (p.width, p.height) = if *landscape { (w, h) } else { (h, w) };
                } else if *kind == Kind::Banner {
                    p.set_banner(crate::model::BannerSetup { sheets: *sheets, tall: *tall });
                }
                if *kind == Kind::Calendar {
                    let people = crate::calendar::birthdays(&app.settings.contacts);
                    crate::calendar::fill(&mut p, cal, &people);
                } else if *design > 0
                    && let Some(d) = crate::templates::for_kind(*kind).get(*design - 1)
                {
                    // The design, sized to the paper and choices made here.
                    let mut q = (d.build)();
                    q.resize_pages(p.width, p.height, true);
                    q.landscape = p.landscape;
                    q.sheet = p.sheet.clone();
                    q.banner = p.banner.clone();
                    p = q;
                }
                app.open_tab(p, None, false);
                close = true;
            }
        }
        Dialog::CalendarMaker(cal) => {
            let mut make = false;
            let landscape = app.doc.width > app.doc.height;
            window("Calendar Maker").open(&mut open).resizable(false).show(ctx, |ui| {
                crate::phone::set_width(ui, 380.0);
                crate::widgets::hint(ui, "Fills this calendar with months, one page each. It replaces what's on the pages now (Undo brings it back).");
                ui.add_space(4.0);
                calendar_options(ui, cal, landscape);
                let (yes, no) = crate::widgets::footer_end(ui, "Make the Calendar", true, Some("Cancel"), |_| {});
                make = yes;
                close |= no;
            });
            if make {
                app.checkpoint();
                let people = crate::calendar::birthdays(&app.settings.contacts);
                crate::calendar::fill(&mut app.doc, cal, &people);
                app.panel = 0;
                app.selected.clear();
                app.fit_pending = true;
                close = true;
            }
        }
        Dialog::Ornaments => {
            let mut pick: Option<u8> = None;
            window("Flourishes & Dividers").open(&mut open).default_size([560.0, 520.0]).show(ctx, |ui| {
                crate::widgets::hint(ui, if app.phone { "Tap one to add it to the page. The Color button changes its colors afterward." } else { "Click one to add it to the page. Afterwards, the Line and Fill buttons change its colors." });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let narrow = crate::phone::narrow(ui);
                    let per = if narrow { 2 } else { 3 };
                    let wide = if narrow { (ui.available_width() - 8.0) / 2.0 } else { 170.0 };
                    egui::Grid::new("ornaments").spacing([8.0, 8.0]).show(ui, |ui| {
                        for (i, name) in crate::raster::ORNAMENT_NAMES.iter().enumerate() {
                            let key = format!("ornament-{i}");
                            if !app.design_thumbs.contains_key(&key) {
                                let mut it = Item::new(0, Frame::new(0.0, 0.0, 3.0, 0.7), Content::Ornament { style: i as u8 });
                                it.stroke = Rgba::hex("#333333");
                                it.fill = Rgba::hex("#c9a227");
                                it.stroke_pt = 2.0;
                                if let Some(r) = crate::raster::render_item(&it, &app.doc, &app.fonts, &app.pics, 50.0) {
                                    let rgba = crate::raster::pixmap_to_rgba(&r.pixmap);
                                    let tex = ctx.load_texture(&key, egui::ColorImage::from_rgba_unmultiplied([r.pixmap.width() as usize, r.pixmap.height() as usize], &rgba), egui::TextureOptions::LINEAR);
                                    app.design_thumbs.insert(key.clone(), tex);
                                }
                            }
                            let (r, resp) = ui.allocate_exact_size(egui::vec2(wide, 74.0), egui::Sense::click());
                            let v = ui.visuals();
                            let _ = v;
                            ui.painter().rect_filled(r, 14.0, Color32::WHITE);
                            ui.painter().rect_stroke(r, 14.0, egui::Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { ui.visuals().text_color() } else { crate::theme::tones(crate::widgets::look(ui)).line }), egui::StrokeKind::Inside);
                            if let Some(t) = app.design_thumbs.get(&key) {
                                let s = t.size_vec2();
                                let k = ((r.width() - 12.0) / s.x).min((r.height() - 26.0) / s.y);
                                ui.painter().image(t.id(), egui::Rect::from_center_size(r.center() - egui::vec2(0.0, 8.0), s * k), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            ui.painter().text(r.center_bottom() - egui::vec2(0.0, 4.0), egui::Align2::CENTER_BOTTOM, *name, egui::FontId::proportional(12.0), Color32::from_gray(60));
                            if resp.clicked() {
                                pick = Some(i as u8);
                            }
                            if i % per == per - 1 {
                                ui.end_row();
                            }
                        }
                    });
                });
            });
            if let Some(style) = pick {
                let w = (app.doc.width * 0.6).clamp(1.5, 6.0);
                let h = if style == 11 { w * 0.22 } else { w * 0.16 };
                let (stroke, fill) = (app.line_color, app.fill_color);
                let id = app.add_item(w, h, Content::Ornament { style });
                if let Some(it) = app.item_mut(id) {
                    it.stroke = stroke;
                    it.fill = fill;
                    it.stroke_pt = 2.0;
                }
                close = true;
            }
        }
        Dialog::ReplacePicture => {
            let mut chosen = false;
            window("Replace Picture").open(&mut open).resizable(false).show(ctx, |ui| {
                crate::phone::set_width(ui, 420.0);
                ui.label("Where is the new picture? It takes the old one's place and keeps its shadow, frame and other effects.");
                ui.add_space(12.0);
                use crate::icons::Icon;
                if crate::widgets::choice_card(ui, if app.phone { Icon::Device } else { Icon::Open }, if app.phone { "A picture on this device" } else { "A picture on this computer" }, if app.phone { "From your photos or files" } else { "From your Pictures folder, a USB stick or a disc" }).clicked() {
                    crate::platform::pick_file(crate::platform::Want::Picture, "Pictures", &["png", "jpg", "jpeg", "bmp", "gif", "wmf"], ctx);
                    chosen = true;
                }
                if crate::widgets::choice_card(ui, Icon::Search, "Google Images", "Find one on the web").clicked() {
                    acts.push(Act::Gallery(1));
                    chosen = true;
                }
                if crate::widgets::choice_card(ui, Icon::Heart, "My Art", "Pictures you kept for reuse").clicked() {
                    acts.push(Act::MyArt);
                    chosen = true;
                }
                if !app.phone {
                    crate::widgets::hint(ui, "You can also paste a picture now (Ctrl+V).");
                }
                ui.add_space(6.0);
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 36.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::tertiary(ui, "Cancel").clicked() {
                        app.replace_target = None;
                        close = true;
                    }
                });
            });
            if chosen {
                close = true;
            }
            if !open {
                // Closed with ×: only call it off if nothing was picked.
                if !chosen {
                    app.replace_target = None;
                }
            }
        }
        Dialog::MissingFonts { missing, stage } => {
            window("Missing Fonts").open(&mut open).resizable(false).default_width(440.0).show(ctx, |ui| match stage {
                MissingFonts::Ask => {
                    let one = missing.len() == 1;
                    ui.label(format!("This design uses {} that {} on this device: {}. {} for now.", if one { "a font" } else { "fonts" }, if one { "isn't" } else { "aren't" }, listed(missing), if one { "A plain font stands in for it" } else { "A plain font stands in for them" }));
                    ui.add_space(6.0);
                    ui.label(format!("PrintCraft can go online, look for {} among the free fonts, and add what it finds.", if one { "it" } else { "them" }));
                    let (get, later) = crate::widgets::footer_end(ui, if one { "Get the Font" } else { "Get the Fonts" }, true, Some("Not Now"), |_| {});
                    if get {
                        app.online.get_missing(missing.clone(), ctx);
                        *stage = MissingFonts::Getting;
                    }
                    close |= later;
                }
                MissingFonts::Getting => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Looking for the fonts…");
                    });
                    ui.add_space(6.0);
                    crate::widgets::hint(ui, "You can close this; they're added when they arrive.");
                }
                MissingFonts::Done(words) => {
                    ui.label(words.as_str());
                    close |= crate::widgets::footer_end(ui, "OK", true, None, |_| {}).0;
                }
            });
        }
        Dialog::Message { title, body } => {
            window(title).open(&mut open).resizable(false).default_width(420.0).show(ctx, |ui| {
                ui.label(body.as_str());
                if crate::widgets::footer_end(ui, "OK", true, None, |_| {}).0 {
                    close = true;
                }
            });
        }
        Dialog::Headline(h) => {
            let mut done = false;
            let title = if h.edit.is_some() { "Change the Headline" } else { "Create a Headline" };
            window(title).open(&mut open).default_size([820.0, 680.0]).min_size([640.0, 520.0]).show(ctx, |ui| {
                let (ok, cancel) = crate::widgets::footer(ui, "headline", if h.edit.is_some() { "Update Headline" } else { "Add to Page" }, !h.text.trim().is_empty(), Some("Cancel"), |_| {});
                done |= ok;
                close |= cancel;
              // The preview stays put above the choices on a phone.
              let narrow = crate::phone::narrow(ui);
              let pinned = narrow && ui.available_height() > 330.0;
              let preview = |ui: &mut egui::Ui, h: &mut HeadlineState, app: &App| {
                // Live preview through the same renderer as the page.
                let item = Item::new(0, Frame::new(0.0, 0.0, 5.0, 1.4), Content::Headline { text: h.text.clone(), look: h.look.clone(), flair: h.flair, warp: h.warp, second: h.second, outline: h.outline, stretch: h.stretch, bend: h.bend, bulge: h.bulge });
                let key = {
                    use std::hash::{Hash, Hasher};
                    let mut s = std::collections::hash_map::DefaultHasher::new();
                    serde_json::to_string(&item).unwrap_or_default().hash(&mut s);
                    s.finish()
                };
                if h.preview.as_ref().is_none_or(|(k, _)| *k != key)
                    && let Some(r) = crate::raster::render_item(&item, &app.doc, &app.fonts, &app.pics, 100.0)
                {
                    let rgba = crate::raster::pixmap_to_rgba(&r.pixmap);
                    let img = egui::ColorImage::from_rgba_unmultiplied([r.pixmap.width() as usize, r.pixmap.height() as usize], &rgba);
                    h.preview = Some((key, ctx.load_texture("headline-preview", img, egui::TextureOptions::LINEAR)));
                }
                let t = crate::theme::tones(app.settings.look);
                egui::Frame::new().fill(t.button).corner_radius(16.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        egui::Frame::new().fill(Color32::WHITE).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                            match &h.preview {
                                Some((_, tex)) => {
                                    ui.add(egui::Image::new(tex).max_width((ui.available_width() - 40.0).min(520.0)).max_height(104.0));
                                }
                                None => {
                                    ui.allocate_space(egui::vec2(400.0, 110.0));
                                }
                            }
                        });
                    });
                });
                ui.add_space(14.0);
              };
              if pinned {
                  preview(ui, h, app);
              }
              egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if !pinned {
                    preview(ui, h, app);
                }
                crate::widgets::heading(ui, "Your words");
                ui.add(egui::TextEdit::multiline(&mut h.text).desired_rows(2).desired_width(f32::INFINITY).hint_text("Type your headline"));
                ui.add_space(16.0);
                ui.columns(if narrow { 1 } else { 2 }, |cols| {
                    let ui = &mut cols[0];
                    crate::widgets::heading(ui, "Letters");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("headline-font").selected_text(h.look.family.clone()).width(200.0).show_ui(ui, |ui| {
                            for f in app.fonts.families() {
                                if ui.selectable_label(f == h.look.family, &f).clicked() {
                                    h.look.family = f;
                                }
                            }
                        });
                        crate::widgets::pill_group(ui, |ui| {
                            if crate::widgets::toggle(ui, crate::widgets::Face::Text(RichText::new("B").strong()), h.look.bold, "Bold").clicked() {
                                h.look.bold = !h.look.bold;
                            }
                            if crate::widgets::toggle(ui, crate::widgets::Face::Text(RichText::new("I").italics()), h.look.italic, "Italic").clicked() {
                                h.look.italic = !h.look.italic;
                            }
                        });
                    });
                    ui.add_space(10.0);
                    color_row(ui, &mut app.settings, &mut app.eyedropper, "Color", &mut h.look.color);
                    color_row(ui, &mut app.settings, &mut app.eyedropper, "Second color", &mut h.second);
                    color_row(ui, &mut app.settings, &mut app.eyedropper, "Edge / shadow", &mut h.outline);
                    if narrow {
                        ui.add_space(16.0);
                    }
                    let ui = &mut cols[usize::from(!narrow)];
                    crate::widgets::heading(ui, "Shape");
                    ui.horizontal_wrapped(|ui| {
                        for w in Warp::ALL {
                            if crate::widgets::chip(ui, w.label(), h.warp == w).clicked() {
                                h.warp = w;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.add_enabled_ui(h.warp != Warp::Straight, |ui| crate::widgets::slider(ui, &mut h.bend, -4.0..=4.0, |s| s.text("Bend")));
                    crate::widgets::slider(ui, &mut h.bulge, -2.0..=2.0, |s| s.text("Bulge")).on_hover_text("Mixes with any shape");
                    ui.add_space(4.0);
                    crate::widgets::switch(ui, &mut h.stretch, "Stretch letters to fill the box");
                });
                ui.add_space(16.0);
                crate::widgets::heading(ui, "Effect");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for f in Flair::ALL.iter() {
                        if crate::widgets::chip(ui, f.label(), h.flair == *f).clicked() {
                            h.flair = *f;
                        }
                    }
                });
              });
            });
            if done {
                let content = Content::Headline { text: h.text.clone(), look: h.look.clone(), flair: h.flair, warp: h.warp, second: h.second, outline: h.outline, stretch: h.stretch, bend: h.bend, bulge: h.bulge };
                if let Some(id) = h.edit {
                    app.checkpoint();
                    if let Some(it) = app.item_mut(id) {
                        it.content = content;
                    }
                } else {
                    let w = (app.doc.width * 0.8).min(7.0);
                    app.add_item(w, w * 0.25, content);
                }
                close = true;
            }
        }
        Dialog::Gallery(g) => gallery(ctx, app, g, &mut open, &mut close),
        Dialog::Photo(p) => crate::photo_editor::show(ctx, app, p, &mut open, &mut close),
        Dialog::PageSetup(ps) => page_setup(ctx, app, ps, &mut open, &mut close),
        Dialog::Update(u) => crate::update::window(ctx, app, u, &mut open, &mut close),
        Dialog::Report(r) => crate::report::window(ctx, app, r, &mut open, &mut close),
        Dialog::Effects { which, amount, angle, size, color, style } => {
            let title = ["Drop Shadow", "Glow", "Frame"][*which as usize];
            let mut apply = None;
            window(title).live(true).open(&mut open).resizable(false).default_width(420.0).show(ctx, |ui| {
                crate::widgets::hint(ui, if app.phone { "Changes show on the page as you make them." } else { "Changes show on the page as you make them. Drag this window by its title to see better." });
                ui.add_space(10.0);
                let mut live = false;
                egui::Grid::new("effect-rows").num_columns(2).spacing([16.0, 12.0]).show(ui, |ui| {
                    match which {
                        0 => {
                            ui.label("Distance");
                            live |= crate::widgets::slider(ui, amount, 0.0..=1.0, |s| s.show_value(false)).changed();
                            ui.end_row();
                            ui.label("Direction");
                            live |= crate::widgets::slider(ui, angle, 0.0..=360.0, |s| s.suffix("°")).changed();
                            ui.end_row();
                            ui.label("Softness");
                            live |= crate::widgets::slider(ui, size, 0.0..=1.0, |s| s.show_value(false)).changed();
                            ui.end_row();
                            ui.label("Darkness");
                            let mut a = color.3 as f32 / 255.0;
                            if crate::widgets::slider(ui, &mut a, 0.1..=1.0, |s| s.show_value(false)).changed() {
                                color.3 = (a * 255.0) as u8;
                                live = true;
                            }
                            ui.end_row();
                            ui.label("Color");
                            live |= color_only(ui, &mut app.settings, &mut app.eyedropper, "Shadow color", color);
                            ui.end_row();
                        }
                        1 => {
                            ui.label("Size");
                            live |= crate::widgets::slider(ui, size, 0.0..=1.0, |s| s.show_value(false)).changed();
                            ui.end_row();
                            ui.label("Color");
                            live |= color_only(ui, &mut app.settings, &mut app.eyedropper, "Glow color", color);
                            ui.end_row();
                        }
                        _ => {
                            ui.label("Color");
                            live |= color_only(ui, &mut app.settings, &mut app.eyedropper, "Frame color", color);
                            ui.end_row();
                        }
                    }
                });
                if *which == 2 {
                    ui.add_space(12.0);
                    crate::widgets::heading(ui, "Style");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        for f in crate::effects::FrameStyle::ALL.iter() {
                            if crate::widgets::chip(ui, f.label(), *style == *f as u8).clicked() {
                                *style = *f as u8;
                                live = true;
                            }
                        }
                    });
                }
                if live {
                    apply = Some(true);
                }
                let (done, _) = crate::widgets::footer_end(ui, "Done", true, None, |ui| {
                    if crate::widgets::tertiary(ui, ["Remove Shadow", "Remove Glow", "Remove Frame"][*which as usize]).clicked() {
                        apply = Some(false);
                        close = true;
                    }
                });
                if done {
                    apply = Some(true);
                    close = true;
                }

            });
            if let Some(on) = apply {
                app.checkpoint();
                let ids = app.selected.clone();
                let (c, amount, angle, size, style) = (*color, *amount, *angle, *size, *style);
                for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
                    match which {
                        0 => it.shadow = on.then_some(Shadow { distance: amount, angle, softness: size, ..Shadow::new(c) }),
                        1 => {
                            it.glow = on.then_some(c.with_alpha(220));
                            it.glow_size = size;
                        }
                        _ => {
                            it.frame_style = if on { style } else { 0 };
                            if on {
                                it.stroke = c.with_alpha(255);
                            }
                        }
                    }
                }
            }
        }
        Dialog::TextShape => {
            let mut pick: Option<Option<Outline>> = None;
            window("Choose a Shape").open(&mut open).resizable(false).show(ctx, |ui| {
                let is_text = matches!(app.first_selected().map(|i| &i.content), Some(Content::Text { .. }));
                crate::phone::set_width(ui, 440.0);
                crate::widgets::hint(ui, if is_text { "The words in the selected box will follow the shape." } else { "Pick a shape to draw." });
                ui.add_space(8.0);
                let now = app.first_selected().and_then(|i| if let Content::Text { shape, .. } = &i.content { Some(*shape) } else { None });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    if is_text && crate::widgets::chip(ui, "No shape", now == Some(None)).clicked() {
                        pick = Some(None);
                    }
                    for o in Outline::ALL.iter() {
                        if crate::widgets::chip(ui, o.label(), now == Some(Some(*o))).clicked() {
                            pick = Some(Some(*o));
                        }
                    }
                });
                ui.add_space(6.0);
            });
            if let Some(o) = pick {
                if matches!(app.first_selected().map(|i| &i.content), Some(Content::Text { .. })) {
                    app.checkpoint();
                    let ids = app.selected.clone();
                    for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
                        if let Content::Text { shape, .. } = &mut it.content {
                            *shape = o;
                            if o.is_some() && it.fill.is_clear() {
                                it.fill = Rgba::WHITE;
                            }
                        }
                    }
                } else if let Some(o) = o {
                    acts.push(Act::Shape(o));
                }
                close = true;
            }
        }
        Dialog::Paragraph => crate::paragraph::window(ctx, app, &mut open, &mut close),
        Dialog::Gradient(g) => crate::gradient::window(ctx, app, g, &mut open, &mut close),
        Dialog::Table(t) => crate::table::window(ctx, app, t, &mut open, &mut close),
        Dialog::Backdrop => {
            window("Page Color & Pattern").live(true).open(&mut open).resizable(false).default_width(640.0).show(ctx, |ui| {
                crate::widgets::heading(ui, "Page color");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    let now = app.page().background;
                    for hex in ["#ffffff", "#fffaf0", "#fdf0d5", "#fff3b0", "#fde2e4", "#e2ece9", "#d8e2dc", "#e9edc9", "#f1faee", "#cddafd", "#2b2d42", "#14213d"] {
                        let c = Rgba::hex(hex);
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
                        let on = app.page().blend.is_none() && c.0 == now.0 && c.1 == now.1 && c.2 == now.2;
                        ui.painter().circle_filled(r.center(), if on { 13.0 } else { 15.0 }, c32(c));
                        ui.painter().circle_stroke(r.center(), if on { 13.0 } else { 15.0 }, egui::Stroke::new(1.0, Color32::from_black_alpha(50)));
                        if on {
                            ui.painter().circle_stroke(r.center(), 17.0, egui::Stroke::new(2.0, ui.visuals().text_color()));
                        } else if resp.hovered() {
                            ui.painter().circle_stroke(r.center(), 17.0, egui::Stroke::new(1.0, ui.visuals().weak_text_color()));
                        }
                        if resp.on_hover_text(hex).clicked() {
                            app.checkpoint();
                            app.page_mut().background = c;
                            app.page_mut().blend = None;
                        }
                    }
                    if app.phone {
                        ui.end_row();
                    } else {
                        ui.add_space(6.0);
                    }
                    let mut c = app.page().background;
                    if color_row(ui, &mut app.settings, &mut app.eyedropper, "More colors", &mut c) {
                        app.checkpoint();
                        app.page_mut().background = c;
                        app.page_mut().blend = None;
                    }
                    if ui.button("Gradient...").on_hover_text("Blend two or more colors").clicked() {
                        acts.push(Act::PageGradient);
                    }
                });
                ui.add_space(18.0);
                crate::widgets::heading(ui, "Pattern");
                let current = app.page().pattern;
                let mut pick_pattern = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    let tile = crate::phone::tile_width(ui, 96.0);
                    for (k, name) in crate::raster::PATTERN_NAMES.iter().enumerate() {
                        let key = egui::Id::new(("pattern-prev", k, app.page().pattern_color.0, app.page().pattern_color.1, app.page().pattern_color.2, app.page().background.0, format!("{:?}", app.page().blend)));
                        let tex: Option<TextureHandle> = ui.ctx().data(|d| d.get_temp(key)).or_else(|| {
                            let mut probe = app.page().clone();
                            probe.pattern = k as u8;
                            let pm = crate::raster::background_image(&probe, 1.0, 0.75, 96.0)?;
                            let rgba = crate::raster::pixmap_to_rgba(&pm);
                            let t = ctx.load_texture(format!("pat{k}"), egui::ColorImage::from_rgba_unmultiplied([pm.width() as usize, pm.height() as usize], &rgba), egui::TextureOptions::LINEAR);
                            ui.ctx().data_mut(|d| d.insert_temp(key, t.clone()));
                            Some(t)
                        });
                        let (r, resp) = ui.allocate_exact_size(egui::vec2(tile, 94.0), egui::Sense::click());
                        let v = ui.visuals();
                        crate::widgets::chosen_tile(ui, r, 12.0, current as usize == k, resp.hovered());
                        if let Some(t) = tex {
                            let img = egui::Rect::from_center_size(r.center_top() + egui::vec2(0.0, 38.0), egui::vec2(78.0, 58.0));
                            ui.painter().image(t.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            ui.painter().rect_stroke(img, 2.0, egui::Stroke::new(1.0, Color32::from_black_alpha(60)), egui::StrokeKind::Outside);
                        }
                        ui.painter().text(r.center_bottom() - egui::vec2(0.0, 6.0), egui::Align2::CENTER_BOTTOM, *name, egui::FontId::proportional(12.0), v.text_color());
                        if resp.clicked() {
                            pick_pattern = Some(k as u8);
                        }
                    }
                });
                if let Some(k) = pick_pattern {
                    app.checkpoint();
                    app.page_mut().pattern = k;
                }
                ui.add_space(12.0);
                ui.add_enabled_ui(app.page().pattern != 0, |ui| {
                    egui::Grid::new("pattern-rows").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                        ui.label("Pattern color");
                        let mut pc = app.page().pattern_color;
                        if color_only(ui, &mut app.settings, &mut app.eyedropper, "Pattern color", &mut pc) {
                            app.checkpoint();
                            app.page_mut().pattern_color = pc;
                        }
                        ui.end_row();
                        // Finer or bigger stripes, dots, grids…
                        ui.label("Pattern size");
                        let mut sc = app.page().pattern_scale;
                        let r = crate::widgets::slider_log(ui, &mut sc, 0.25..=4.0, |s| s.suffix("×").fixed_decimals(2));
                        if r.drag_started() || (r.changed() && !r.dragged()) {
                            app.checkpoint();
                        }
                        if r.changed() {
                            app.page_mut().pattern_scale = sc;
                        }
                        ui.end_row();
                    });
                });
                let (done, _) = crate::widgets::footer_end(ui, "Done", true, None, |ui| {
                    if crate::widgets::tertiary(ui, "Use on Every Page").on_hover_text("Give every page of this project this color and pattern").clicked() {
                        app.checkpoint();
                        let (bg, pat, col, scale) = (app.page().background, app.page().pattern, app.page().pattern_color, app.page().pattern_scale);
                        let blend = app.page().blend.clone();
                        for p in app.doc.panels.iter_mut() {
                            p.background = bg;
                            p.blend = blend.clone();
                            p.pattern = pat;
                            p.pattern_color = col;
                            p.pattern_scale = scale;
                        }
                        app.notify("Every page now has this background.", ctx);
                    }
                });
                if done {
                    close = true;
                }
            });
        }
        Dialog::Print { copies } => {
            let mut go = false;
            window("Print").open(&mut open).resizable(false).show(ctx, |ui| {
                crate::phone::set_width(ui, 380.0);
                let sheets = crate::export::sheets(&app.doc);
                ui.label(RichText::new(app.doc.kind.label()).size(18.0).bold());
                ui.label(RichText::new(format!("{} sheet{} of paper", sheets.len(), if sheets.len() == 1 { "" } else { "s" })).color(ui.visuals().weak_text_color()));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label("Copies");
                    ui.add_space(12.0);
                    let mut n = *copies as u32;
                    crate::widgets::stepper(ui, &mut n, 1, 50, "");
                    *copies = n as _;
                });
                if matches!(app.doc.kind, Kind::CardHalf | Kind::NoteCard) {
                    crate::widgets::hint(ui, "After the first sheet prints, put it back in the printer blank side up for the inside.");
                }
                let (p, c) = crate::widgets::footer_end(ui, "Print", true, Some("Cancel"), |ui| {
                    if crate::widgets::icon_text_button(ui, crate::icons::Icon::Preview, "Preview").clicked() {
                        acts.push(Act::PrintPreview);
                        close = true;
                    }
                });
                go = p;
                close |= c;
            });
            if go {
                match crate::export::print_with(&app.doc, &app.fonts, &app.pics, &crate::export::PrintOptions { copies: *copies, ..Default::default() }) {
                    Ok(m) => app.notify(m, ctx),
                    Err(e) => app.dialogs.push(Dialog::message("Printing didn't work", &e)),
                }
                close = true;
            }
        }
        Dialog::Preview { pages, at } => {
            window("Print Preview").open(&mut open).default_size([600.0, 720.0]).show(ctx, |ui| {
                let (print, _) = crate::widgets::footer(ui, "preview", "Print…", true, None, |ui| {
                    crate::widgets::pill_group(ui, |ui| {
                        if ui.add_enabled_ui(*at > 0, |ui| crate::widgets::toggle(ui, crate::widgets::Face::Icon(crate::icons::Icon::ChevronLeft), false, "Sheet before")).inner.clicked() {
                            *at -= 1;
                        }
                        ui.label(RichText::new(format!("Sheet {} of {}", *at + 1, pages.len())).bold());
                        if ui.add_enabled_ui(*at + 1 < pages.len(), |ui| crate::widgets::toggle(ui, crate::widgets::Face::Icon(crate::icons::Icon::ChevronRight), false, "Next sheet")).inner.clicked() {
                            *at += 1;
                        }
                    });
                });
                if print {
                    acts.push(Act::Print);
                    close = true;
                }
                egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::tones(app.settings.look).button).corner_radius(16.0).inner_margin(20.0)).show(ui, |ui| {
                    if let Some(t) = pages.get(*at) {
                        ui.centered_and_justified(|ui| {
                            ui.add(egui::Image::new(t).max_size(ui.available_size()).shrink_to_fit());
                        });
                    }
                });
            });
        }
        Dialog::AddressBook { editing } => {
            window("Address Book").open(&mut open).default_size([720.0, 500.0]).min_size([560.0, 380.0]).show(ctx, |ui| {
                let mut remove = None;
                let narrow = crate::phone::narrow(ui);
                let side = if narrow { ui.available_width() } else { 240.0 };
                if narrow && editing.is_some() && crate::widgets::icon_text_button(ui, crate::icons::Icon::ChevronLeft, "Everyone").clicked() {
                    *editing = None;
                }
                if !narrow || editing.is_none() {
                egui::Panel::left("people").resizable(false).show_separator_line(!narrow).exact_size(side).frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: if narrow { 0 } else { 16 }, top: 0, bottom: 0 })).show(ui, |ui| {
                    if crate::widgets::icon_text_button(ui, crate::icons::Icon::Plus, "Add a Person").clicked() {
                        app.settings.contacts.push(Contact::default());
                        *editing = Some(app.settings.contacts.len() - 1);
                    }
                    ui.add_space(10.0);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let pal = crate::theme::palette(app.settings.look);
                        let t = crate::theme::tones(app.settings.look);
                        for (i, c) in app.settings.contacts.iter().enumerate() {
                            let on = *editing == Some(i);
                            let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 50.0), egui::Sense::click());
                            let fill = if on { pal.text } else if resp.hovered() { t.button } else { Color32::TRANSPARENT };
                            ui.painter().rect_filled(r, 12.0, fill);
                            let (ink, sub) = if on { (pal.panel, crate::theme::mix(pal.panel, pal.text, 0.3)) } else { (pal.text, pal.muted) };
                            let name = if c.name.is_empty() { "(no name)" } else { c.name.as_str() };
                            ui.painter().text(r.left_center() + egui::vec2(14.0, -9.0), egui::Align2::LEFT_CENTER, name, egui::FontId::new(15.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), ink);
                            ui.painter().text(r.left_center() + egui::vec2(14.0, 11.0), egui::Align2::LEFT_CENTER, &c.city, egui::FontId::proportional(13.0), sub);
                            if resp.clicked() {
                                *editing = Some(i);
                            }
                            ui.add_space(2.0);
                        }
                    });
                });
                if narrow {
                    if app.settings.contacts.is_empty() {
                        ui.painter().text(ui.max_rect().center(), egui::Align2::CENTER_CENTER, "No one here yet", egui::FontId::proportional(17.0), ui.visuals().weak_text_color());
                    }
                    return;
                }
                }
                egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: if narrow { 0 } else { 18 }, right: 0, top: 0, bottom: 0 })).show(ui, |ui| {
                    let Some(i) = *editing else {
                        ui.add_space(60.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(if app.settings.contacts.is_empty() { "No one here yet" } else { "Pick someone on the left" }).size(17.0).bold());
                            ui.label(RichText::new("Addresses here go on labels and envelopes, and birthdays on calendars.").color(ui.visuals().weak_text_color()));
                        });
                        return;
                    };
                    let Some(c) = app.settings.contacts.get_mut(i) else { return };
                    let mut changed = false;
                    let end = crate::widgets::button_width(ui, "Remove", false, false).max(80.0);
                    let name = RichText::new(if c.name.is_empty() { "New person" } else { c.name.as_str() }).size(20.0).bold();
                    crate::widgets::row_with_end(ui, end, |ui| { ui.label(name); }, |ui| {
                        if crate::widgets::tertiary(ui, "Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.add_space(10.0);
                    egui::Grid::new("contact").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                        let w = (ui.available_width() - 110.0).max(if narrow { 120.0 } else { 200.0 });
                        for (l, hint, v) in [("Name", "", &mut c.name), ("Street", "", &mut c.street), ("City", "", &mut c.city), ("State", "", &mut c.region), ("ZIP", "", &mut c.postcode), ("Phone", "", &mut c.phone), ("Email", "", &mut c.email), ("Birthday", "MM-DD, e.g. 04-27", &mut c.birthday)] {
                            ui.label(l);
                            changed |= ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(w)).changed();
                            ui.end_row();
                        }
                    });
                    if changed {
                        app.settings.save();
                    }
                });
                if let Some(i) = remove {
                    app.settings.contacts.remove(i);
                    *editing = None;
                    app.settings.save();
                }
            });
        }
        Dialog::AddressPick => {
            let mut pick = None;
            let mut field: Option<&str> = None;
            window("Insert an Address").open(&mut open).resizable(false).default_width(420.0).show(ctx, |ui| {
                crate::widgets::heading(ui, "For everyone in the address book");
                crate::widgets::hint(ui, "Put in a merge field. When you print, choose the people, and PrintCraft makes one for each: a label each, or an envelope each.");
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for (f, tip) in crate::merge::FIELDS {
                        if crate::widgets::chip(ui, f, false).on_hover_text(tip).clicked() {
                            field = Some(f);
                        }
                    }
                });
                ui.add_space(16.0);
                crate::widgets::heading(ui, "One person's address");
                if app.settings.contacts.is_empty() {
                    crate::widgets::hint(ui, "Your address book is empty.");
                    ui.add_space(4.0);
                    if crate::widgets::icon_text_button(ui, crate::icons::Icon::Contacts, "Open the Address Book").clicked() {
                        acts.push(Act::AddressBook);
                        close = true;
                    }
                }
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for (i, c) in app.settings.contacts.iter().enumerate() {
                        let name = if c.name.is_empty() { "(no name)" } else { c.name.as_str() };
                        if crate::widgets::tool_row(ui, crate::icons::Icon::Contacts, &format!("{name}   {}", c.city), true).clicked() {
                            pick = Some(i);
                        }
                    }
                });
                ui.add_space(4.0);
            });
            let text = pick.map(|i| app.settings.contacts[i].mailing_block()).or(field.map(str::to_string));
            if let Some(text) = text {
                let look = TextLook { size: 14.0, ..Default::default() };
                let editing = app.editing.is_some();
                if editing {
                    // Typing in a text box: the field goes where the words are.
                    if let Some((_, buf)) = app.editing.as_mut() {
                        buf.push_str(&text);
                    }
                } else {
                    app.add_item(3.2, 1.0, Content::Text { text, look, shape: None, fit: false, runs: Vec::new() });
                }
                close = true;
            }
        }
        Dialog::Reminders => {
            window("Event Reminder").open(&mut open).resizable(false).show(ctx, |ui| {
                crate::phone::set_width(ui, 380.0);
                let list: Vec<&Contact> = app.settings.contacts.iter().filter(|c| !c.birthday.is_empty()).collect();
                if list.is_empty() {
                    ui.add_space(10.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("No birthdays yet").size(16.0).bold());
                        ui.label(RichText::new("Add birthdays in the Address Book to see them here.").color(ui.visuals().weak_text_color()));
                        ui.add_space(8.0);
                        if crate::widgets::icon_text_button(ui, crate::icons::Icon::Contacts, "Open the Address Book").clicked() {
                            acts.push(Act::AddressBook);
                            close = true;
                        }
                    });
                }
                for c in list {
                    crate::widgets::row_with_end(ui, 90.0, |ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 32.0), egui::Sense::hover());
                        crate::icons::paint(ui.painter(), egui::Rect::from_center_size(r.center(), egui::vec2(20.0, 20.0)), crate::icons::Icon::Calendar, ui.visuals().text_color());
                        ui.label(RichText::new(&c.name).bold());
                    }, |ui| {
                        ui.label(RichText::new(&c.birthday).color(ui.visuals().weak_text_color()));
                    });
                }
            });
        }
        Dialog::ContentPacks => {
            window("My Content Packs").open(&mut open).default_size([620.0, 520.0]).show(ctx, |ui| {
              egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                crate::widgets::hint(ui, "PrintCraft can use .CDT art and photo collections you already own. Add the folder that holds them.");
                ui.add_space(8.0);
                let mut remove = None;
                let mut rescan = false;
                crate::widgets::card(ui, "Folders", "If the big .CDT files and their small index files (.ini, .IDT) are in different folders, add both.", |ui| {
                    for (i, f) in app.settings.content_folders.iter().enumerate() {
                        let end = crate::widgets::button_width(ui, "Remove", false, false).max(80.0);
                        crate::widgets::row_with_end(ui, end, |ui| {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 30.0), egui::Sense::hover());
                            crate::icons::paint(ui.painter(), egui::Rect::from_center_size(r.center(), egui::vec2(18.0, 18.0)), crate::icons::Icon::Open, ui.visuals().text_color());
                            // a long path is cut short; pointing at it shows it all
                            ui.add(egui::Label::new(f.display().to_string()).truncate());
                        }, |ui| {
                            if crate::widgets::tertiary(ui, "Remove").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                    ui.add_space(4.0);
                    if crate::widgets::icon_text_button(ui, crate::icons::Icon::Plus, "Add a Folder…").clicked()
                        && let Some(f) = crate::platform::pick_folder()
                    {
                        app.settings.content_folders.push(f);
                        rescan = true;
                    }
                });
                if let Some(i) = remove {
                    app.settings.content_folders.remove(i);
                    rescan = true;
                }
                if rescan {
                    app.settings.save();
                    app.rescan_library();
                }
                if let Some(lib) = &app.library {
                    let ready = lib.packs.iter().filter(|p| p.data.is_some()).count();
                    let about = format!("{} packs, {} ready to use, {} pictures. Collections without index files still work; their pictures are numbered instead of named.", lib.packs.len(), ready, lib.items.len());
                    crate::widgets::card(ui, "What was found", &about, |ui| {
                        for p in &lib.packs {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&p.name).bold());
                                ui.label(RichText::new(format!("{} pictures", p.items)).color(ui.visuals().weak_text_color()));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if p.data.is_some() {
                                        crate::widgets::badge(ui, "Ready");
                                    } else {
                                        ui.label(RichText::new("Picture data not found").color(ui.visuals().weak_text_color()));
                                    }
                                });
                            });
                        }
                    });
                }
              });
            });
        }
        Dialog::Fonts { list, filter, style, error, previews } => {
            let mut install = None;
            window("Online Fonts").open(&mut open).default_size([580.0, 620.0]).show(ctx, |ui| {
                crate::widgets::hint(ui, "Free fonts with open licenses. Pick one to add it to PrintCraft.");
                ui.add_space(4.0);
                if crate::widgets::icon_text_button(ui, crate::icons::Icon::Font, "Add a Font File…").on_hover_text("Use a font you already have (.ttf, .otf or .woff)").clicked() {
                    crate::platform::pick_file(crate::platform::Want::Font, "Fonts", &["ttf", "otf", "woff"], ctx);
                }
                if !app.online.font_note.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&app.online.font_note).bold());
                }
                ui.add_space(6.0);
                crate::widgets::search(ui, filter, "Find a font", ui.available_width());
                ui.add_space(8.0);
                if let Some(e) = error {
                    ui.colored_label(Color32::from_rgb(200, 60, 60), e.as_str());
                }
                if list.is_empty() && error.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Getting the font list…");
                    });
                }
                let found: Vec<&crate::online::WebFont> = list.iter().filter(|f| (*style == 0 || f.style == *style - 1) && f.matches(filter)).collect();
                if !list.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        for (k, name) in std::iter::once("All").chain(crate::online::FONT_STYLES).enumerate() {
                            if crate::widgets::chip(ui, name, *style == k).clicked() {
                                *style = k;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    crate::widgets::hint(ui, &match found.len() {
                        0 => "No fonts match. Try another word or style.".to_string(),
                        1 => "1 font".to_string(),
                        n => format!("{n} fonts"),
                    });
                    ui.add_space(4.0);
                }
                let have = app.fonts.families();
                let waiting = previews.values().filter(|v| matches!(v, FontPreview::Waiting)).count();
                let mut ask = Vec::new();
                // Only the rows in sight are drawn, so the list can be any length.
                // A new search or style starts from the top.
                egui::ScrollArea::vertical().id_salt(("online-fonts", *style, filter.as_str())).auto_shrink([false, false]).show_rows(ui, 40.0, found.len(), |ui, rows| {
                    for font in &found[rows] {
                        let (r, row) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::click());
                        let v = ui.visuals();
                        if row.hovered() {
                            ui.painter().rect_filled(r, 12.0, crate::theme::tones(crate::widgets::look(ui)).button);
                        }
                        ui.painter().text(r.left_center() + egui::vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, &font.family, egui::FontId::proportional(14.0), v.text_color());
                        match previews.get(&font.id) {
                            Some(FontPreview::Ready(t)) => {
                                let s = t.size_vec2();
                                let k = 24.0 / s.y.max(1.0);
                                let img = egui::Rect::from_min_size(egui::pos2(r.right() - s.x * k - 90.0, r.center().y - 12.0), s * k);
                                ui.painter().image(t.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), ui.visuals().text_color());
                            }
                            Some(FontPreview::Waiting) => {}
                            Some(FontPreview::Missing) => {
                                ui.painter().text(r.right_center() - egui::vec2(90.0, 0.0), egui::Align2::RIGHT_CENTER, "No preview", egui::FontId::proportional(13.0), ui.visuals().weak_text_color());
                            }
                            None => {
                                if ui.is_rect_visible(r) && waiting + ask.len() < 8 {
                                    ask.push((*font).clone());
                                }
                            }
                        }
                        let add = egui::Rect::from_center_size(r.right_center() - egui::vec2(40.0, 0.0), egui::vec2(64.0, 28.0));
                        let t = crate::theme::tones(crate::widgets::look(ui));
                        let bold = egui::FontId::new(13.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into()));
                        let here = match app.online.font_picks.get(&font.family) {
                            Some(false) => Some("Adding…"),
                            Some(true) => Some("Added"),
                            None => have.contains(&font.family).then_some("Added"),
                        };
                        if let Some(words) = here {
                            ui.painter().text(add.center(), egui::Align2::CENTER_CENTER, words, bold, ui.visuals().weak_text_color());
                            continue;
                        }
                        ui.painter().rect_filled(add, 14.0, if row.hovered() { ui.visuals().text_color() } else { t.button });
                        ui.painter().text(add.center(), egui::Align2::CENTER_CENTER, "Add", bold, if row.hovered() { ui.visuals().window_fill } else { ui.visuals().text_color() });
                        if row.on_hover_text("Add this font to PrintCraft").clicked() {
                            install = Some((*font).clone());
                        }
                    }
                });
                for font in ask {
                    previews.insert(font.id.clone(), FontPreview::Waiting);
                    app.online.font_preview(font, ctx);
                }
            });
            if let Some(font) = install {
                app.notify(format!("Downloading {}…", font.family), ctx);
                app.online.install_font(font, ctx);
            }
        }
        _ => {}
    }
    open && !close
}

fn gallery(ctx: &egui::Context, app: &mut App, g: &mut GalleryState, open: &mut bool, close: &mut bool) {
    const PER_PAGE: usize = 48;
    if let Some(path) = g.forget.clone() {
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("this picture").to_string();
        let mut keep_open = true;
        let mut answered = false;
        window("Delete from My Art?").open(&mut keep_open).resizable(false).collapsible(false).order(egui::Order::Foreground).show(ctx, |ui| {
            ui.label(format!("Delete “{name}” from My Art?"));
            crate::widgets::hint(ui, "Projects that already use it keep their copy.");
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 36.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::widgets::danger(ui, "Delete").clicked() {
                    match crate::library::delete(&path) {
                        Ok(()) => app.notify(format!("Deleted “{name}” from My Art."), ctx),
                        Err(e) => app.notify(format!("Couldn't delete “{name}”: {e}"), ctx),
                    }
                    g.mine = crate::library::list();
                    g.thumbs.retain(|k, _| *k < 1_000_000_000);
                    answered = true;
                }
                if crate::widgets::tertiary(ui, "Cancel").clicked() {
                    answered = true;
                }
            });
        });
        if answered || !keep_open {
            g.forget = None;
        }
    }
    window("Pictures").open(open).default_size([1000.0, 660.0]).min_size([720.0, 460.0]).show(ctx, |ui| {
        use crate::icons::Icon;
        let mut chosen: Option<usize> = None;
        let narrow = crate::phone::narrow(ui);
        if narrow {
            let tabs: &[(u8, &str)] = if crate::platform::WEB { &[(1, "Google Images"), (2, "My Art")] } else { &[(1, "Google Images"), (2, "My Art"), (0, "Packs")] };
            let mut k = tabs.iter().position(|t| t.0 == g.tab).unwrap_or(0);
            if crate::widgets::segmented_wide(ui, &mut k, &tabs.iter().map(|t| t.1).collect::<Vec<_>>()) {
                g.tab = tabs[k].0;
                if g.tab == 2 {
                    g.mine = crate::library::list();
                }
            }
            ui.add_space(8.0);
            if g.tab != 2 {
                crate::widgets::switch(ui, &mut g.keep, "Keep a copy in My Art");
                ui.add_space(8.0);
            }
        } else {
        egui::Panel::left("gallery-nav").resizable(false).exact_size(200.0).frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 18, top: 0, bottom: 0 })).show(ui, |ui| {
            if crate::widgets::nav_item(ui, Icon::Search, "Google Images", g.tab == 1).clicked() {
                g.tab = 1;
            }
            if crate::widgets::nav_item(ui, Icon::Heart, "My Art", g.tab == 2).clicked() {
                g.tab = 2;
                g.mine = crate::library::list();
            }
            if !crate::platform::WEB && crate::widgets::nav_item(ui, Icon::Book, "Content Packs", g.tab == 0).clicked() {
                g.tab = 0;
            }
            if g.tab != 2 {
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    crate::widgets::hint(ui, "So you can find it again in My Art.");
                    crate::widgets::switch(ui, &mut g.keep, "Keep a copy");
                });
            }
        });
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            // The search line along the top.
            let mut go = false;
            let mut search_google = false;
            let small = narrow || (app.phone && ui.available_width() < 480.0);
            let line = if small { egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true) } else { egui::Layout::left_to_right(egui::Align::Center) };
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 36.0), line, |ui| {
                let hint = match g.tab {
                    1 => "What are you looking for?",
                    2 => "Find in My Art",
                    _ => "Find in the content packs",
                };
                // room for the buttons after it
                let gap = ui.spacing().item_spacing.x;
                let extra = match g.tab {
                    1 => crate::widgets::button_width(ui, "Search Google Images", true, true) + gap,
                    2 => crate::widgets::button_width(ui, "Open the Folder", false, true) + crate::widgets::button_width(ui, "Refresh", false, false).max(80.0) + 2.0 * gap,
                    _ => 0.0,
                };
                let r = crate::widgets::search(ui, &mut g.words, hint, if small { ui.available_width() } else { (ui.available_width() - extra).max(160.0) });
                go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if g.tab == 1 {
                    search_google = crate::widgets::primary_icon(ui, Icon::Search, "Search Google Images").on_hover_text("Opens Google Images; pictures you pick go straight onto your page").clicked();
                } else if g.tab == 2 {
                    if crate::widgets::icon_text_button(ui, Icon::Open, "Open the Folder").clicked() {
                        crate::library::open_folder();
                    }
                    if crate::widgets::tertiary(ui, "Refresh").clicked() {
                        go = true;
                    }
                }
            });
            ui.add_space(12.0);
            if g.tab == 2 {
                if go {
                    g.mine = crate::library::list();
                    g.thumbs.retain(|k, _| *k < 1_000_000_000);
                }
                let words = g.words.to_lowercase();
                let list: Vec<(usize, std::path::PathBuf)> = g.mine.iter().cloned().enumerate().filter(|(_, p)| words.is_empty() || p.to_string_lossy().to_lowercase().contains(&words)).collect();
                if list.is_empty() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        crate::icons::paint(ui.painter(), egui::Rect::from_center_size(ui.cursor().center_top() + egui::vec2(0.0, 24.0), egui::vec2(48.0, 48.0)), Icon::Heart, ui.visuals().weak_text_color());
                        ui.add_space(58.0);
                        ui.label(RichText::new("Nothing in My Art yet").size(17.0).bold());
                        ui.label(RichText::new("Turn on \"Keep a copy\" when you pick a picture, and it's saved here.").color(ui.visuals().weak_text_color()));
                    });
                } else {
                    crate::widgets::hint(ui, if app.phone { "Tap a picture to add it. Hold one to delete it." } else { "Click a picture to add it. Right-click one to delete it." });
                    ui.add_space(6.0);
                }
                let mut budget = 4;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                        for (i, path) in list {
                            let key = 1_000_000_000 + i;
                            if !g.thumbs.contains_key(&key) && budget > 0 {
                                budget -= 1;
                                let tex = std::fs::read(&path).ok().and_then(|b| thumb(&b)).map(|ci| ctx.load_texture(format!("mine{i}"), ci, egui::TextureOptions::LINEAR));
                                g.thumbs.insert(key, tex);
                            }
                            let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Picture").to_string();
                            let r = tile(ui, g.thumbs.get(&key).and_then(|t| t.as_ref()), &title);
                            let mut add = r.clicked();
                            r.context_menu(|ui| {
                                if ui.button("Add to My Project").clicked() {
                                    add = true;
                                    ui.close();
                                }
                                if ui.button("Delete from My Art…").clicked() {
                                    g.forget = Some(path.clone());
                                    ui.close();
                                }
                            });
                            if add {
                                app.add_file(path.clone(), ctx);
                                *close = true;
                            }
                        }
                    });
                });
                if budget == 0 {
                    ctx.request_repaint();
                }
                return;
            }
            if g.tab == 0 {
                let packs = app.library.as_ref().map(|l| l.packs.clone()).unwrap_or_default();
                if app.library.is_none() {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("No content packs yet").size(17.0).bold());
                        ui.label(RichText::new("Content packs are picture collections you already own, on a disc or in a folder.").color(ui.visuals().weak_text_color()));
                        ui.add_space(10.0);
                        if crate::widgets::primary(ui, "Add My Content Packs…").clicked() {
                            app.dialogs.push(Dialog::ContentPacks);
                        }
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    let current = g.pack.and_then(|i| packs.get(i)).map(|p| p.name.clone()).unwrap_or_else(|| "All packs".into());
                    egui::ComboBox::from_id_salt("pack").width(260.0).selected_text(current).show_ui(ui, |ui| {
                        if ui.selectable_label(g.pack.is_none(), "All packs").clicked() {
                            g.pack = None;
                            go = true;
                        }
                        for (i, p) in packs.iter().enumerate().filter(|(_, p)| p.data.is_some() && p.items > 0) {
                            if ui.selectable_label(g.pack == Some(i), &p.name).clicked() {
                                g.pack = Some(i);
                                go = true;
                            }
                        }
                    });
                    ui.label(RichText::new(format!("{} pictures", g.hits.len())).color(ui.visuals().weak_text_color()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::widgets::tertiary(ui, "Add Content Folders…").clicked() {
                            app.dialogs.push(Dialog::ContentPacks);
                        }
                    });
                });
                if go || !g.searched {
                    if let Some(lib) = &app.library {
                        g.hits = lib.search(&g.words, g.pack).into_iter().filter(|i| lib.packs[lib.items[*i].pack].data.is_some()).collect();
                    }
                    g.page = 0;
                    g.searched = true;
                }
                ui.add_space(8.0);
                let Some(lib) = app.library.as_mut() else { return };
                let total = g.hits.len();
                let pages = total.div_ceil(PER_PAGE).max(1);
                // The page buttons go along the bottom.
                egui::Panel::bottom("pack-pages").resizable(false).show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: 8, bottom: 0 })).show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        crate::widgets::pill_group(ui, |ui| {
                            if ui.add_enabled_ui(g.page > 0, |ui| crate::widgets::toggle(ui, crate::widgets::Face::Icon(Icon::ChevronLeft), false, "Page before")).inner.clicked() {
                                g.page -= 1;
                            }
                            ui.label(RichText::new(format!("Page {} of {pages}", g.page + 1)).bold());
                            if ui.add_enabled_ui(g.page + 1 < pages, |ui| crate::widgets::toggle(ui, crate::widgets::Face::Icon(Icon::ChevronRight), false, "Next page")).inner.clicked() {
                                g.page += 1;
                            }
                        });
                    });
                });
                let mut budget = 4; // thumbnails made per frame
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                        for &hit in g.hits.iter().skip(g.page * PER_PAGE).take(PER_PAGE) {
                            if !g.thumbs.contains_key(&hit) && budget > 0 {
                                budget -= 1;
                                let item = lib.items[hit].clone();
                                let tex = lib.load(&item).ok().and_then(|b| thumb(&b)).map(|ci| ctx.load_texture(format!("pk{hit}"), ci, egui::TextureOptions::LINEAR));
                                g.thumbs.insert(hit, tex);
                            }
                            let title = lib.items[hit].title.clone();
                            if tile(ui, g.thumbs.get(&hit).and_then(|t| t.as_ref()), &title).clicked() {
                                chosen = Some(hit);
                            }
                        }
                    });
                });
                if budget == 0 {
                    ctx.request_repaint();
                }
                return;
            }
            // Google Images: what kind of picture, then how it works.
            ui.horizontal_wrapped(|ui| {
                for (i, name) in ["Any kind", "Clip art", "Photos", "Line drawings"].iter().enumerate() {
                    if crate::widgets::chip(ui, name, g.web_kind == i).clicked() {
                        g.web_kind = i;
                    }
                }
                if app.phone {
                    ui.end_row();
                } else {
                    ui.add_space(14.0);
                }
                crate::widgets::switch(ui, &mut g.web_clear, "See-through background");
                if app.phone {
                    ui.end_row();
                } else {
                    ui.add_space(10.0);
                }
                crate::widgets::switch(ui, &mut g.web_free, "Free to reuse").on_hover_text("Pictures on Google belong to the people who made them. For things you share or sell, choose pictures that are free to reuse.");
            });
            let url = google_images_url(&g.words, g.web_kind, g.web_free, g.web_clear);
            if go || search_google {
                app.online.web_words = g.words.clone();
                app.online.web_keep = g.keep;
                if crate::platform::WEB {
                    // In the browser version a pasted or dropped picture goes
                    // straight onto the page, so this window isn't needed.
                    crate::platform::open_url(&url);
                    app.web_search_hint(ctx);
                    *close = true;
                } else {
                    match app.online.google_window(&url, ctx) {
                        Ok(()) => {
                            // Picks go straight onto the page; this window has done its job.
                            g.in_browser = false;
                            app.google_window_hint(ctx);
                            *close = true;
                        }
                        Err(e) => {
                            // No web engine here: use the web browser instead.
                            app.notify(format!("{e} Opening your web browser instead."), ctx);
                            g.in_browser = true;
                            crate::ai::open_in_browser(&url);
                            g.clip_seen = clipboard_look().map(|c| c.0);
                            g.clip_pic = None;
                            g.clip_url = None;
                        }
                    }
                }
            }
            ui.add_space(16.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                google_tab(ctx, ui, app, g, close);
                if !crate::platform::WEB {
                    ui.add_space(10.0);
                    if ui.link("Use my web browser instead").on_hover_text("Opens Google Images in your usual web browser; copy a picture there and it shows up here").clicked() {
                        g.in_browser = true;
                        crate::ai::open_in_browser(&url);
                        g.clip_seen = clipboard_look().map(|c| c.0);
                        g.clip_pic = None;
                        g.clip_url = None;
                    }
                }
            });
        });
        if let Some(hit) = chosen
            && let Some(lib) = app.library.as_mut()
        {
            let item = lib.items[hit].clone();
            let pack = lib.packs[item.pack].name.clone();
            match lib.load(&item) {
                Ok(bytes) => {
                    if g.keep {
                        let _ = crate::library::save(&item.title, &bytes, &format!("From your content pack: {pack}"));
                    }
                    app.add_picture_bytes(&item.title, bytes, &format!("From your content pack: {pack}"), ctx);
                    *close = true;
                }
                Err(e) => app.notify(e, ctx),
            }
        }
    });
}

/// The Google Images tab: Google opens in the browser; a picture copied
/// there (Copy Image, or Copy Image Address) shows up here to add.
fn google_tab(ctx: &egui::Context, ui: &mut egui::Ui, app: &mut App, g: &mut GalleryState, close: &mut bool) {
    // Look at the clipboard about once a second while this tab is open.
    let now = ctx.input(|i| i.time);
    if now - g.clip_poll > 0.9 {
        g.clip_poll = now;
        if let Some((print, pic, url)) = clipboard_look() {
            match g.clip_seen {
                None => g.clip_seen = Some(print),
                Some(seen) if seen != print => {
                    g.clip_seen = Some(print);
                    if let Some((w, h, rgba)) = pic
                        && let Some(img) = image::RgbaImage::from_raw(w, h, rgba)
                    {
                        let dynimg = image::DynamicImage::ImageRgba8(img);
                        let t = dynimg.thumbnail(260, 260).to_rgba8();
                        let tex = ctx.load_texture("copied-picture", egui::ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw()), egui::TextureOptions::LINEAR);
                        g.clip_pic = Some((crate::photo::to_png(&dynimg), tex));
                        g.clip_url = None;
                    } else if let Some(u) = url {
                        g.clip_url = Some(u);
                        g.clip_pic = None;
                    }
                }
                _ => {}
            }
        }
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(1000));

    let strong = ui.visuals().strong_text_color();
    let _ = strong;
    let steps: [&str; 3] = if crate::platform::in_app() {
        [
            "Type what you're looking for above, then tap Search Google Images. Google opens in your web browser.",
            "Hold a finger on a picture you like, choose Share image, and pick PrintCraft.",
            "The picture goes straight onto your page.",
        ]
    } else if crate::platform::WEB && app.phone {
        [
            "Type what you're looking for above, then tap Search Google Images. Google opens in a new browser tab.",
            "Hold a finger on a picture you like and save it to your phone.",
            "Come back to PrintCraft, tap Photos and add it from your device.",
        ]
    } else if crate::platform::WEB {
        [
            "Type what you're looking for above, then click Search Google Images. Google opens in a new browser tab.",
            "Right-click a picture you like and choose Copy Image.",
            "Come back to PrintCraft and press Ctrl+V (⌘V on a Mac): the picture goes onto your page. You can also drag a picture from the Google tab onto your page.",
        ]
    } else if g.in_browser {
        [
            "Google Images is open in your web browser.",
            "Right-click a picture you like and choose Copy Image.",
            "Come back to PrintCraft. The picture shows up below. Click Add to Page.",
        ]
    } else {
        [
            "Type what you're looking for above, then click Search Google Images. Google opens in a PrintCraft window.",
            "Point at a picture you like and click \"+ Add to my project\". (Click the picture first for a bigger, sharper copy.)",
            "The picture goes straight onto your page. Add as many as you like, then close the Google window.",
        ]
    };
    crate::widgets::card(ui, "How it works", "", |ui| {
        let pal = crate::theme::palette(crate::widgets::look(ui));
        for (n, step) in steps.iter().enumerate() {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 13.0, pal.text);
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{}", n + 1), egui::FontId::new(14.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.panel);
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(*step).size(15.0)).wrap());
            });
            ui.add_space(8.0);
        }
    });
    let credit = if g.words.trim().is_empty() { "Copied from Google Images".to_string() } else { format!("Copied from a Google Images search for “{}”", g.words.trim()) };
    let name = if g.words.trim().is_empty() { "Picture".to_string() } else { g.words.trim().to_string() };
    if let Some((png, tex)) = g.clip_pic.clone() {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&tex).max_size(egui::vec2(260.0, 260.0)));
            ui.vertical(|ui| {
                ui.label(RichText::new("You copied this picture.").size(15.0));
                ui.add_space(8.0);
                if crate::widgets::primary(ui, "Add to Page").clicked() {
                    if g.keep {
                        let _ = crate::library::save(&name, &png, &credit);
                    }
                    app.add_picture_bytes(&name, png.clone(), &credit, ctx);
                    *close = true;
                }
                if crate::widgets::tertiary(ui, "Not This One").clicked() {
                    g.clip_pic = None;
                }
            });
        });
    } else if let Some(url) = g.clip_url.clone() {
        ui.label(RichText::new("You copied a picture's address.").size(15.0));
        ui.label(RichText::new(&url).weak().size(11.0));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if crate::widgets::primary(ui, "Add to Page").clicked() {
                app.notify("Getting the picture…", ctx);
                app.keep_web = g.keep;
                app.online.fetch_picture(WebPicture { title: name.clone(), thumb_url: url.clone(), full_url: url.clone(), credit: format!("{credit} ({url})") }, ctx);
                *close = true;
            }
            if crate::widgets::tertiary(ui, "Not This One").clicked() {
                g.clip_url = None;
            }
        });
    } else if g.in_browser {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new("Waiting for a picture you copy…").size(15.0).weak());
        });
        ui.add_space(6.0);
        ui.label(RichText::new("You can also drag a saved picture file onto PrintCraft, or press Ctrl+V on the page.").weak().size(12.0));
    } else if !app.phone {
        ui.label(RichText::new("Pictures you copy in a web browser show up here too. You can also drag a saved picture file onto PrintCraft, or press Ctrl+V on the page.").weak().size(12.0));
    }
}

fn thumb(bytes: &[u8]) -> Option<egui::ColorImage> {
    let pm = if bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
        crate::legacy::wmf::render(bytes, 150)?
    } else {
        let img = image::load_from_memory(bytes).ok()?.thumbnail(150, 150).to_rgba8();
        return Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()));
    };
    let rgba = crate::raster::pixmap_to_rgba(&pm);
    Some(egui::ColorImage::from_rgba_unmultiplied([pm.width() as usize, pm.height() as usize], &rgba))
}

fn tile(ui: &mut egui::Ui, tex: Option<&TextureHandle>, title: &str) -> egui::Response {
    let w = crate::phone::tile_width(ui, 128.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 150.0), egui::Sense::click());
    crate::widgets::named(&resp, egui::WidgetType::Button, None, title);
    let v = ui.visuals();
    ui.painter().rect_filled(rect, 8.0, if resp.hovered() { v.widgets.hovered.weak_bg_fill } else { v.widgets.inactive.weak_bg_fill });
    let img_r = egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 8.0), egui::vec2(w - 16.0, 108.0));
    ui.painter().rect_filled(img_r, 4.0, Color32::WHITE);
    if let Some(t) = tex {
        let s = t.size_vec2();
        let k = (img_r.width() / s.x).min(img_r.height() / s.y);
        let r = egui::Rect::from_center_size(img_r.center(), s * k);
        ui.painter().image(t.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
    }
    let mut t = title.to_string();
    if t.chars().count() > 18 {
        t = t.chars().take(17).collect::<String>() + "…";
    }
    ui.painter().text(rect.center_bottom() - egui::vec2(0.0, 8.0), egui::Align2::CENTER_BOTTOM, t, egui::FontId::proportional(12.0), v.text_color());
    resp.on_hover_text(title)
}

/// The calendar maker's choices (New Project and Tools > Calendar Maker).
fn calendar_options(ui: &mut egui::Ui, cal: &mut crate::calendar::CalendarOptions, landscape: bool) {
    use crate::calendar::{MONTHS, SCHEMES};
    let label = |ui: &mut egui::Ui, t: &str| {
        ui.add_space(6.0);
        ui.label(RichText::new(t).color(ui.visuals().weak_text_color()));
    };
    label(ui, "Starts with");
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("cal-month").width(150.0).selected_text(MONTHS[cal.month as usize - 1]).show_ui(ui, |ui| {
            for (i, m) in MONTHS.iter().enumerate() {
                ui.selectable_value(&mut cal.month, i as u32 + 1, *m);
            }
        });
        crate::widgets::number(ui, &mut cal.year, 1900..=2200, 1.0, |d| d.speed(0.2));
    });
    label(ui, "How many months");
    crate::widgets::stepper(ui, &mut cal.months, 1, 12, "");
    label(ui, "Weeks start on");
    let mut mon = usize::from(cal.monday_first);
    if crate::widgets::segmented(ui, &mut mon, &["Sunday", "Monday"]) {
        cal.monday_first = mon == 1;
    }
    label(ui, "Colors");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        let hex = |h: &str, d: u8| Color32::from_rgb(u8::from_str_radix(&h[1..3], 16).unwrap_or(d), u8::from_str_radix(&h[3..5], 16).unwrap_or(d), u8::from_str_radix(&h[5..7], 16).unwrap_or(d));
        for (i, s) in SCHEMES.iter().enumerate() {
            let (fill, ink) = (hex(s.2, 0), hex(s.3, 255));
            let font = egui::FontId::proportional(14.0);
            let w = ui.fonts_mut(|f| f.layout_no_wrap(s.0.to_string(), font.clone(), ink).size().x) + 30.0;
            let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 34.0), egui::Sense::click());
            let on = cal.scheme == i;
            crate::widgets::named(&resp, egui::WidgetType::RadioButton, Some(on), &format!("{} colors", s.0));
            ui.painter().rect_filled(r.shrink(if on { 4.0 } else { 2.0 }), 15.0, if resp.hovered() { crate::theme::mix(fill, ink, 0.12) } else { fill });
            if on {
                ui.painter().rect_stroke(r, 17.0, egui::Stroke::new(2.0, ui.visuals().text_color()), egui::StrokeKind::Inside);
            }
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, s.0, font, ink);
            if resp.clicked() {
                cal.scheme = i;
            }
        }
    });
    ui.add_space(10.0);
    crate::widgets::check(ui, &mut cal.holidays, "Show holidays (US)");
    crate::widgets::check(ui, &mut cal.birthdays, "Show birthdays from my address book");
    if !landscape {
        crate::widgets::check(ui, &mut cal.picture_space, "Leave room for a photo above each month");
    } else {
        ui.label(RichText::new("Tip: choose Tall for room for a photo above each month.").weak().size(12.0));
    }
}

/// A ready-made design (or Blank) as a little picture to click.
fn design_tile(ui: &mut egui::Ui, app: &mut App, ctx: &egui::Context, on: bool, name: &str, d: Option<&crate::templates::Design>) -> bool {
    let w = crate::phone::tile_width(ui, 150.0);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 168.0), egui::Sense::click());
    crate::widgets::named(&resp, egui::WidgetType::RadioButton, Some(on), &format!("Start with: {name}"));
    let v = ui.visuals().clone();
    crate::widgets::chosen_tile(ui, r, 10.0, on, resp.hovered());
    let pic = egui::Rect::from_min_max(r.min + egui::vec2(8.0, 8.0), egui::pos2(r.right() - 8.0, r.bottom() - 36.0));
    match d {
        Some(d) => {
            if !app.design_thumbs.contains_key(d.name) {
                let p = (d.build)();
                let ppi = 130.0 / p.width.max(p.height);
                if let Some(pm) = crate::raster::render_panel(&p, 0, &app.fonts, &app.pics, ppi) {
                    let rgba = crate::raster::pixmap_to_rgba(&pm);
                    let tex = ctx.load_texture(format!("design-{}", d.name), egui::ColorImage::from_rgba_unmultiplied([pm.width() as usize, pm.height() as usize], &rgba), egui::TextureOptions::LINEAR);
                    app.design_thumbs.insert(d.name.to_string(), tex);
                }
            }
            if let Some(t) = app.design_thumbs.get(d.name) {
                let k = (pic.width() / t.size_vec2().x).min(pic.height() / t.size_vec2().y);
                let img = egui::Rect::from_center_size(pic.center(), t.size_vec2() * k);
                ui.painter().rect_filled(img.expand(1.0), 2.0, Color32::from_gray(200));
                ui.painter().image(t.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        None => {
            let img = egui::Rect::from_center_size(pic.center(), egui::vec2(pic.width() * 0.6, pic.height() * 0.8));
            ui.painter().rect_filled(img, 2.0, Color32::WHITE);
            ui.painter().rect_stroke(img, 2.0, egui::Stroke::new(1.0, Color32::from_gray(180)), egui::StrokeKind::Inside);
            ui.painter().text(img.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::proportional(30.0), Color32::from_gray(170));
        }
    }
    let label = egui::WidgetText::from(RichText::new(name).size(12.5)).into_galley(ui, Some(egui::TextWrapMode::Wrap), r.width() - 12.0, egui::TextStyle::Body);
    ui.painter().galley(egui::pos2(r.center().x - label.size().x / 2.0, r.bottom() - 32.0), label, v.text_color());
    resp.on_hover_text(name).clicked()
}

/// Page Setup: paper size and direction for kinds made from a sheet of
/// paper; the sheet, envelope or banner length for the others.
fn page_setup(ctx: &egui::Context, app: &mut App, s: &mut PageSetupState, open: &mut bool, close: &mut bool) {
    use crate::kinds::{PAPERS, page_for_paper};
    let kind = app.doc.kind;
    let mut ok = false;
    window("Page Setup").open(open).resizable(false).show(ctx, |ui| {
        crate::phone::set_width(ui, 480.0);
        ui.label(RichText::new(kind.label()).size(18.0).bold());
        ui.label(RichText::new("Page size").color(ui.visuals().weak_text_color()));
        ui.add_space(12.0);
        let mut page = (app.doc.width, app.doc.height);
        if kind.paper_use().is_some() {
            egui::Grid::new("paper").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Paper");
                let name = PAPERS.get(s.paper).map(|p| p.0).unwrap_or("Custom size");
                egui::ComboBox::from_id_salt("paper-size").width(260.0).selected_text(name).show_ui(ui, |ui| {
                    for (i, p) in PAPERS.iter().enumerate() {
                        ui.selectable_value(&mut s.paper, i, p.0);
                    }
                    ui.selectable_value(&mut s.paper, PAPERS.len(), "Custom size");
                });
                ui.end_row();
                if s.paper >= PAPERS.len() {
                    ui.label("Size");
                    ui.horizontal(|ui| {
                        crate::widgets::number(ui, &mut s.custom.0, 2.0..=24.0, 0.25, |d| d.speed(0.05).suffix(" in"));
                        ui.label("×");
                        crate::widgets::number(ui, &mut s.custom.1, 2.0..=48.0, 0.25, |d| d.speed(0.05).suffix(" in"));
                    });
                    ui.end_row();
                }
                ui.label("Direction");
                let mut wide = usize::from(s.landscape);
                if crate::widgets::segmented_icons(ui, &mut wide, &[(Some(crate::icons::Icon::Portrait), "Tall"), (Some(crate::icons::Icon::Landscape), "Wide")]) {
                    s.landscape = wide == 1;
                }
                ui.end_row();
            });
            let paper = PAPERS.get(s.paper).map(|p| (p.1, p.2)).unwrap_or(s.custom);
            page = page_for_paper(kind, paper, s.landscape);
            if kind.paper_use() != Some(crate::kinds::PaperUse::Whole) {
                crate::widgets::hint(ui, &format!("Each panel of the card: {:.2} × {:.2} in (the paper is folded).", page.0, page.1));
            }
        } else if kind == Kind::Envelope {
            let list = crate::kinds::ENVELOPES;
            s.option = s.option.min(list.len() - 1);
            egui::Grid::new("envelope").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Envelope");
                egui::ComboBox::from_id_salt("envelope-size").width(300.0).selected_text(list[s.option].0).show_ui(ui, |ui| {
                    for (i, e) in list.iter().enumerate() {
                        ui.selectable_value(&mut s.option, i, e.0);
                    }
                });
                ui.end_row();
                ui.label("Direction");
                let mut tall = usize::from(!s.landscape);
                if crate::widgets::segmented_icons(ui, &mut tall, &[(Some(crate::icons::Icon::Landscape), "Wide (address side)"), (Some(crate::icons::Icon::Portrait), "Tall")]) {
                    s.landscape = tall == 0;
                }
                ui.end_row();
            });
            let (_, w, h) = list[s.option];
            page = if s.landscape { (w.max(h), w.min(h)) } else { (w.min(h), w.max(h)) };
        } else if kind == Kind::Banner {
            egui::Grid::new("banner").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Sheets");
                crate::widgets::stepper(ui, &mut s.sheets, 1, 20, "");
                ui.end_row();
                ui.label("Each sheet");
                let mut up = usize::from(s.tall);
                if crate::widgets::segmented(ui, &mut up, &["Sideways (8½ in tall)", "Upright (11 in tall)"]) {
                    s.tall = up == 1;
                }
                ui.end_row();
            });
            let b = crate::model::BannerSetup { sheets: s.sheets, tall: s.tall };
            let (seg, h) = Project::banner_segment(&b, crate::model::BANNER_MARGIN);
            page = (seg * s.sheets as f32, h);
        } else {
            let presets = crate::kinds::sheet_presets(kind);
            if !presets.is_empty() {
                s.option = s.option.min(presets.len() - 1);
                egui::ComboBox::from_id_salt("sheet-preset").width(ui.available_width()).selected_text(presets[s.option].label).show_ui(ui, |ui| {
                    for (i, p) in presets.iter().enumerate() {
                        ui.selectable_value(&mut s.option, i, p.label);
                    }
                });
                page = (presets[s.option].w, presets[s.option].h);
            } else {
                ui.label("This kind of project has one size.");
            }
        }
        ui.add_space(14.0);
        // The page now and the new page, side by side on a gray stage.
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 170.0), egui::Sense::hover());
        let v = ui.visuals().clone();
        ui.painter().rect_filled(r, 16.0, crate::theme::tones(app.settings.look).button);
        let scale = 110.0 / page.0.max(page.1).max(app.doc.width).max(app.doc.height);
        let old = egui::Rect::from_center_size(r.center() - egui::vec2(r.width() / 4.0, 10.0), egui::vec2(app.doc.width, app.doc.height) * scale);
        let new = egui::Rect::from_center_size(r.center() + egui::vec2(r.width() / 4.0, -10.0), egui::vec2(page.0, page.1) * scale);
        ui.painter().rect_stroke(old, 2.0, egui::Stroke::new(1.0, v.weak_text_color()), egui::StrokeKind::Inside);
        ui.painter().text(egui::pos2(old.center().x, r.bottom() - 14.0), egui::Align2::CENTER_BOTTOM, format!("Now  {:.2} × {:.2} in", app.doc.width, app.doc.height), egui::FontId::proportional(13.0), v.weak_text_color());
        ui.painter().rect_filled(new, 2.0, Color32::WHITE);
        ui.painter().rect_stroke(new.expand(3.0), 4.0, egui::Stroke::new(2.0, v.text_color()), egui::StrokeKind::Outside);
        ui.painter().text(egui::pos2(new.center().x, r.bottom() - 14.0), egui::Align2::CENTER_BOTTOM, format!("New  {:.2} × {:.2} in", page.0, page.1), egui::FontId::new(13.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), v.text_color());
        ui.add_space(14.0);
        crate::widgets::switch(ui, &mut s.fit, "Fit what's on the page to the new size");
        crate::widgets::hint(ui, "Everything grows or shrinks together and stays centered; borders follow the edge of the page.");
        let (yes, no) = crate::widgets::footer_end(ui, "Change Size", true, Some("Cancel"), |_| {});
        ok |= yes;
        *close |= no;
        if ok {
            app.checkpoint();
            if kind == Kind::Banner {
                let ow = app.doc.width;
                app.doc.set_banner(crate::model::BannerSetup { sheets: s.sheets, tall: s.tall });
                let (nw, nh) = (app.doc.width, app.doc.height);
                app.doc.width = ow;
                app.doc.resize_pages(nw, nh, s.fit);
            } else {
                if let Some(pr) = crate::kinds::sheet_presets(kind).get(s.option) {
                    app.doc.sheet = Some(pr.layout.clone());
                }
                app.doc.landscape = page.0 > page.1;
                app.doc.resize_pages(page.0, page.1, s.fit);
            }
            app.fit_pending = true;
            *close = true;
        }
    });
}

#[cfg(test)]
mod google_tests {
    #[test]
    fn search_address() {
        assert_eq!(super::google_images_url("  ", 0, false, false), "https://images.google.com/");
        assert_eq!(super::google_images_url("red barn", 0, false, false), "https://www.google.com/search?udm=2&q=red+barn");
        assert_eq!(super::google_images_url("cat & dog", 1, true, true), "https://www.google.com/search?udm=2&q=cat+%26+dog&tbs=itp:clipart,ic:trans,sur:cl");
    }
}
