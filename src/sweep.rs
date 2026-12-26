//! The test sweep: the whole app without a window. Every tool and menu
//! item is run with nothing selected and with each kind of item selected;
//! every window that opens has each of its buttons, chips and switches
//! clicked in turn (each from a fresh start) and text typed into each
//! field. Crashes fail the sweep; buttons that overlap or fall outside the
//! screen, and Cancel/Close/Done/OK buttons that don't close their window,
//! are reported.
//!
//! It takes several minutes, so it only runs when asked:
//! `cargo test sweep -- --ignored --nocapture --test-threads=1`
//!
//! Nothing leaves the app (platform::DRY_RUN and OFFLINE), and home,
//! settings and data folders point at a fresh scratch folder, so the
//! sweep never touches real settings, pictures or printers.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, accesskit, pos2, vec2};

use crate::Shell;
use crate::app::{Act, App};
use crate::dialogs::Dialog;
use crate::model::Content;
use crate::theme::{self, Accent, Look};

const SCREEN: egui::Vec2 = vec2(1440.0, 900.0);

/// Something the sweep can click or type into.
#[derive(Clone, Debug, PartialEq)]
struct Target {
    label: String,
    role: accesskit::Role,
    rect: Rect,
}

impl Target {
    fn name(&self) -> String {
        if self.label.is_empty() { format!("{:?} at {:.0},{:.0}", self.role, self.rect.center().x, self.rect.center().y) } else { format!("\"{}\"", self.label) }
    }
    fn is_text(&self) -> bool {
        matches!(self.role, accesskit::Role::TextInput | accesskit::Role::MultilineTextInput | accesskit::Role::SearchInput)
    }
}

struct Harness {
    shell: Shell,
    ctx: egui::Context,
    time: f64,
    targets: Vec<Target>,
    /// Every piece of text drawn, and where (cut to what shows).
    texts: Vec<(String, Rect)>,
    /// The ones that show only in part, at the edge of something scrolled.
    cut: Vec<(String, Rect)>,
    /// For each of `texts`, the part of the screen it can show in.
    clips: Vec<Rect>,
    screen: egui::Vec2,
}

static PANIC: Mutex<Option<String>> = Mutex::new(None);
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Point home, settings and data at a fresh scratch folder and stop
/// anything leaving the app. Returns the lock that keeps sweeps apart.
fn sandbox() -> std::sync::MutexGuard<'static, ()> {
    let lock = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("printcraft-sweep-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // SAFETY: the sweep runs alone (`--test-threads=1` and the lock above);
    // nothing else reads the environment while these change.
    unsafe {
        std::env::set_var("HOME", &dir);
        std::env::set_var("XDG_CONFIG_HOME", dir.join("config"));
        std::env::set_var("XDG_DATA_HOME", dir.join("data"));
        std::env::set_var("XDG_CACHE_HOME", dir.join("cache"));
        std::env::remove_var("XDG_PICTURES_DIR");
    }
    assert!(crate::platform::data_dir().is_some_and(|d| d.starts_with(&dir)), "the data folder must be inside the scratch folder");
    crate::platform::DRY_RUN.store(true, std::sync::atomic::Ordering::Relaxed);
    crate::platform::OFFLINE.store(true, std::sync::atomic::Ordering::Relaxed);
    std::panic::set_hook(Box::new(|info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        eprintln!("panic: {msg} ({at})");
        *PANIC.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("{msg} ({at})"));
    }));
    lock
}

impl Harness {
    fn new(look: Look, accent: Accent, modern: bool) -> Harness {
        crate::phone::TOUCH.store(false, std::sync::atomic::Ordering::Relaxed);
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = App::new(&ctx, None, None);
        app.settings.look = look;
        app.settings.accent = accent;
        app.settings.modern = modern;
        app.settings.touch = false;
        app.settings.legacy_pages = false;
        app.settings.tile_pages = false;
        theme::set_accent(accent);
        theme::apply(&ctx, look);
        let shell = Shell { app, touched: None, typing_in: None, steps: 0, shot: Default::default(), icon: None, icon_dark: None, shown_look: Some(look), frames: 3 };
        let mut h = Harness { shell, ctx, time: 0.0, targets: Vec::new(), texts: Vec::new(), cut: Vec::new(), clips: Vec::new(), screen: SCREEN };
        h.reset(None);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 30.0;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen)), time: Some(self.time), events, focused: true, ..Default::default() };
        let ctx = self.ctx.clone();
        let shell = &mut self.shell;
        let mut out = ctx.run_ui(input, |ui| shell.draw(ui));
        self.texts.clear();
        self.cut.clear();
        self.clips.clear();
        for s in &out.shapes {
            let n = self.texts.len();
            drawn_text(&s.shape, s.clip_rect, &mut self.texts);
            self.clips.resize(self.texts.len(), s.clip_rect);
            self.cut.extend(self.texts[n..].iter().filter(|t| !s.clip_rect.expand(1.0).contains_rect(t.1)).cloned());
        }
        // No renderer to hand new textures to.
        out.textures_delta.clear();
        if let Some(u) = out.platform_output.accesskit_update.take() {
            self.targets = u
                .nodes
                .iter()
                .filter(|(_, n)| !n.is_disabled() && !n.is_hidden())
                .filter(|(_, n)| n.supports_action(accesskit::Action::Click) || matches!(n.role(), accesskit::Role::TextInput | accesskit::Role::MultilineTextInput | accesskit::Role::SearchInput))
                .filter_map(|(_, n)| {
                    let b = n.bounds()?;
                    let rect = Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32));
                    (rect.width() >= 1.0 && rect.height() >= 1.0).then(|| Target { label: n.label().unwrap_or_default().trim().to_string(), role: n.role(), rect })
                })
                .collect();
        }
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(Vec::new());
        }
    }

    /// Back to the sample poster, nothing open, `select` chosen.
    fn reset(&mut self, select: Option<u64>) {
        let app = &mut self.shell.app;
        app.dialogs.clear();
        app.doc = poster();
        app.cell_pick = None;
        app.edit_cell = None;
        app.selected = select.into_iter().collect();
        app.editing = None;
        app.drag = None;
        app.toast = None;
        app.modern_drawer = None;
        app.sheet = None;
        app.quit = false;
        // Forget everything but the options: they hold the app's style, and
        // without it the text is smaller than people see.
        self.ctx.memory_mut(|m| {
            let options = m.options.clone();
            *m = Default::default();
            m.options = options;
        });
        self.ctx.options_mut(|o| o.zoom_with_keyboard = false);
        self.frames(3);
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
        self.frame(vec![Event::PointerGone]);
        self.frames(3);
    }

    fn type_text(&mut self, at: Pos2) {
        self.click(at);
        self.frame(vec![Event::Text("Test 123 ünïcödé".into())]);
        self.frame(vec![Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        self.frames(3);
    }

    fn open_count(&self) -> usize {
        self.shell.app.dialogs.len()
    }
}

/// Run `f`, turning a crash into an error message.
fn guarded(f: impl FnOnce()) -> Result<(), String> {
    *PANIC.lock().unwrap_or_else(|e| e.into_inner()) = None;
    catch_unwind(AssertUnwindSafe(f)).map_err(|_| PANIC.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_else(|| "crashed".into()))
}

/// The sample poster, with a table on it too.
fn poster() -> crate::model::Project {
    use crate::model::{Content, Item, Rgba, TextLook};
    let mut p = crate::sample::poster();
    let id = p.fresh_id();
    let mut it = Item::new(id, TABLE, Content::Table(Box::new(crate::table::Table::new(2, 3, TextLook::default()))));
    crate::table::dress(&mut it, 1, Rgba::hex("#2f6fb0"));
    p.panels[0].items.push(it);
    p
}
const TABLE: crate::model::Frame = crate::model::Frame { x: 2.0, y: 8.8, w: 4.5, h: 1.0 };

/// One item of each kind on the sample poster.
fn one_of_each(app: &App) -> Vec<(String, u64)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for it in &app.doc.panels[0].items {
        let kind = format!("{:?}", it.content).split([' ', '(', '{']).next().unwrap_or("").to_string();
        if seen.insert(kind.clone()) {
            out.push((kind, it.id));
        }
    }
    out
}

/// Every tool and menu item, once each.
fn every_act() -> Vec<(String, Act)> {
    let mut out: Vec<(String, Act)> = Vec::new();
    for (name, act, _) in crate::chrome::search_index() {
        if !out.iter().any(|(_, a)| *a == act) {
            out.push((name.split(" — ").next().unwrap_or(&name).to_string(), act));
        }
    }
    out
}

/// Windows that no tool opens directly, made fresh each time.
type Maker = fn(&App) -> Dialog;
fn other_windows() -> Vec<(&'static str, Maker)> {
    vec![
        ("Save changes?", |_| Dialog::ConfirmCloseTab(0)),
        ("Quit", |_| Dialog::ConfirmQuit),
        ("Missing Fonts", |_| Dialog::MissingFonts { missing: vec!["Pacifico".into(), "Goudy Old Style".into(), "Abril Fatface".into()], stage: crate::dialogs::MissingFonts::Ask }),
        ("Missing Fonts, getting them", |_| Dialog::MissingFonts { missing: vec!["Pacifico".into()], stage: crate::dialogs::MissingFonts::Getting }),
        ("Missing Fonts, done", |_| Dialog::MissingFonts { missing: vec!["Pacifico".into()], stage: crate::dialogs::MissingFonts::Done("Added \u{201c}Pacifico\u{201d}.\n\n\u{201c}Goudy Old Style\u{201d} isn't among the free online fonts, so a plain font stands in.".into()) }),
        ("Rename tab", |_| Dialog::RenameTab { index: 0, name: "Poster".into() }),
        ("Rename page", |_| Dialog::RenamePage { index: 0, name: "Front".into() }),
        ("Recover", |a| Dialog::Recover(vec![(1, "Lost poster".into(), a.doc.clone())])),
        ("Replace Picture", |_| Dialog::ReplacePicture),
        ("Message", |_| Dialog::Message { title: "A message".into(), body: "Something to say.".into() }),
        ("Choose a Shape", |_| Dialog::TextShape),
        ("Welcome", |_| Dialog::Welcome),
    ]
}

/// Windows with more to fit than usual: every step of updating, and long
/// names and paths.
fn crowded_windows() -> Vec<(&'static str, Maker)> {
    use crate::update::{Asset, Install, Release, Stage, UpdateState};
    fn update(stage: Stage) -> Dialog {
        Dialog::Update(Box::new(UpdateState { stage, slot: None, install: Install::AppImage, save_first: true }))
    }
    fn release(assets: Vec<Asset>) -> Release {
        Release { version: "10.20.30".into(), notes: "## New\n- One thing\n- Another thing".into(), page: String::new(), assets }
    }
    const LONG: &str = "A very long project name for the whole family reunion and birthday party in the summer of 2027";
    vec![
        ("Update: available", |_| {
            let name = format!("printcraft-linux-{}.AppImage", crate::update::arch());
            update(Stage::Available(release(vec![Asset { name, url: String::new(), size: 123_000_000, digest: None }])))
        }),
        ("Update: Android", |_| {
            let asset = Asset { name: "printcraft-10.20.30-android.apk".into(), url: String::new(), size: 7_000_000, digest: None };
            Dialog::Update(Box::new(UpdateState { stage: Stage::Available(release(vec![asset])), slot: None, install: Install::Android, save_first: false }))
        }),
        ("Update: no package", |_| update(Stage::Available(release(Vec::new())))),
        ("Update: up to date", |_| update(Stage::UpToDate)),
        ("Update: ready", |_| update(Stage::Ready("x".into()))),
        ("Update: done", |_| update(Stage::Done("The new version is in your Downloads folder.".into()))),
        ("Update: failed", |_| update(Stage::Failed("Couldn't reach GitHub.".into()))),
        ("Recover, long name", |a| Dialog::Recover(vec![(1, LONG.into(), a.doc.clone()), (2, "Card".into(), a.doc.clone())])),
    ]
}

/// The text in a drawn shape, with where it shows on the screen.
fn drawn_text(shape: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| drawn_text(s, clip, out)),
        egui::Shape::Text(t) if !t.galley.text().trim().is_empty() => {
            // line by line, so a wrapped paragraph isn't one big box
            for row in &t.galley.rows {
                let r = row.rect().translate(t.pos.to_vec2()).intersect(clip);
                if r.is_positive() {
                    out.push((t.galley.text().chars().take(40).collect(), r));
                }
            }
        }
        _ => {}
    }
}

/// Tables the way a person uses them: click, type, Tab, Shift+click, drag a
/// line, undo.
#[test]
#[ignore]
fn sweep_table_typing() {
    let _lock = sandbox();
    for modern in [false, true] {
        let mut h = Harness::new(Look::Light, Accent::Teal, modern);
        let id = h.shell.app.doc.panels[0].items.last().unwrap().id;
        let table = |h: &Harness| h.shell.app.item(id).unwrap().table().unwrap().clone();
        // Where a point on the page is on the screen.
        let (scale, origin, _, _): (f32, Pos2, usize, usize) = h.ctx.data(|d| d.get_temp(egui::Id::new("canvas-memo"))).unwrap();
        let at = move |x: f32, y: f32| origin + vec2(TABLE.x + x, TABLE.y + y) * scale;
        let key = |key: Key, modifiers: Modifiers| vec![Event::ModifiersChanged(modifiers), Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }, Event::ModifiersChanged(Modifiers::NONE)];
        let (first, last) = (at(0.7, 0.25), at(4.0, 0.75));
        h.click(first);
        assert_eq!((h.shell.app.selected.clone(), h.shell.app.editing.is_some()), (vec![id], false), "the first click selects");
        h.time += 1.0;
        h.click(first);
        assert_eq!(h.shell.app.edit_cell, Some(0), "the second click types");
        h.frame(vec![Event::Text("One".into())]);
        h.frame(key(Key::Tab, Modifiers::NONE));
        h.frames(2);
        h.frame(vec![Event::Text("Two".into())]);
        h.frames(2);
        assert_eq!((table(&h).cells[0].text.as_str(), table(&h).cells[1].text.as_str()), ("One", "Two"));
        h.frame(key(Key::Tab, Modifiers::SHIFT));
        h.frames(2);
        assert_eq!(h.shell.app.edit_cell, Some(0), "Shift+Tab goes back");
        // Another cell, straight from typing; Tab in the last one adds a row.
        h.time += 1.0;
        h.click(last);
        assert_eq!(h.shell.app.edit_cell, Some(5));
        h.frame(key(Key::Tab, Modifiers::NONE));
        h.frames(2);
        assert_eq!((table(&h).rows.len(), h.shell.app.edit_cell), (3, Some(6)));
        // Long words make the row taller, not spill out.
        let tall = h.shell.app.item(id).unwrap().frame.h;
        h.frame(vec![Event::Text("Several words that need more than one line in here".into())]);
        h.frames(2);
        assert!(h.shell.app.item(id).unwrap().frame.h > tall + 0.2);
        h.frame(key(Key::Escape, Modifiers::NONE));
        h.frames(2);
        assert_eq!((h.shell.app.editing.is_some(), h.shell.app.selected.clone()), (false, vec![id]), "Esc stops typing and keeps the table");
        // Shift+click chooses several cells; Merge joins them.
        h.shell.app.cell_pick = Some(crate::table::Pick { item: id, from: 0, to: 0 });
        let two = at(1.8, 0.25);
        h.frame(vec![Event::ModifiersChanged(Modifiers::SHIFT), Event::PointerMoved(two)]);
        for pressed in [true, false] {
            h.frame(vec![Event::ModifiersChanged(Modifiers::SHIFT), Event::PointerButton { pos: two, button: PointerButton::Primary, pressed, modifiers: Modifiers::SHIFT }]);
        }
        h.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        assert_eq!(h.shell.app.chosen_block(), Some((0, 0, 0, 1)));
        assert!(h.shell.app.editing.is_none());
        let ctx = h.ctx.clone();
        h.shell.app.run(Act::Table(crate::table::Op::Merge), &ctx);
        assert_eq!((table(&h).cells[0].across, table(&h).cells[0].text.as_str()), (2, "One\nTwo"));
        h.shell.app.run(Act::Undo, &ctx);
        assert_eq!(table(&h).cells[0].across, 1);
        // Drag the first upright line to the right.
        h.shell.app.selected = vec![id];
        h.frames(2);
        let (a, b) = (at(1.5, 0.2), at(2.0, 0.2));
        h.frame(vec![Event::PointerMoved(a)]);
        h.frame(vec![Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
        h.frame(vec![Event::PointerMoved(b)]);
        h.frame(vec![Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
        h.frames(2);
        assert!((table(&h).xs(TABLE.w)[1] - 2.0).abs() < 0.03, "{:?}", table(&h).xs(TABLE.w));
        assert_eq!(h.shell.app.item(id).unwrap().frame.x, TABLE.x, "the table itself stays");
    }
}

/// The Online Fonts window with the real list (needs the internet): it goes
/// all the way to the end, and previews keep coming there and in a search.
#[test]
#[ignore]
fn sweep_online_fonts() {
    use crate::dialogs::{Dialog, FontPreview};
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    h.reset(None);
    let ctx = h.ctx.clone();
    // This one test does go online (sandbox() turns that off again for the next).
    crate::platform::OFFLINE.store(false, std::sync::atomic::Ordering::Relaxed);
    h.shell.app.run(Act::GetFonts, &ctx);
    // (fonts listed, previews ready, missing, waiting)
    fn state(h: &mut Harness) -> (usize, usize, usize, usize) {
        let Some(Dialog::Fonts { list, previews, .. }) = h.shell.app.dialogs.last() else { panic!("closed") };
        let n = |f: fn(&FontPreview) -> bool| previews.values().filter(|p| f(p)).count();
        (list.len(), n(|p| matches!(p, FontPreview::Ready(_))), n(|p| matches!(p, FontPreview::Missing)), n(|p| matches!(p, FontPreview::Waiting)))
    }
    // Draw until every preview asked for has come (or half a minute passes).
    fn settle(h: &mut Harness) -> (usize, usize, usize, usize) {
        let start = std::time::Instant::now();
        loop {
            h.frames(3);
            std::thread::sleep(std::time::Duration::from_millis(50));
            let s = state(h);
            if (s.0 > 0 && s.1 + s.2 > 0 && s.3 == 0) || start.elapsed().as_secs() > 30 {
                return s;
            }
        }
    }
    let first = settle(&mut h);
    println!("top: {first:?}");
    assert!(first.0 > 2000 && first.1 >= 5 && first.3 == 0);
    // To the very end.
    let last = { let Some(Dialog::Fonts { list, .. }) = h.shell.app.dialogs.last() else { panic!() }; list.last().unwrap().id.clone() };
    let middle = SCREEN.to_pos2() / 2.0;
    h.frame(vec![Event::PointerMoved(middle)]);
    for _ in 0..40 {
        h.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -5000.0), source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move }]);
    }
    h.frames(20);
    let end = settle(&mut h);
    println!("end: {end:?}");
    let Some(Dialog::Fonts { previews, filter, .. }) = h.shell.app.dialogs.last_mut() else { panic!() };
    assert!(previews.contains_key(&last), "{last} is reached");
    *filter = "script".into();
    let found = settle(&mut h);
    h.frames(10);
    let found2 = settle(&mut h);
    println!("script: {found:?} {found2:?}");
    assert!(found2.1 > end.1 + 4 && found2.3 == 0);
    // One that only comes packed for web pages.
    let Some(Dialog::Fonts { filter, .. }) = h.shell.app.dialogs.last_mut() else { panic!() };
    *filter = "absans".into();
    h.frames(3);
    settle(&mut h);
    let Some(Dialog::Fonts { previews, .. }) = h.shell.app.dialogs.last() else { panic!() };
    assert!(matches!(previews.get("absans"), Some(FontPreview::Ready(_))));
    // Add it: it's in the font list right away.
    let font = { let Some(Dialog::Fonts { list, .. }) = h.shell.app.dialogs.last() else { panic!() }; list.iter().find(|f| f.id == "absans").unwrap().clone() };
    let before = h.shell.app.fonts.families().len();
    h.shell.app.online.install_font(font, &ctx);
    let start = std::time::Instant::now();
    while h.shell.app.fonts.families().len() == before && start.elapsed().as_secs() < 30 {
        h.frames(2);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(h.shell.app.fonts.families().iter().any(|f| f.to_lowercase().contains("absans")), "Absans is listed");
    crate::platform::OFFLINE.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// A design with fonts that aren't here: the offer, getting them (needs the
/// internet), and not asking again about the one that isn't free.
#[test]
#[ignore]
fn sweep_missing_fonts() {
    use crate::dialogs::{Dialog, MissingFonts};
    use crate::model::Content;
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    h.reset(None);
    let ctx = h.ctx.clone();
    let mut doc = h.shell.app.doc.clone();
    let names = ["Zilla Slab Highlight", "No Such Font 123"];
    let mut k = 0;
    for i in &mut doc.panels[0].items {
        if let Content::Text { look, .. } | Content::Headline { look, .. } = &mut i.content
            && k < 2
        {
            look.family = names[k].into();
            k += 1;
        }
    }
    assert_eq!(k, 2);
    let open = |h: &mut Harness| {
        let json = doc.to_json().unwrap();
        h.shell.app.open_file(crate::platform::Opened { name: "Fancy.pcraft".into(), bytes: json, path: None });
        let start = std::time::Instant::now();
        while h.shell.app.check_fonts && start.elapsed().as_secs() < 30 {
            h.frames(2);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.frames(3);
    };
    open(&mut h);
    let Some(Dialog::MissingFonts { missing, .. }) = h.shell.app.dialogs.last() else { panic!("no offer") };
    assert_eq!(missing.iter().map(String::as_str).collect::<Vec<_>>(), ["No Such Font 123", "Zilla Slab Highlight"]);
    crate::platform::OFFLINE.store(false, std::sync::atomic::Ordering::Relaxed);
    let at = h.targets.iter().find(|t| t.label == "Get the Fonts").expect("the button").rect.center();
    h.click(at);
    let start = std::time::Instant::now();
    let words = loop {
        h.frames(2);
        std::thread::sleep(std::time::Duration::from_millis(50));
        if let Some(Dialog::MissingFonts { stage: MissingFonts::Done(w), .. }) = h.shell.app.dialogs.last() {
            break w.clone();
        }
        assert!(start.elapsed().as_secs() < 40, "no answer");
    };
    crate::platform::OFFLINE.store(true, std::sync::atomic::Ordering::Relaxed);
    println!("{words}");
    assert!(words.contains("Added \u{201c}Zilla Slab Highlight\u{201d}") && words.contains("No Such Font 123"));
    assert!(h.shell.app.fonts.knows(names[0]));
    h.shell.app.dialogs.clear();
    h.shell.app.fonts_asked.clear();
    open(&mut h);
    assert!(h.shell.app.dialogs.is_empty(), "nothing left to ask");
    let _ = ctx;
}

/// Android says a moment later how saving went; changes made meanwhile, a
/// cancel or a failure mustn't pass for saved.
#[test]
#[ignore]
fn sweep_android_saving() {
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    h.frames(2);
    let ctx = h.ctx.clone();
    let place = std::path::PathBuf::from("/android/6162/Party.pcraft");
    let app = &mut h.shell.app;
    let begin = |app: &mut App| {
        app.dirty = true;
        app.saving = Some((app.recovery_id, crate::app::print_of(&app.doc)));
    };
    begin(app);
    app.android_saved("canceled", None, &ctx);
    assert!(app.dirty && app.path.is_none());
    begin(app);
    app.android_saved("saved", Some(place.clone()), &ctx);
    assert!(!app.dirty && app.path.as_ref() == Some(&place) && app.display_name() == "Party");
    begin(app);
    app.doc.width += 1.0;
    app.android_saved("saved", Some(place.clone()), &ctx);
    assert!(app.dirty, "changed while saving");
    begin(app);
    app.close_when_saved = true;
    app.android_saved("canceled", None, &ctx);
    assert!(app.dirty && app.path.is_some() && !app.close_when_saved, "still open, same file");
    begin(app);
    app.android_saved("failed", Some(place.clone()), &ctx);
    assert!(app.dirty && app.path.is_none(), "asks where next time");
    let id = app.recovery_id;
    begin(app);
    app.close_when_saved = true;
    app.android_saved("saved", Some(place), &ctx);
    assert!(app.recovery_id != id && !app.dirty, "closed once saved");
}

/// Android's Back button closes one thing at a time, front to back.
#[test]
#[ignore]
fn sweep_back_button() {
    use crate::dialogs::Dialog;
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    h.screen = vec2(390.0, 844.0);
    let first = one_of_each(&h.shell.app).first().map(|k| k.1);
    h.reset(first);
    let ctx = h.ctx.clone();
    let can = |h: &mut Harness| {
        h.frames(2);
        crate::platform::CAN_GO_BACK.load(std::sync::atomic::Ordering::Relaxed)
    };
    h.shell.app.tool = Some(crate::phone_tools::Tool::Arrange);
    h.shell.app.run(Act::Settings, &ctx);
    assert!(can(&mut h));
    h.shell.app.go_back(&ctx);
    assert!(can(&mut h) && h.shell.app.dialogs.is_empty() && h.shell.app.tool.is_some());
    h.shell.app.go_back(&ctx);
    assert!(can(&mut h) && h.shell.app.tool.is_none() && !h.shell.app.selected.is_empty());
    h.shell.app.go_back(&ctx);
    assert!(!can(&mut h) && h.shell.app.selected.is_empty(), "then the app is left");
    let doc = h.shell.app.doc.clone();
    h.shell.app.dialogs.push(Dialog::Recover(vec![(1, "Lost".into(), doc)]));
    h.shell.app.go_back(&ctx);
    assert_eq!(h.shell.app.dialogs.len(), 1, "lost work needs an answer");
}

/// The phone's tools: every panel for every kind of thing on the page fits,
/// overlaps nothing, and closes from its own button.
#[test]
#[ignore]
fn sweep_phone_tools() {
    use crate::phone_tools::{Button, buttons};
    let _lock = sandbox();
    for (screen, look) in [(vec2(390.0, 844.0), Look::Light), (vec2(360.0, 640.0), Look::Dark), (vec2(844.0, 390.0), Look::Light), (vec2(740.0, 300.0), Look::Dark), (vec2(640.0, 360.0), Look::Light), (vec2(800.0, 1280.0), Look::Light), (vec2(1280.0, 800.0), Look::Light)] {
        let side = screen.x > screen.y;
        let mut h = Harness::new(look, Accent::Teal, false);
        crate::phone::TOUCH.store(screen.x.min(screen.y) > 560.0, std::sync::atomic::Ordering::Relaxed);
        h.screen = screen;
        h.reset(None);
        let mut picks: Vec<Vec<u64>> = h.shell.app.page().items.iter().map(|i| vec![i.id]).collect();
        let all: Vec<u64> = picks.iter().flatten().copied().collect();
        picks.push(all[..2].to_vec());
        let none = (Vec::new(), Vec::new());
        for pick in picks {
            h.reset(None);
            h.shell.app.selected = pick.clone();
            h.frames(2);
            let list = buttons(&h.shell.app).expect("tools");
            for b in list {
                let Button::Open(tool) = b else { continue };
                let place = |h: &Harness| h.targets.iter().filter(|t| t.label == tool.name()).map(|t| t.rect.center()).max_by(|a, b| if side { b.x.total_cmp(&a.x) } else { a.y.total_cmp(&b.y) }).unwrap_or_else(|| panic!("{screen}: no {}", tool.name()));
                let at = place(&h);
                h.click(at);
                h.frames(4);
                assert_eq!(h.shell.app.tool, Some(tool), "{screen} {pick:?}");
                // Rows scrolled partly behind the buttons end where they do.
                let foot = if side { f32::MAX } else { at.y - 30.0 };
                for t in h.targets.iter_mut().filter(|t| t.rect.top() < foot) {
                    t.rect.max.y = t.rect.max.y.min(foot);
                }
                assert_eq!(overlaps(&h, &none), Vec::<String>::new(), "{screen} {}", tool.name());
                for t in &h.targets {
                    assert!((t.rect.left() >= -1.0 && t.rect.right() <= screen.x + 1.0) || t.label.is_empty(), "{screen} {}: {} hangs off at {:?}", tool.name(), t.name(), t.rect);
                }
                let at = place(&h);
                h.click(at);
                assert_eq!(h.shell.app.tool, None, "{screen}: {} closes", tool.name());
            }
        }
    }
}

/// Every pop-up window as a phone's panel: nothing hangs off or overlaps,
/// and it swipes away.
#[test]
#[ignore]
fn sweep_phone_windows() {
    let _lock = sandbox();
    let mut wrong = BTreeSet::new();
    // SWEEP_ONLY=0 to 7 checks one screen, to run them side by side.
    let only: Option<usize> = std::env::var("SWEEP_ONLY").ok().and_then(|v| v.parse().ok());
    for (k, screen) in [vec2(390.0, 844.0), vec2(360.0, 640.0), vec2(844.0, 390.0), vec2(640.0, 360.0), vec2(600.0, 960.0), vec2(960.0, 600.0), vec2(800.0, 1280.0), vec2(1280.0, 800.0)].into_iter().enumerate() {
        if only.is_some_and(|o| o != k) {
            continue;
        }
        let mut h = Harness::new(Look::Light, Accent::Teal, false);
        crate::phone::TOUCH.store(k >= 4, std::sync::atomic::Ordering::Relaxed);
        h.screen = screen;
        h.reset(None);
        let kinds = one_of_each(&h.shell.app);
        type Open = Box<dyn Fn(&mut Harness)>;
        let mut all: Vec<(String, Open)> = Vec::new();
        for (name, act) in every_act() {
            all.push((name, Box::new(move |h: &mut Harness| {
                let ctx = h.ctx.clone();
                h.shell.app.run(act.clone(), &ctx);
            })));
        }
        for (name, make) in other_windows() {
            all.push((name.to_string(), Box::new(move |h: &mut Harness| {
                let d = make(&h.shell.app);
                h.shell.app.dialogs.push(d);
            })));
        }
        for tab in 0..7u8 {
            all.push((format!("Photo Editor, tool {tab}"), Box::new(move |h: &mut Harness| {
                let ctx = h.ctx.clone();
                let it = h.shell.app.first_selected().expect("the photo");
                let Content::Picture { asset } = it.content else { panic!("not a photo") };
                let d = Dialog::photo(it.id, asset, tab, &h.shell.app, &ctx);
                h.shell.app.dialogs.push(d);
            })));
        }
        for part in 0..6usize {
            all.push((format!("Settings, part {part}"), Box::new(move |h: &mut Harness| {
                let ctx = h.ctx.clone();
                h.shell.app.settings_section = part;
                h.shell.app.run(Act::Settings, &ctx);
            })));
        }
        for (name, open) in all {
            if name == "New Tab" {
                continue; // New Project, in a tab
            }
            for sel in std::iter::once(None).chain(kinds.iter().map(|k| Some(k.1))) {
                h.reset(sel);
                if name.starts_with("Photo Editor, tool") {
                    if sel.is_some() {
                        continue; // always the same photo
                    }
                    let ctx = h.ctx.clone();
                    h.shell.app.add_picture_bytes("Test photo", crate::sample::test_photo(), "", &ctx);
                    h.frames(4);
                }
                let behind = (h.targets.clone(), h.texts.clone());
                open(&mut h);
                h.frames(8);
                if h.open_count() == 0 {
                    continue;
                }
                let what = format!("{screen} {name}");
                // Only what's in the panel, as far as it shows.
                let place = h.ctx.memory(|m| m.areas().visible_layer_ids().into_iter().filter(|l| l.order >= egui::Order::Middle).filter_map(|l| m.area_rect(l.id)).filter(|r| r.area() < screen.x * screen.y - 1.0).last()).unwrap_or(Rect::from_min_size(Pos2::ZERO, screen));
                let place = place.intersect(Rect::from_min_size(Pos2::ZERO, screen));
                for t in h.targets.iter().filter(|t| !behind.0.contains(t) && t.rect.center().y > place.top() && t.rect.center().y < place.bottom() && t.rect.left() < place.right() - 2.0 && t.rect.area() < screen.x * screen.y - 1.0) {
                    if t.rect.left() < place.left() - 1.0 || t.rect.right() > place.right() + 1.0 {
                        wrong.insert(format!("{what}: {} hangs off ({:.0} to {:.0} in {:.0} to {:.0})", t.name(), t.rect.left(), t.rect.right(), place.left(), place.right()));
                    }
                }
                for (words, r) in h.texts.iter().filter(|t| !behind.1.contains(t) && place.contains(t.1.center())) {
                    if r.right() > place.right() + 1.0 || r.left() < place.left() - 1.0 {
                        wrong.insert(format!("{what}: words \"{words}\" hang off"));
                    }
                }
                let held: Vec<Target> = h.targets.clone();
                // Buttons end where the list they're in does.
                for t in &mut h.targets {
                    if let Some(k) = h.texts.iter().position(|x| t.label.contains(x.0.as_str()) && t.rect.expand(2.0).contains_rect(x.1)) {
                        t.rect = t.rect.intersect(h.clips[k]);
                    }
                }
                h.targets.retain(|t| place.contains_rect(t.rect));
                let texts = h.texts.clone();
                h.texts.retain(|t| place.contains_rect(t.1) && !h.cut.contains(t));
                // Tabs appear behind it, and tips aren't part of it.
                h.texts.retain(|t| !["Untitled", "All changes", "Not saved", "Saved", "Opens Google"].iter().any(|w| t.0.trim_start_matches("• ").starts_with(w)));
                for o in overlaps(&h, &behind) {
                    wrong.insert(format!("{what}: {o}"));
                }
                (h.targets, h.texts) = (held, texts);
                // Swiped away by its title.
                let count = h.open_count();
                let (from, by) = if screen.x > screen.y && (k < 4 || crate::phone::covered(&h.ctx).is_some()) { (pos2(place.left() + 200.0, place.top() + 12.0), vec2(-190.0, 0.0)) } else { (place.left_top() + vec2(60.0, 14.0), vec2(0.0, 200.0)) };
                h.time += 1.0;
                h.frame(vec![Event::PointerMoved(from), Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
                for k in 1..=8 {
                    h.frame(vec![Event::PointerMoved(from + by * k as f32 / 8.0)]);
                }
                h.frame(vec![Event::PointerButton { pos: from + by, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }]);
                h.frames(40);
                if h.open_count() >= count {
                    wrong.insert(format!("{what}: didn't swipe away"));
                }
                break;
            }
        }
    }
    for w in &wrong {
        println!("WRONG {w}");
    }
    assert!(wrong.is_empty(), "{} things wrong", wrong.len());
}

/// Fingers on the phone layout: tap, drag, pinch, long press and typing.
#[test]
#[ignore]
fn sweep_touch() {
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    h.screen = vec2(390.0, 844.0);
    h.reset(None);
    use egui::TouchPhase::{End, Move, Start};
    let tap = |h: &mut Harness, p: Pos2| {
        touch(h, Start, &[(0, p)]);
        touch(h, End, &[(0, p)]);
        h.frames(2);
        h.time += 1.0;
    };
    let view = |h: &Harness| h.ctx.data(|d| d.get_temp::<(f32, Pos2, usize, usize)>(egui::Id::new("canvas-memo"))).map(|v| (v.0, v.1)).unwrap();
    let on = |h: &Harness, x: f32, y: f32| view(h).1 + vec2(x, y) * view(h).0;
    let items = h.shell.app.page().items.clone();
    let text = items.iter().find(|i| matches!(i.content, crate::model::Content::Text { shape: None, .. })).unwrap().clone();
    let (cx, cy) = text.frame.center();
    let drag = |h: &mut Harness, from: &[(u64, Pos2)], by: egui::Vec2| {
        for (k, f) in from.iter().enumerate() {
            if k > 0 {
                // browsers report the first finger as pressing again
                h.frame(vec![Event::PointerButton { pos: from[0].1 + by * 0.1, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
            }
            touch(h, Start, &[*f]);
            if k == 0 {
                touch(h, Move, &[(f.0, f.1 + by * 0.1)]);
            }
        }
        let at = |t: f32| from.iter().map(|f| (f.0, f.1 + by * t)).collect::<Vec<_>>();
        for k in 1..=5 {
            touch(h, Move, &at(k as f32 / 5.0));
        }
        touch(h, End, &at(1.0));
        h.frames(2);
        h.time += 1.0;
    };
    // One finger across an empty spot draws a box around things, then Group
    // keeps them together.
    let bare = |x: f32, y: f32| {
        !items.iter().any(|i| {
            let f = i.frame;
            // a border only counts along its edge
            let edge = if matches!(i.content, crate::model::Content::Border { .. }) { 0.4 } else { 0.0 };
            let inside = |m: f32| x > f.x + m && x < f.x + f.w - m && y > f.y + m && y < f.y + f.h - m;
            inside(-0.1) && (edge == 0.0 || !inside(edge))
        })
    };
    let spot = (0..400).map(|k| (0.5 + (k % 20) as f32 * 0.375, 0.5 + (k / 20) as f32 * 0.5)).filter(|p| bare(p.0, p.1)).min_by(|a, b| (a.0 - cx).hypot(a.1 - cy).total_cmp(&(b.0 - cx).hypot(b.1 - cy))).expect("an empty spot");
    let bare_spot = spot;
    let empty = on(&h, spot.0, spot.1);
    let to = on(&h, cx, cy) - empty;
    drag(&mut h, &[(0, empty)], to);
    assert!(h.shell.app.selected.contains(&text.id), "{:?}", h.shell.app.selected);
    assert_eq!(h.shell.app.page().items, items, "nothing moved");
    // Two fingers move the page, and change nothing on it or in the selection.
    let (start, p) = (view(&h).1, on(&h, cx, cy));
    h.shell.app.selected.clear();
    drag(&mut h, &[(0, p), (1, p + vec2(80.0, 0.0))], vec2(0.0, -60.0));
    let went = view(&h).1.y - start.y;
    assert!((-75.0..-40.0).contains(&went), "the page moved {went}");
    assert!(h.shell.app.page().items == items && h.shell.app.selected.is_empty());
    // A tap selects it; then a drag moves it.
    let p = on(&h, cx, cy);
    tap(&mut h, p);
    assert_eq!(h.shell.app.selected, [text.id]);
    touch(&mut h, Start, &[(0, p)]);
    for k in 1..=4 {
        touch(&mut h, Move, &[(0, p + vec2(0.0, 12.0 * k as f32))]);
    }
    touch(&mut h, End, &[(0, p + vec2(0.0, 48.0))]);
    h.frames(2);
    assert!(h.shell.app.item(text.id).unwrap().frame.y > text.frame.y + 0.5);
    let ctx = h.ctx.clone();
    h.shell.app.run(Act::Undo, &ctx);
    h.time += 1.0;
    // Pinch: twice the size, the spot between the fingers stays put, and the
    // selected thing the first finger landed on doesn't move.
    let p = on(&h, cx, cy);
    let (scale, spot) = (view(&h).0, ((p - view(&h).1) / view(&h).0));
    let apart = |d: f32| [(0, p - vec2(d, 0.0)), (1, p + vec2(d, 0.0))];
    touch(&mut h, Start, &[apart(40.0)[0]]);
    touch(&mut h, Move, &[(0, p - vec2(48.0, 0.0))]);
    touch(&mut h, Start, &[(1, p + vec2(48.0, 0.0))]);
    let mut slowest = 0.0f32;
    for d in [50.0, 60.0, 70.0, 80.0, 90.0, 96.0, 96.0] {
        let t = std::time::Instant::now();
        touch(&mut h, Move, &apart(d));
        slowest = slowest.max(t.elapsed().as_secs_f32() * 1000.0);
        assert_eq!(h.shell.app.redrawn, 0, "nothing is drawn afresh while pinching");
    }
    println!("slowest pinch frame: {slowest:.1} ms");
    touch(&mut h, End, &apart(96.0));
    h.frames(3);
    assert!((view(&h).0 / scale - 2.0).abs() < 0.25, "{} times", view(&h).0 / scale);
    let moved = on(&h, spot.x, spot.y).distance(p);
    assert!(moved < 12.0, "the spot moved {moved}");
    assert_eq!(h.shell.app.item(text.id).unwrap().frame, text.frame);
    assert!(!h.shell.app.pinching);
    // Two-finger moves from an empty spot keep what's selected, too.
    h.reset(Some(text.id));
    let empty = on(&h, bare_spot.0, bare_spot.1);
    drag(&mut h, &[(0, empty), (1, empty + vec2(60.0, 0.0))], vec2(0.0, -30.0));
    assert_eq!(h.shell.app.selected, [text.id]);
    // A long press opens the menu for what's under it.
    h.reset(None);
    let p = on(&h, cx, cy);
    touch(&mut h, Start, &[(0, p)]);
    h.frames(20);
    assert_eq!(h.shell.app.selected, [text.id]);
    // Let go without sliding: the ring stays, to tap.
    let mid = h.shell.app.ring.as_ref().expect("the ring").center;
    touch(&mut h, End, &[(0, p)]);
    h.frames(3);
    assert!(h.shell.app.ring.is_some(), "it stays when the finger lifts");
    // Tapping Duplicate (straight up) makes a copy and puts the ring away.
    let count = h.shell.app.page().items.len();
    tap(&mut h, mid - vec2(0.0, 72.0));
    assert!(h.shell.app.ring.is_none() && h.shell.app.page().items.len() == count + 1);
    // Hold, slide out through Align (to the right), let go on an outer one.
    h.reset(None);
    h.time += 1.0;
    let p = on(&h, cx, cy);
    touch(&mut h, Start, &[(0, p)]);
    h.frames(20);
    let mid = h.shell.app.ring.as_ref().expect("the ring").center;
    let dir = |t: f32| vec2((t * std::f32::consts::TAU).sin(), -(t * std::f32::consts::TAU).cos());
    for (t, r) in [(0.25, 50.0), (0.25, 90.0), (0.25 + 0.05, 140.0), (0.25 + 0.05, 140.0)] {
        touch(&mut h, Move, &[(0, mid + dir(t) * r)]);
    }
    touch(&mut h, End, &[(0, mid + dir(0.25 + 0.05) * 140.0)]);
    h.frames(3);
    assert!(h.shell.app.ring.is_none());
    assert_eq!(h.shell.app.shown_look().unwrap().align, crate::model::Align::Right);
    assert_eq!(h.shell.app.item(text.id).unwrap().frame, text.frame, "nothing moved");
    // The same way to a color, straight across from Layer.
    h.time += 1.0;
    let k = crate::ring::choices(&h.shell.app).iter().position(|c| c.word == "Color").unwrap() as f32 / 8.0;
    touch(&mut h, Start, &[(0, p)]);
    h.frames(20);
    let mid = h.shell.app.ring.as_ref().expect("the ring").center;
    let was = h.shell.app.shown_look().unwrap().color;
    for (t, r) in [(k, 80.0), (k - 0.05, 145.0), (k - 0.05, 145.0)] {
        touch(&mut h, Move, &[(0, mid + dir(t) * r)]);
    }
    touch(&mut h, End, &[(0, mid + dir(k - 0.05) * 145.0)]);
    h.frames(3);
    assert!(h.shell.app.shown_look().unwrap().color != was, "a new color");
    // Sliding away and back to the middle changes nothing.
    h.time += 1.0;
    let before = h.shell.app.doc.clone();
    touch(&mut h, Start, &[(0, p)]);
    h.frames(20);
    let mid = h.shell.app.ring.as_ref().expect("the ring").center;
    touch(&mut h, Move, &[(0, mid + vec2(0.0, 80.0))]);
    touch(&mut h, Move, &[(0, mid)]);
    touch(&mut h, End, &[(0, mid)]);
    h.frames(3);
    assert!(h.shell.app.ring.is_none() && h.shell.app.doc == before);
    h.time += 1.0;
    // Swiping menus away: down, or left when held sideways.
    for (screen, away, other) in [(vec2(390.0, 844.0), vec2(0.0, 1.0), vec2(0.0, -1.0)), (vec2(844.0, 390.0), vec2(-1.0, 0.0), vec2(1.0, 0.0))] {
        h.screen = screen;
        // Slides a finger from `p` by `d` in steps, and lets go.
        let slide = |h: &mut Harness, p: Pos2, d: egui::Vec2| {
            touch(h, Start, &[(0, p)]);
            for k in 1..=8 {
                touch(h, Move, &[(0, p + d * k as f32 / 8.0)]);
            }
            touch(h, End, &[(0, p + d)]);
            h.frames(60);
            h.time += 1.0;
        };
        // A sheet, by its title and from a tile in its list.
        for from in [vec2(60.0, 25.0), vec2(120.0, 110.0)] {
            h.reset(None);
            h.shell.app.sheet = Some(crate::phone::Sheet::Add);
            h.frames(3);
            let corner = h.ctx.memory(|m| m.area_rect(egui::Id::new("phone-sheet"))).unwrap().min;
            let start = corner + if away.x < 0.0 { from + vec2(150.0, 0.0) } else { from };
            slide(&mut h, start, other * 60.0);
            slide(&mut h, start, away * 30.0);
            assert!(h.shell.app.sheet.is_some(), "{screen}: a small slide leaves it");
            assert_eq!(h.ctx.memory(|m| m.area_rect(egui::Id::new("phone-sheet"))).unwrap().min, corner, "{screen}: back in place");
            if away.y > 0.0 {
                // scroll down, and a swipe back only scrolls up
                slide(&mut h, start + vec2(0.0, 250.0), vec2(0.0, -200.0));
                slide(&mut h, start + vec2(0.0, 120.0), vec2(0.0, 220.0));
                assert!(h.shell.app.sheet.is_some(), "a scrolled list scrolls");
            }
            slide(&mut h, start, away * 110.0);
            assert!(h.shell.app.sheet.is_none() && h.shell.app.dialogs.is_empty(), "{screen}: swiped away");
        }
        // A tool's panel; mixing a color in the square doesn't move it.
        h.reset(Some(text.id));
        h.shell.app.tool = Some(crate::phone_tools::Tool::Color);
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("color-chooser-tab"), 1usize));
        h.frames(4);
        let title = h.texts.iter().filter(|t| t.0 == "Color").map(|t| t.1).min_by(|a, b| b.height().total_cmp(&a.height())).unwrap().center();
        let tab = h.targets.iter().find(|t| t.label == "Custom").expect("Custom").rect;
        let was = h.shell.app.shown_look().unwrap().color;
        slide(&mut h, tab.center() + vec2(60.0, 60.0), away * 130.0);
        assert!(h.shell.app.tool.is_some() && h.shell.app.shown_look().unwrap().color != was, "{screen}: the color square");
        slide(&mut h, title + vec2(150.0, 0.0), away * 260.0);
        assert!(h.shell.app.tool.is_none(), "{screen}: the panel, swiped away");
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("color-chooser-tab"), 0usize));
    }
    h.screen = vec2(390.0, 844.0);
    h.reset(None);
    // Picking a shape puts its window away.
    let ctx = h.ctx.clone();
    h.shell.app.run(Act::MoreShapes, &ctx);
    h.frames(4);
    let count = h.shell.app.page().items.len();
    let first = crate::model::Outline::ALL[0].label();
    let star = h.texts.iter().find(|t| t.0 == first).unwrap_or_else(|| panic!("no {first} in {:?}", h.texts)).1.center();
    tap(&mut h, star - vec2(0.0, 30.0));
    assert!(h.shell.app.dialogs.is_empty() && h.shell.app.page().items.len() == count + 1, "one shape, window gone");
    // Typing: readable, above the keyboard, and back to how it was after.
    h.reset(Some(text.id));
    let before = view(&h);
    let edit = h.targets.iter().find(|t| t.label == "Edit").expect("Edit").rect.center();
    tap(&mut h, edit);
    assert!(h.shell.app.editing.is_some());
    h.screen.y = 430.0; // the keyboard comes up
    h.frames(6);
    let f = h.shell.app.item(text.id).unwrap().frame;
    let (top, bottom) = (on(&h, f.x, f.y).y, on(&h, f.x, f.y + f.h).y);
    assert!(view(&h).0 * 20.0 / 72.0 >= 16.0, "the letters are {} tall", view(&h).0 * 20.0 / 72.0);
    assert!(top > 50.0 && bottom < 430.0, "{top} to {bottom}");
    h.screen.y = 844.0;
    let done = h.targets.iter().find(|t| t.label == "Done").expect("Done").rect.center();
    h.frames(2);
    let done = h.targets.iter().find(|t| t.label == "Done").map_or(done, |t| t.rect.center());
    tap(&mut h, done);
    h.frames(2);
    assert!(h.shell.app.editing.is_none());
    assert!((view(&h).0 - before.0).abs() < 0.01 && view(&h).1.distance(before.1) < 2.0, "{:?} {:?}", view(&h), before);
}

/// Phone-sized windows get the phone layout: every sheet opens from its
/// button and closes with a tap outside, and nothing overlaps or hangs off.
#[test]
#[ignore]
fn sweep_phone_layout() {
    let _lock = sandbox();
    for screen in [vec2(390.0, 844.0), vec2(360.0, 640.0), vec2(844.0, 390.0), vec2(740.0, 300.0), vec2(640.0, 360.0), vec2(600.0, 960.0), vec2(800.0, 1280.0), vec2(1280.0, 800.0)] {
        let mut h = Harness::new(Look::Light, Accent::Teal, false);
        let touch = |on| crate::phone::TOUCH.store(on, std::sync::atomic::Ordering::Relaxed);
        touch(screen.x.min(screen.y) > 560.0);
        h.screen = screen;
        h.reset(None);
        assert!(h.shell.app.phone);
        let whole = Rect::from_min_size(Pos2::ZERO, screen);
        let none = (Vec::new(), Vec::new());
        assert_eq!(overlaps(&h, &none), Vec::<String>::new(), "{screen}");
        for t in &h.targets {
            assert!(whole.expand(1.0).contains_rect(t.rect) || t.label.is_empty(), "{screen}: {} hangs off at {:?}", t.name(), t.rect);
        }
        for (sheet, name, _) in crate::phone::BUTTONS {
            let button = h.targets.iter().find(|t| t.label == name).unwrap_or_else(|| panic!("{screen}: no {name}")).rect.center();
            h.click(button);
            assert_eq!(h.shell.app.sheet, Some(sheet), "{screen}");
            h.click(pos2(screen.x - 20.0, 20.0));
            assert_eq!(h.shell.app.sheet, None, "{screen}: a tap outside closes {name}");
        }
        // A tool in a sheet runs and puts the sheet away.
        let add = h.targets.iter().find(|t| t.label == "Add").unwrap().rect.center();
        h.click(add);
        let items = h.shell.app.page().items.len();
        let body = h.ctx.memory(|m| m.area_rect(egui::Id::new("phone-sheet"))).unwrap();
        h.click(body.left_top() + vec2(120.0, 85.0));
        assert_eq!((h.shell.app.page().items.len(), h.shell.app.sheet), (items + 1, None), "{screen}: Text box adds one");
        assert!(h.shell.app.editing.is_some());
        let done = h.targets.iter().find(|t| t.label == "Done").unwrap_or_else(|| panic!("{screen}: no Done")).rect.center();
        h.click(done);
        assert!(h.shell.app.editing.is_none(), "{screen}: Done stops typing");
        // More: every subject opens, fits and goes back; searching finds tools.
        h.reset(None);
        let more = h.targets.iter().find(|t| t.label == "More").unwrap().rect.center();
        h.click(more);
        h.frames(3);
        // The search box takes the keyboard from a tap on its very edge.
        let field = h.targets.iter().find(|t| t.is_text()).expect("the search box").rect;
        h.click(pos2(field.center().x, field.bottom() + 2.0));
        h.frames(2);
        assert!(h.ctx.memory(|m| m.focused()).is_some() && h.ctx.egui_wants_keyboard_input(), "{screen}: tapping the search box's edge");
        for s in crate::chrome::sections() {
            let id = egui::Id::new("phone-more");
            let k = crate::chrome::sections().iter().position(|x| x.title == s.title).unwrap();
            h.ctx.data_mut(|d| d.insert_temp(id, k));
            h.frames(3);
            for t in &h.targets {
                assert!((t.rect.left() >= -1.0 && t.rect.right() <= screen.x + 1.0) || t.label.is_empty(), "{screen} {}: {} hangs off", s.title, t.name());
            }
            let back = h.targets.iter().find(|t| t.label == "Back").unwrap_or_else(|| panic!("{screen}: no Back in {}", s.title)).rect.center();
            h.click(back);
            h.frames(2);
            assert!(!h.targets.iter().any(|t| t.label == "Back"));
        }
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("phone-more"), "shadow".to_string()));
        h.frames(3);
        assert!(h.texts.iter().any(|t| t.0.contains("Drop Shadow")), "{screen}");
        h.reset(None);
        // Turning the phone fits the page to its new shape, and back.
        let zoom = h.shell.app.zoom;
        h.screen = vec2(screen.y, screen.x);
        h.frames(4);
        assert!((h.shell.app.zoom - zoom).abs() > 0.01, "{screen}: turned");
        h.screen = screen;
        h.frames(4);
        assert!((h.shell.app.zoom - zoom).abs() < 0.001, "{screen}: turned back");
        // Back to a big window, back to the usual layout.
        h.screen = SCREEN;
        touch(false);
        h.frames(2);
        assert!(!h.shell.app.phone);
    }
}

/// What a browser sends: every finger as a touch, the first as a mouse too.
fn touch(h: &mut Harness, phase: egui::TouchPhase, fingers: &[(u64, Pos2)]) {
    let mut ev = Vec::new();
    if let Some((_, p)) = fingers.iter().find(|f| f.0 == 0) {
        ev.push(match phase {
            egui::TouchPhase::Move => Event::PointerMoved(*p),
            _ => Event::PointerButton { pos: *p, button: PointerButton::Primary, pressed: phase == egui::TouchPhase::Start, modifiers: Modifiers::NONE },
        });
        if phase == egui::TouchPhase::End {
            ev.push(Event::PointerGone);
        }
    }
    ev.extend(fingers.iter().map(|(id, pos)| Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(*id), phase, pos: *pos, force: None }));
    h.frame(ev);
}

/// In the Photo Editor, one finger touches up; two zoom, and leave no mark.
#[test]
#[ignore]
fn sweep_phone_photo() {
    use egui::TouchPhase::{End, Move, Start};
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    h.screen = vec2(390.0, 844.0);
    h.reset(None);
    let ctx = h.ctx.clone();
    h.shell.app.add_picture_bytes("Test photo", crate::sample::test_photo(), "", &ctx);
    h.shell.app.toast = None;
    h.shell.app.run(Act::Photo(6), &ctx);
    h.frames(6);
    let photo = |h: &Harness| h.shell.app.dialogs.iter().find_map(|d| if let Dialog::Photo(p) = d { Some((p.adjust.touchups.len(), p.zoom())) } else { None }).expect("the Photo Editor");
    let (a, b) = (pos2(150.0, 320.0), pos2(230.0, 320.0));
    touch(&mut h, Start, &[(0, a)]);
    touch(&mut h, Move, &[(0, a + vec2(4.0, 0.0))]);
    touch(&mut h, Start, &[(1, b)]);
    for k in 1..=10 {
        let d = vec2(6.0 * k as f32, 0.0);
        touch(&mut h, Move, &[(0, a - d), (1, b + d)]);
    }
    touch(&mut h, End, &[(1, b + vec2(60.0, 0.0))]);
    touch(&mut h, Move, &[(0, a)]);
    touch(&mut h, End, &[(0, a)]);
    h.frames(4);
    let (marks, zoom) = photo(&h);
    assert_eq!(marks, 0, "pinching shouldn't paint");
    assert!(zoom > 1.5, "pinching should zoom in, not {zoom}");
    touch(&mut h, Start, &[(0, a)]);
    for k in 1..=8 {
        touch(&mut h, Move, &[(0, a + vec2(5.0 * k as f32, 0.0))]);
    }
    touch(&mut h, End, &[(0, a + vec2(40.0, 0.0))]);
    h.frames(4);
    assert_eq!(photo(&h).0, 1, "one finger paints one touch-up");
}

/// In a narrow window the text bar's last buttons move under "...", and
/// every one of them can still be reached.
#[test]
#[ignore]
fn sweep_narrow_text_bar() {
    let _lock = sandbox();
    let names = ["Bold (Ctrl+B)", "Align left", "Center", "Align right", "Full justify", "Top", "Middle", "Bottom", "Make the words fill the box or shape"];
    let mut folded = Vec::new();
    for width in [720.0, 800.0, 900.0, 960.0, 1024.0, 1100.0, 1280.0, 1500.0] {
        let mut h = Harness::new(Look::Light, Accent::Teal, false);
        h.screen = vec2(width, 700.0);
        let words = one_of_each(&h.shell.app).into_iter().find(|k| k.0 == "Text").expect("a text box").1;
        h.reset(Some(words));
        h.frames(4);
        let more = h.targets.iter().find(|t| t.label == "More for text").map(|t| t.rect);
        if let Some(r) = more {
            assert!(r.right() <= width, "{width}: the button itself runs off at {}", r.right());
            folded.push(width);
            h.click(r.center());
            h.frames(4);
        }
        for name in names {
            let t = h.targets.iter().find(|t| t.label == name).unwrap_or_else(|| panic!("{width}: no \"{name}\""));
            assert!(t.rect.left() >= 0.0 && t.rect.right() <= width, "{width}: \"{name}\" runs off: {:?}", t.rect);
        }
        let at = h.targets.iter().find(|t| t.label == "Align right").unwrap().rect.center();
        h.click(at);
        h.frames(3);
        assert_eq!(h.shell.app.shown_look().map(|l| l.align), Some(crate::model::Align::Right), "{width}: Align right works");
    }
    println!("folded at {folded:?}");
    assert!(folded.contains(&720.0) && !folded.contains(&1500.0));
}

/// However many projects are open, the tabs and the saved note keep clear of
/// each other; a phone lists the projects under the name.
#[test]
#[ignore]
fn sweep_many_tabs() {
    let _lock = sandbox();
    let mut wrong = BTreeSet::new();
    for modern in [false, true] {
        for width in [720.0, 960.0, 1280.0] {
            let mut h = Harness::new(Look::Light, Accent::Teal, modern);
            h.screen = vec2(width, 800.0);
            h.reset(None);
            for n in 2..=12 {
                let doc = h.shell.app.doc.clone();
                h.shell.app.open_tab(doc, Some(format!("/x/{}.printcraft", if n % 2 == 0 { "Family reunion and birthday party 2027" } else { "Card" }).into()), n % 3 == 0);
                h.shell.app.toast = None;
                h.frames(3);
                let plus = h.texts.iter().filter(|t| ["All changes", "Not saved yet", "Card", "• Card", "Family", "• Family", "Untitled"].iter().any(|w| t.0.starts_with(w)) || t.0.ends_with(" more")).collect::<Vec<_>>();
                // the row the open tab's name is in
                let row = h.targets.iter().filter(|t| t.rect.height() == 34.0 && (t.label.contains("Card") || t.label.contains("Family"))).map(|t| t.rect.center().y).next().expect("a tab");
                let line: Vec<_> = plus.into_iter().filter(|t| t.1.y_range().contains(row)).collect();
                for (i, a) in line.iter().enumerate() {
                    if a.1.right() > width {
                        wrong.insert(format!("{width}, {n} tabs, modern {modern}: {} runs off", a.0));
                    }
                    for b in &line[i + 1..] {
                        if a.1.intersects(b.1) {
                            wrong.insert(format!("{width}, {n} tabs, modern {modern}: \"{}\" and \"{}\"", a.0, b.0));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    h.screen = vec2(390.0, 844.0);
    h.reset(None);
    let doc = h.shell.app.doc.clone();
    h.shell.app.open_tab(doc, Some("/x/Card.printcraft".into()), false);
    h.frames(3);
    assert_eq!(h.shell.app.active, 1);
    let press = |h: &mut Harness, name: &str| {
        let at = h.targets.iter().find(|t| t.label == name).unwrap_or_else(|| panic!("no {name}")).rect.center();
        h.click(at);
        h.frames(3);
    };
    press(&mut h, "Card: project menu");
    press(&mut h, "Untitled 1");
    assert_eq!(h.shell.app.active, 0, "tapping a project goes to it");
    press(&mut h, "Untitled 1: project menu");
    press(&mut h, "Close Card");
    assert_eq!(h.shell.app.tabs.len(), 1);
}

/// The Touch layout on a computer: chosen in Settings, worked with a mouse,
/// and back to Classic.
#[test]
#[ignore]
fn sweep_touch_on_a_computer() {
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    let ctx = h.ctx.clone();
    let choose = |h: &mut Harness, word: &str| {
        h.shell.app.settings_section = 0;
        h.shell.app.run(Act::Settings, &ctx);
        h.frames(4);
        // It can be further down the list: scroll until it shows.
        h.frame(vec![Event::PointerMoved(h.screen.to_pos2() * 0.5)]);
        for _ in 0..12 {
            if h.texts.iter().any(|t| t.0.starts_with(word) && t.1.height() > 14.0) {
                break;
            }
            h.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -60.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE }]);
            h.frames(8);
        }
        let at = h.targets.iter().find(|t| t.label.starts_with(word)).unwrap_or_else(|| panic!("no {word}")).rect;
        h.click(at.left_center() + vec2(12.0, 0.0));
        h.shell.app.dialogs.clear();
        h.frames(4);
    };
    choose(&mut h, "Touch:");
    assert!(h.shell.app.phone && h.shell.app.settings.touch);
    assert!(h.targets.iter().any(|t| t.label == "Add"), "the touch layout's buttons");
    // A right-click opens the ring.
    h.shell.app.selected.clear();
    let at = h.screen.to_pos2() * 0.5;
    h.frame(vec![Event::PointerMoved(at)]);
    for pressed in [true, false] {
        h.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE }]);
    }
    h.frames(2);
    assert!(h.shell.app.ring.is_some(), "a right-click opens the ring");
    h.shell.app.ring = None;
    choose(&mut h, "Classic:");
    assert!(!h.shell.app.phone && !h.shell.app.settings.touch);
}

/// Rulers in the touch layout: off at first; then a tap on one adds a
/// guideline, a finger slides it (onto the page too), and its × removes it.
#[test]
#[ignore]
fn sweep_touch_rulers() {
    use egui::TouchPhase::{End, Move, Start};
    let _lock = sandbox();
    for screen in [vec2(390.0, 844.0), vec2(844.0, 390.0), vec2(1280.0, 800.0)] {
        let mut h = Harness::new(Look::Light, Accent::Teal, false);
        crate::phone::TOUCH.store(true, std::sync::atomic::Ordering::Relaxed);
        h.shell.app.settings.touch_rulers = false;
        h.screen = screen;
        h.reset(None);
        let ctx = h.ctx.clone();
        let zoom = h.shell.app.zoom;
        h.shell.app.run(Act::ToggleRulers, &ctx);
        h.shell.app.page_mut().guides.clear(); // the sample has two
        h.shell.app.toast = None;
        h.frames(4);
        assert!(h.shell.app.zoom < zoom, "{screen}: the page makes room for them");
        h.shell.app.undo.clear();
        let guides = |h: &Harness| h.shell.app.page().guides.iter().map(|g| (g.vertical, g.at)).collect::<Vec<_>>();
        // The rulers are just below the top bar.
        let (_, page, _, _): (f32, Pos2, usize, usize) = h.ctx.data(|d| d.get_temp(egui::Id::new("canvas-memo"))).unwrap();
        let bar = if screen.x > screen.y { 46.0 } else { 52.0 };
        let on = pos2(page.x + 90.0, bar + 18.0);
        let tap = |h: &mut Harness, p: Pos2| {
            touch(h, Start, &[(0, p)]);
            touch(h, End, &[(0, p)]);
            h.frames(3);
        };
        tap(&mut h, on);
        assert_eq!(guides(&h).len(), 1, "{screen}: a tap adds one");
        let (vertical, at) = guides(&h)[0];
        assert!(vertical);
        // A finger lands near it, slides, and strays onto the page.
        touch(&mut h, Start, &[(0, on + vec2(14.0, 0.0))]);
        for k in 1..=10 {
            touch(&mut h, Move, &[(0, on + vec2(14.0 + 6.0 * k as f32, 12.0 * k as f32))]);
        }
        touch(&mut h, End, &[(0, on + vec2(74.0, 120.0))]);
        h.frames(3);
        assert_eq!(guides(&h).len(), 1, "{screen}: pulled onto the page it stays");
        assert!(guides(&h)[0].1 > at + 0.3, "{screen}: it moved");
        assert_eq!(h.shell.app.undo.len(), 2, "{screen}: adding and moving are a step each");
        let x = h.targets.iter().find(|t| t.label == "Remove this guideline").unwrap_or_else(|| panic!("{screen}: no x")).rect;
        assert!(x.width() >= 32.0 && Rect::from_min_size(Pos2::ZERO, screen).contains_rect(x));
        tap(&mut h, x.center());
        assert!(guides(&h).is_empty(), "{screen}: the x removes it");
    }
}

/// On a phone the border goes on the page as it's chosen: one border, changed
/// by each tap, with an undo step for each.
#[test]
#[ignore]
fn sweep_phone_borders() {
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    h.screen = vec2(390.0, 844.0);
    let ctx = h.ctx.clone();
    h.reset(None);
    let borders = |h: &Harness| h.shell.app.page().items.iter().filter_map(|i| if let Content::Border { style } = i.content { Some(style) } else { None }).collect::<Vec<_>>();
    let press = |h: &mut Harness, name: &str| {
        let at = h.targets.iter().find(|t| t.label == name).unwrap_or_else(|| panic!("no {name}")).rect.center();
        h.click(at);
        h.frames(2);
    };
    h.shell.app.page_mut().items.retain(|i| !matches!(i.content, Content::Border { .. }));
    h.shell.app.undo.clear();
    h.shell.app.run(Act::Borders, &ctx);
    h.frames(6);
    assert!(borders(&h).is_empty(), "only opening it adds nothing");
    press(&mut h, crate::raster::BORDER_NAMES[1]);
    assert_eq!(borders(&h), [1]);
    press(&mut h, crate::raster::BORDER_NAMES[2]);
    assert_eq!(borders(&h), [2]);
    assert_eq!(h.shell.app.undo.len(), 2);
    assert!(crate::phone::covered(&ctx).is_some_and(|r| r.top() > 300.0), "the page shows above it");
    // Opened again, it changes the border the page has.
    h.shell.app.dialogs.clear();
    h.frames(2);
    h.shell.app.run(Act::Borders, &ctx);
    h.frames(6);
    press(&mut h, crate::raster::BORDER_NAMES[0]);
    assert_eq!(borders(&h), [0]);
    press(&mut h, "Color & Size");
    press(&mut h, "Remove Border");
    assert!(borders(&h).is_empty());
    press(&mut h, "Done");
    assert!(h.shell.app.dialogs.is_empty());
}

/// The Gradient window changes the page as it goes, in one undo step.
#[test]
#[ignore]
fn sweep_gradient_window() {
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    let ctx = h.ctx.clone();
    let shape = one_of_each(&h.shell.app).into_iter().find(|k| k.0 == "Shape").unwrap().1;
    for (act, select) in [(Act::Gradient, vec![shape]), (Act::PageGradient, vec![])] {
        h.reset(select.first().copied());
        h.shell.app.undo.clear();
        let before = h.shell.app.doc.clone();
        h.shell.app.run(act, &ctx);
        h.frames(3);
        for name in ["Sunset", "Round", "Rose", "Mesh (4 corners)", "Done"] {
            let t = h.targets.iter().find(|t| t.label == name).unwrap_or_else(|| panic!("no {name}")).rect.center();
            h.click(t);
        }
        let app = &h.shell.app;
        let g = if select.is_empty() { app.page().blend.clone() } else { app.item(shape).unwrap().blend.clone() }.expect("a gradient");
        assert_eq!((g.style, g.stops.len()), (crate::gradient::Style::Corners, 4));
        assert!(app.dialogs.is_empty());
        assert_eq!(app.undo.len(), 1);
        assert!(app.undo[0] == before);
    }
}

/// Paragraph settings the way a person uses them: the whole box, then only
/// some highlighted words, typing a number, and undo.
#[test]
#[ignore]
fn sweep_paragraphs() {
    let _lock = sandbox();
    for modern in [false, true] {
        let mut h = Harness::new(Look::Light, Accent::Teal, modern);
        let ctx = h.ctx.clone();
        let id = one_of_each(&h.shell.app).into_iter().find(|k| k.0 == "Text").unwrap().1;
        h.reset(Some(id));
        h.shell.app.undo.clear();
        let before = h.shell.app.doc.clone();
        let text = h.shell.app.item(id).unwrap().words(None).unwrap().0.clone();
        let press = |h: &mut Harness, name: &str| {
            let t = h.targets.iter().find(|t| t.label == name).unwrap_or_else(|| panic!("no \"{name}\" in {:?}", h.targets.iter().map(|t| &t.label).collect::<Vec<_>>())).rect.center();
            h.click(t);
        };
        let paras = |h: &Harness| (0..3).map(|k| h.shell.app.item(id).unwrap().look().unwrap().para(k)).collect::<Vec<_>>();
        let spacing = |h: &Harness| paras(h).iter().map(|p| p.line).collect::<Vec<_>>();
        // from the text bar
        press(&mut h, "Line spacing and paragraph settings");
        press(&mut h, "1.15");
        assert_eq!(spacing(&h), [1.15; 3]);
        // the window, for everything in the box
        press(&mut h, "Line spacing and paragraph settings");
        press(&mut h, "Paragraph Settings...");
        assert_eq!(h.open_count(), 1);
        press(&mut h, "1.35");
        assert_eq!(spacing(&h), [1.35; 3]);
        press(&mut h, "Line spacing: More");
        assert_eq!(spacing(&h), [1.4; 3]);
        press(&mut h, "Space after: More");
        press(&mut h, "Hanging");
        let p = paras(&h)[2];
        assert_eq!((p.line, p.after, p.first), (1.4, 1.0, -0.25));
        assert_eq!(h.shell.app.undo.len(), 2, "one step for the bar, one for the window");
        // now typing in the box, with the middle paragraph highlighted
        h.shell.app.editing = Some((id, text.clone()));
        h.frames(3);
        let edit = egui::Id::new(("table-cell", id, None::<usize>));
        let at = text.find('\n').unwrap() + 2;
        let mut st = egui::text_edit::TextEditState::load(&ctx, edit).unwrap();
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(at), egui::text::CCursor::new(at + 3))));
        st.store(&ctx, edit);
        h.frames(3);
        assert_eq!(h.shell.app.edit_sel, Some((at, at + 3)));
        press(&mut h, "2.00");
        assert_eq!(spacing(&h), [1.4, 2.0, 1.4]);
        assert_eq!(h.shell.app.edit_sel, Some((at, at + 3)), "still highlighted");
        // any number can be typed, with a comma too
        for (typed, line) in [("1.27", 1.27), ("1,8", 1.8), ("99", 5.0)] {
            press(&mut h, "Line spacing");
            h.frame(vec![Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]);
            for c in typed.chars() {
                h.frame(vec![Event::Text(c.to_string())]);
                h.frame(vec![]);
            }
            h.frame(vec![Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
            h.frames(3);
            assert_eq!(spacing(&h), [1.4, line, 1.4], "typing {typed}");
        }
        assert_eq!(h.shell.app.item(id).unwrap().words(None).unwrap().0, &text, "the number didn't go in the text");
        press(&mut h, "Done");
        h.shell.app.commit_edit();
        assert_eq!(h.open_count(), 0);
        while !h.shell.app.undo.is_empty() {
            h.shell.app.run(Act::Undo, &ctx);
        }
        assert!(h.shell.app.doc == before);
        // the bar floating over a text box in the Classic layout
        if !modern {
            h.reset(Some(id));
            assert!(!h.targets.iter().any(|t| t.label == "Duplicate" && t.rect.top() > 150.0), "Paragraph takes Duplicate's place");
            press(&mut h, "Paragraph");
            assert_eq!(h.open_count(), 1);
            press(&mut h, "1.50");
            assert_eq!(spacing(&h), [1.5; 3]);
        }
        // not for headlines
        let title = one_of_each(&h.shell.app).into_iter().find(|k| k.0 == "Headline").unwrap().1;
        h.reset(Some(title));
        assert!(!h.shell.app.enabled(&Act::Paragraph));
    }
}

/// Words being typed sit where they'll be drawn, whatever their paragraphs.
#[test]
#[ignore]
fn sweep_typing_matches_paragraphs() {
    use crate::model::Align;
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    let id = one_of_each(&h.shell.app).into_iter().find(|k| k.0 == "Text").unwrap().1;
    let text = "First words\n\nSecond part that is long enough to wrap onto more lines than only one, at any size\nLast";
    for align in [Align::Left, Align::Center, Align::Right] {
        let tops = |h: &mut Harness, line: f32, before: f32| {
            h.reset(Some(id));
            if let Some(crate::model::Item { content: Content::Text { text: t, look, .. }, .. }) = h.shell.app.item_mut(id) {
                *t = text.into();
                look.align = align;
                look.set_paras(vec![crate::paragraph::Para { line, before, left: 0.3, first: -0.2, ..Default::default() }]);
            }
            h.shell.app.editing = Some((id, text.into()));
            h.frames(4);
            h.texts.iter().filter(|t| text.starts_with(&t.0)).map(|t| t.1).collect::<Vec<_>>()
        };
        let (scale, ..): (f32, Pos2, usize, usize) = h.ctx.data(|d| d.get_temp(egui::Id::new("canvas-memo"))).unwrap();
        let one = tops(&mut h, 1.0, 0.0);
        let two = tops(&mut h, 2.0, 0.0);
        let apart = tops(&mut h, 1.0, 36.0);
        assert!(one.len() >= 4, "{align:?}: {one:?}");
        assert_eq!(one.len(), two.len());
        let last = one.len() - 1;
        let grew = (two[last].top() - two[0].top()) / (one[last].top() - one[0].top());
        assert!((grew - 2.0).abs() < 0.06, "{align:?}: twice as far apart, not {grew}");
        let more = (apart[last].top() - apart[0].top()) - (one[last].top() - one[0].top());
        assert!((more - 1.5 * scale).abs() < 3.0, "{align:?}: three gaps of half an inch, not {}", more / scale);
        for r in one.iter().chain(&two).chain(&apart) {
            assert!(r.width() > 1.0 && r.left() > 0.0);
        }
    }
}

/// Words over other words, or half over a button, among what's new on the
/// screen since `before`.
fn overlaps(h: &Harness, before: &(Vec<Target>, Vec<(String, Rect)>)) -> Vec<String> {
    let texts: Vec<_> = h.texts.iter().filter(|t| !before.1.contains(t)).collect();
    // Buttons whose words show: ones scrolled out of sight still report
    // where they'd be, and don't count. Neither do scroll bars.
    let targets: Vec<_> = h
        .targets
        .iter()
        .filter(|t| !before.0.contains(t) && t.role != accesskit::Role::ScrollBar)
        .filter(|t| texts.iter().any(|x| t.label.contains(x.0.as_str()) && t.rect.expand(2.0).contains_rect(x.1)))
        .collect();
    let mut out = Vec::new();
    for (i, a) in texts.iter().enumerate() {
        for b in &texts[i + 1..] {
            let o = a.1.intersect(b.1);
            if o.is_positive() && o.width() > 2.0 && o.height() > 4.0 {
                out.push(format!("words \"{}\" and \"{}\" overlap", a.0, b.0));
            }
        }
        for t in &targets {
            let o = a.1.intersect(t.rect);
            if o.is_positive() && o.width() > 2.0 && o.height() > 4.0 && !t.rect.expand(2.0).contains_rect(a.1) && !a.1.contains_rect(t.rect) {
                out.push(format!("words \"{}\" run over {}", a.0, t.name()));
            }
        }
    }
    for (i, a) in targets.iter().enumerate() {
        for b in &targets[i + 1..] {
            let o = a.rect.intersect(b.rect);
            if o.is_positive() && o.area() > 6.0 && !a.rect.contains_rect(b.rect) && !b.rect.contains_rect(a.rect) {
                out.push(format!("{} and {} overlap", a.name(), b.name()));
            }
        }
    }
    out
}

/// What a sweep found besides crashes.
#[derive(Default)]
struct Findings {
    crashes: Vec<String>,
    notes: BTreeSet<String>,
    clicks: usize,
}

const CLOSERS: [&str; 6] = ["Cancel", "Close", "Done", "OK", "Not Now", "Later"];

/// Open one thing (`open` runs on a fresh harness), then click each new
/// target in turn from a fresh start.
fn sweep_window(h: &mut Harness, f: &mut Findings, what: &str, select: Option<u64>, open: &dyn Fn(&mut Harness)) {
    h.reset(select);
    let before: Vec<Target> = h.targets.clone();
    if let Err(e) = guarded(|| {
        open(h);
        h.frames(4);
    }) {
        f.crashes.push(format!("{what}: opening it crashed: {e}"));
        return;
    }
    let opened = h.open_count();
    let fresh: Vec<Target> = h.targets.iter().filter(|t| !before.contains(t)).cloned().collect();
    // Layout: buttons on top of each other, or off the screen.
    let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
    for t in &fresh {
        if !screen.expand(1.0).contains_rect(t.rect) {
            f.notes.insert(format!("{what}: {} reaches outside the screen ({:?})", t.name(), t.rect));
        }
    }
    for (i, a) in fresh.iter().enumerate() {
        for b in &fresh[i + 1..] {
            let o = a.rect.intersect(b.rect);
            let nested = a.rect.contains_rect(b.rect) || b.rect.contains_rect(a.rect);
            if o.is_positive() && o.area() > 6.0 && !nested {
                f.notes.insert(format!("{what}: {} and {} overlap", a.name(), b.name()));
            }
        }
    }
    for t in fresh {
        h.reset(select);
        let r = guarded(|| {
            open(h);
            h.frames(3);
            // Find it again: the same label in about the same place.
            let Some(now) = h.targets.iter().find(|n| n.label == t.label && n.role == t.role && n.rect.center().distance(t.rect.center()) < 2.0).cloned() else { return };
            if now.is_text() {
                h.type_text(now.rect.center());
            } else {
                h.click(now.rect.center());
            }
            h.frames(2);
        });
        f.clicks += 1;
        if std::env::var("SWEEP_VERBOSE").is_ok() {
            println!("  {what}: {} -> {} open", t.name(), h.open_count());
        }
        match r {
            Err(e) => f.crashes.push(format!("{what}: clicking {} crashed: {e}", t.name())),
            Ok(()) => {
                if opened > 0 && CLOSERS.contains(&t.label.as_str()) && h.open_count() >= opened {
                    f.notes.insert(format!("{what}: {} didn't close the window", t.name()));
                }
            }
        }
    }
}

fn report(f: &Findings, title: &str) {
    println!("\n== {title}: {} clicks, {} crashes, {} notes", f.clicks, f.crashes.len(), f.notes.len());
    for c in &f.crashes {
        println!("CRASH {c}");
    }
    for n in &f.notes {
        println!("note  {n}");
    }
    let outside: BTreeSet<String> = crate::platform::OUTSIDE.lock().map(|v| v.iter().map(|w| w.split(" at http").next().unwrap_or(w).chars().take(90).collect()).collect()).unwrap_or_default();
    println!("(held back {} kinds of thing that would have left the app)", outside.len());
    for o in outside {
        println!("held  {o}");
    }
}

/// Every tool with each kind of selection, and every button in every
/// window, in the light look.
#[test]
#[ignore]
fn sweep_every_click() {
    let _lock = sandbox();
    let only = std::env::var("SWEEP_ONLY").ok().map(|s| s.to_lowercase());
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    let mut f = Findings::default();
    let kinds = one_of_each(&h.shell.app);
    let started = std::time::Instant::now();
    for (name, act) in every_act() {
        if only.as_ref().is_some_and(|o| !name.to_lowercase().contains(o)) {
            continue;
        }
        // Nothing selected, then each kind of item: a crash anywhere fails,
        // the clicking is done with the first selection that opens a window.
        let mut clicked = false;
        for (kind, sel) in std::iter::once(("nothing".to_string(), None)).chain(kinds.iter().map(|(k, id)| (k.clone(), Some(*id)))) {
            let what = format!("{name} (with {kind} selected)");
            h.reset(sel);
            let a = act.clone();
            let r = guarded(|| {
                h.shell.app.run(a, &h.ctx.clone());
                h.frames(4);
            });
            if let Err(e) = r {
                f.crashes.push(format!("{what}: {e}"));
                h = Harness::new(Look::Light, Accent::Teal, false);
                continue;
            }
            if !clicked && h.open_count() > 0 {
                clicked = true;
                let a = act.clone();
                sweep_window(&mut h, &mut f, &name, sel, &move |h: &mut Harness| {
                    let ctx = h.ctx.clone();
                    h.shell.app.run(a.clone(), &ctx);
                });
            }
        }
        println!("{name}: done ({:.0} s so far)", started.elapsed().as_secs_f32());
    }
    if only.is_none() {
        let first = kinds.first().map(|k| k.1);
        for (name, make) in other_windows() {
            sweep_window(&mut h, &mut f, name, first, &move |h: &mut Harness| {
                let d = make(&h.shell.app);
                h.shell.app.dialogs.push(d);
            });
        }
        // The main screen itself: every button on it.
        sweep_window(&mut h, &mut f, "Main screen", first, &|_| {});
    }
    report(&f, "Every click");
    assert!(f.crashes.is_empty(), "{} crashes", f.crashes.len());
}

/// Every tool's window opened in both looks with every accent, in both
/// layouts: drawing must never crash whatever the colors.
#[test]
#[ignore]
fn sweep_every_look() {
    let _lock = sandbox();
    let mut f = Findings::default();
    for modern in [false, true] {
        for look in [Look::Light, Look::Dark] {
            for accent in Accent::ALL {
                let mut h = Harness::new(look, accent, modern);
                let first = one_of_each(&h.shell.app).first().map(|k| k.1);
                for (name, act) in every_act() {
                    h.reset(first);
                    if let Err(e) = guarded(|| {
                        let ctx = h.ctx.clone();
                        h.shell.app.run(act, &ctx);
                        h.frames(4);
                    }) {
                        f.crashes.push(format!("{name} ({look:?}, {accent:?}, modern {modern}): {e}"));
                        h = Harness::new(look, accent, modern);
                    }
                    f.clicks += 1;
                }
            }
        }
    }
    report(&f, "Every look");
    assert!(f.crashes.is_empty(), "{} crashes", f.crashes.len());
}

/// Moving by keyboard with a window open: Tab stays inside the window,
/// and a ring shows where the focus is.
#[test]
#[ignore]
fn sweep_tab_stays_in_the_window() {
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    let ctx = h.ctx.clone();
    h.shell.app.run(Act::PageSetup, &ctx);
    h.frames(3);
    let front = h.ctx.memory(|m| m.areas().top_layer_id(egui::Order::Middle)).expect("the Page Setup window");
    for i in 0..6 {
        h.frame(vec![Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        h.frame(vec![Event::Key { key: Key::Tab, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }]);
        let focused = h.ctx.memory(|m| m.focused()).and_then(|id| h.ctx.read_response(id));
        let layer = focused.map(|r| r.layer_id);
        assert_eq!(layer, Some(front), "Tab {} left the window", i + 1);
    }
    assert_eq!(h.ctx.data(|d| d.get_temp::<bool>(egui::Id::new("focus-ring-shown"))), Some(true), "the focus ring should show");
}

/// The bar over the selection: its buttons answer a real mouse click (a
/// press used to hide the bar, swallowing the click), and windows cover it
/// rather than it drawing over them. Both layouts.
#[test]
#[ignore]
fn sweep_selection_bar() {
    let _lock = sandbox();
    for modern in [false, true] {
        let mut h = Harness::new(Look::Light, Accent::Teal, modern);
        let layout = if modern { "Modern" } else { "Classic" };
        // The sample poster with a picture added and chosen.
        let with_picture = |h: &mut Harness| {
            h.reset(None);
            let png = crate::photo::to_png(&image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(40, 30, image::Rgba([200, 90, 60, 255]))));
            let ctx = h.ctx.clone();
            h.shell.app.add_picture_bytes("test.png", png, "", &ctx);
            h.shell.app.toast = None;
            let id = h.shell.app.doc.panels[0].items.last().expect("the picture").id;
            h.shell.app.selected = vec![id];
            h.frames(3);
        };
        let on_bar = |h: &mut Harness, names: &[&str]| -> Target {
            with_picture(h);
            let bar = h.ctx.memory(|m| m.area_rect(egui::Id::new("selection-bar"))).unwrap_or_else(|| panic!("{layout}: the bar should show"));
            h.targets.iter().find(|t| names.contains(&t.label.as_str()) && bar.contains_rect(t.rect)).cloned().unwrap_or_else(|| panic!("{layout}: no {names:?} on the bar"))
        };
        if !modern {
            let t = on_bar(&mut h, &["Duplicate"]);
            let before = h.shell.app.doc.panels[0].items.len();
            h.click(t.rect.center());
            assert_eq!(h.shell.app.doc.panels[0].items.len(), before + 1, "{layout}: Duplicate on the bar should make a copy");
        }
        for names in [&["More", "•••"][..], &["Effects"][..]] {
            let t = on_bar(&mut h, names);
            h.click(t.rect.center());
            assert!(egui::Popup::is_any_open(&h.ctx), "{layout}: {names:?} on the bar should open its menu");
        }
        // Under windows, above the page.
        with_picture(&mut h);
        let ctx = h.ctx.clone();
        h.shell.app.run(Act::PageSetup, &ctx);
        h.frames(3);
        let order: Vec<egui::LayerId> = h.ctx.memory(|m| m.layer_ids().collect());
        let at = |l: egui::LayerId| order.iter().position(|x| *x == l);
        let bar = at(egui::LayerId::new(egui::Order::Background, egui::Id::new("selection-bar"))).expect("the bar's layer");
        let window = h.ctx.memory(|m| m.areas().top_layer_id(egui::Order::Middle)).and_then(at).expect("the Page Setup window");
        assert!(bar > at(egui::LayerId::background()).unwrap(), "{layout}: the bar should be above the page");
        assert!(bar < window, "{layout}: windows should cover the bar");
    }
}

/// Touch Up and zoom in the Photo Editor, with the mouse: a drag on the
/// photo paints one touch-up (and the right button doesn't paint), Ctrl +
/// scroll zooms in, and a right-button drag moves around.
#[test]
#[ignore]
fn sweep_touch_up_and_zoom() {
    let _lock = sandbox();
    let mut h = Harness::new(Look::Light, Accent::Teal, false);
    let ctx = h.ctx.clone();
    h.shell.app.add_picture_bytes("Test photo", crate::sample::test_photo(), "", &ctx);
    h.shell.app.toast = None;
    h.shell.app.run(Act::Photo(6), &ctx);
    h.frames(4);
    let photo = |h: &Harness| -> (usize, f32, Vec<(f32, f32)>) {
        let p = h.shell.app.dialogs.iter().find_map(|d| if let Dialog::Photo(p) = d { Some(p) } else { None }).expect("the Photo Editor");
        (p.adjust.touchups.len(), p.zoom(), p.adjust.touchups.last().map(|t| t.pts.clone()).unwrap_or_default())
    };
    let window = h.ctx.memory(|m| m.areas().top_layer_id(egui::Order::Middle).and_then(|l| m.area_rect(l.id))).expect("the Photo Editor window");
    // On the photo: left of the side panel, halfway down.
    let at = pos2(window.left() + window.width() * 0.33, window.center().y);
    let drag = |h: &mut Harness, button: PointerButton, steps: &[egui::Vec2]| {
        h.frame(vec![Event::PointerMoved(at)]);
        h.frame(vec![Event::PointerButton { pos: at, button, pressed: true, modifiers: Modifiers::NONE }]);
        let mut p = at;
        for d in steps {
            p += *d;
            h.frame(vec![Event::PointerMoved(p)]);
        }
        h.frame(vec![Event::PointerButton { pos: p, button, pressed: false, modifiers: Modifiers::NONE }]);
        h.frames(3);
    };
    let path = [vec2(20.0, 0.0), vec2(20.0, 5.0), vec2(20.0, 5.0), vec2(20.0, 0.0)];
    drag(&mut h, PointerButton::Primary, &path);
    let (n, _, pts) = photo(&h);
    assert_eq!(n, 1, "a drag on the photo should paint one touch-up");
    assert!(pts.len() >= 3, "the touch-up should follow the drag ({} points)", pts.len());
    assert!(pts.iter().all(|p| (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1)));
    let current = |h: &Harness| h.shell.app.dialogs.iter().any(|d| matches!(d, Dialog::Photo(p) if p.preview_is_current()));
    assert!(current(&h), "the preview should show the touch-up right away, not only after Apply");

    // Ctrl + scroll zooms in.
    h.frame(vec![Event::PointerMoved(at)]);
    h.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 240.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::CTRL }]);
    h.frames(10);
    let (_, zoom, _) = photo(&h);
    assert!(zoom > 1.2, "Ctrl + scroll should zoom in (zoom {zoom})");

    // A right-button drag moves around, and doesn't paint.
    drag(&mut h, PointerButton::Secondary, &path);
    let (n, _, _) = photo(&h);
    assert_eq!(n, 1, "the right button shouldn't paint");
}

/// Every window, on a big and a small screen: nothing in it overlaps.
/// Quick (no clicking), so run it after any change to a window.
#[test]
#[ignore]
fn sweep_layout() {
    let _lock = sandbox();
    let mut f = Findings::default();
    let mut windows = 0;
    for screen in [SCREEN, vec2(1024.0, 700.0)] {
        let mut h = Harness::new(Look::Light, Accent::Teal, false);
        h.screen = screen;
        let first = one_of_each(&h.shell.app).first().map(|k| k.1);
        type Open = Box<dyn Fn(&mut Harness)>;
        let mut all: Vec<(String, Open)> = Vec::new();
        for (name, act) in every_act() {
            all.push((name, Box::new(move |h| h.shell.app.run(act.clone(), &h.ctx.clone()))));
        }
        for (name, make) in other_windows().into_iter().chain(crowded_windows()) {
            all.push((name.to_string(), Box::new(move |h| {
                let d = make(&h.shell.app);
                h.shell.app.dialogs.push(d);
            })));
        }
        for (name, open) in all {
            h.reset(first);
            open(&mut h);
            h.frames(3);
            if h.open_count() == 0 {
                continue;
            }
            // What's behind the window: the same screen without it.
            let dialogs = std::mem::take(&mut h.shell.app.dialogs);
            h.frames(2);
            let before = (h.targets.clone(), h.texts.clone());
            h.shell.app.dialogs = dialogs;
            h.frames(6);
            windows += 1;
            if std::env::var("SWEEP_VERBOSE").is_ok() {
                println!("{name} ({:.0} wide):", screen.x);
                h.texts.iter().filter(|t| !before.1.contains(t)).for_each(|t| println!("  words {:?} {:?}", t.0, t.1));
                h.targets.iter().filter(|t| !before.0.contains(t)).for_each(|t| println!("  {} {:?}", t.name(), t.rect));
            }
            for o in overlaps(&h, &before) {
                f.notes.insert(format!("{name} ({:.0} wide): {o}", screen.x));
            }
        }
    }
    println!("{windows} windows looked at");
    report(&f, "Layout");
    assert!(f.notes.is_empty(), "{} overlaps", f.notes.len());
}

/// Whatever follows a search box in a row starts after its end.
#[test]
fn search_box_keeps_its_room() {
    let ctx = egui::Context::default();
    theme::apply(&ctx, Look::Light);
    let mut gap = 0.0;
    let mut out = ctx.run_ui(RawInput::default(), |ui| {
        ui.horizontal(|ui| {
            let pill = crate::widgets::search(ui, &mut String::new(), "Find", 200.0).rect;
            gap = ui.cursor().left() - pill.right();
        });
    });
    out.textures_delta.clear();
    assert!(gap >= 0.0, "the next control overlaps the search box by {} points", -gap);
}

/// Shortcuts pressed while typing do what the menus say and nothing else:
/// the text editor has its own Ctrl+U, K, W and H, which delete words.
#[test]
#[ignore]
fn sweep_shortcuts_while_typing() {
    let _lock = sandbox();
    for modern in [false, true] {
        for (key, highlighted) in [(Key::U, true), (Key::U, false), (Key::B, true), (Key::I, true), (Key::K, true), (Key::K, false), (Key::H, false), (Key::W, true), (Key::W, false)] {
            let mut h = Harness::new(Look::Light, Accent::Teal, modern);
            let id = one_of_each(&h.shell.app).into_iter().find(|k| k.0 == "Text").unwrap().1;
            h.reset(Some(id));
            let ctx = h.ctx.clone();
            let text = h.shell.app.item(id).unwrap().words(None).unwrap().0.clone();
            h.shell.app.editing = Some((id, text.clone()));
            h.frames(3);
            let edit = egui::Id::new(("table-cell", id, None::<usize>));
            let from = if highlighted { 2 } else { 6 };
            let mut st = egui::text_edit::TextEditState::load(&ctx, edit).unwrap();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(from), egui::text::CCursor::new(6))));
            st.store(&ctx, edit);
            h.frames(3);
            assert!(ctx.memory(|m| m.has_focus(edit)));
            // what Windows and Linux send for Ctrl
            let ctrl = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
            h.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: ctrl }]);
            let what = format!("Ctrl+{key:?}, highlighted: {highlighted}, modern: {modern}");
            if let Some(it) = h.shell.app.item(id) {
                assert_eq!(it.words(None).unwrap().0, &text, "{what} changed the words");
            }
            if key == Key::U {
                h.frames(2);
                let look = h.shell.app.item(id).unwrap().look().unwrap().clone();
                assert_eq!(look.underline, !highlighted, "{what}: the whole box");
                if highlighted {
                    assert_eq!(h.shell.app.edit_sel, Some((2, 6)), "still highlighted");
                    assert!(h.shell.app.undo.last().is_some_and(|d| *d != h.shell.app.doc), "{what}: the highlighted words");
                }
            }
        }
    }
}
