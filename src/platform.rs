//! The few things that differ between the desktop app and the browser
//! version: choosing and saving files, the clipboard, settings storage,
//! background work, web addresses and downloads from the internet.
//!
//! The desktop side uses native dialogs, files and threads. The browser
//! side uses an upload button, downloads and the browser's local storage;
//! what a browser can't do (printers, folders, content packs, the Google
//! Images window, internet downloads from other sites) reports that it
//! needs the desktop app.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui;

/// True in the browser version.
pub const WEB: bool = cfg!(target_arch = "wasm32");

/// A dry run (screenshots and the automatic test sweep): nothing leaves
/// the app. Web pages, folders and printers aren't opened, file pickers
/// come back empty, settings aren't saved and the clipboard is left alone;
/// what would have happened is noted in `OUTSIDE` instead.
pub static DRY_RUN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// No internet either (the test sweep).
pub static OFFLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// What a dry run would have done, newest last.
pub static OUTSIDE: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn dry_run() -> bool {
    DRY_RUN.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn offline() -> bool {
    OFFLINE.load(std::sync::atomic::Ordering::Relaxed)
}

/// A browser's one-line field can't hold line breaks, so this stands in for
/// them (it's as long as one, so cursors still match).
const LINE: char = '\u{2028}';

/// Text and cursor (in characters) for a browser field, which counts in UTF-16.
#[allow(dead_code)]
fn to_field(text: &str, sel: (usize, usize)) -> (String, u32, u32) {
    let at = |n: usize| text.chars().take(n).map(char::len_utf16).sum::<usize>() as u32;
    (text.replace('\n', &LINE.to_string()), at(sel.0), at(sel.1))
}

/// And back.
#[allow(dead_code)]
fn from_field(field: &str, a: u32, b: u32) -> (String, (usize, usize)) {
    let at = |n: u32| {
        let mut left = n as usize;
        field.chars().take_while(|c| { let fits = left >= c.len_utf16(); left = left.saturating_sub(c.len_utf16()); fits }).count()
    };
    (field.replace(LINE, "\n"), (at(a), at(b)))
}

#[test]
fn keyboard_field_keeps_lines_and_cursor() {
    let text = "Bake 🎂 sale\nSaturday";
    let (field, a, b) = to_field(text, (6, 13));
    assert!(!field.contains('\n') && (a, b) == (7, 14));
    assert_eq!(from_field(&field, a, b), (text.to_string(), (6, 13)));
    assert_eq!(from_field(&field, 0, 99).1, (0, text.chars().count()));
}

/// In a dry run, note `what` and return true (so the caller skips it).
pub fn held_back(what: impl Into<String>) -> bool {
    if dry_run() {
        if let Ok(mut v) = OUTSIDE.lock() {
            v.push(what.into());
        }
        true
    } else {
        false
    }
}

/// Said when something only works in the desktop app.
pub const DESKTOP_ONLY: &str = "This needs the PrintCraft desktop app (it can't be done from a web browser).";

/// What a chosen file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// A design to open in a tab.
    Project,
    /// A picture to put on the page.
    Picture,
    /// A font to add to the font list.
    Font,
    /// Decide by the file's extension (dropped files).
    Any,
}

/// A file the person chose or dropped in.
pub struct Opened {
    pub name: String,
    pub bytes: Vec<u8>,
    /// Where it lives on the computer (desktop only).
    pub path: Option<PathBuf>,
}

impl Opened {
    pub fn extension(&self) -> String {
        std::path::Path::new(&self.name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
    }
    pub fn stem(&self) -> String {
        std::path::Path::new(&self.name).file_stem().and_then(|s| s.to_str()).unwrap_or("Picture").to_string()
    }
}

/// Where a saved file went (each version of PrintCraft uses one kind).
#[allow(dead_code)]
pub enum Saved {
    File(PathBuf),
    Downloaded,
    /// Android is asking where; `take_saved` says how it went.
    Asked,
}

static PICKED: Mutex<Vec<(Want, Opened)>> = Mutex::new(Vec::new());

/// How saving went in the Android app: "saved", "canceled" or "failed", and
/// where the file is.
static SAVED: Mutex<Vec<(String, Option<PathBuf>)>> = Mutex::new(Vec::new());

pub fn take_saved() -> Option<(String, Option<PathBuf>)> {
    let mut all = SAVED.lock().unwrap();
    if all.is_empty() { None } else { Some(all.remove(0)) }
}

/// Android names files by an address (content://...) that says nothing about
/// the file's name. PrintCraft goes by paths, so there a path is made of both:
/// /android/<the address, as hex>/<the name>.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn android_path(address: &str, name: &str) -> Option<PathBuf> {
    let hex: String = address.bytes().map(|b| format!("{b:02x}")).collect();
    (!address.is_empty()).then(|| PathBuf::from(format!("/android/{hex}/{}", name.replace('/', "_"))))
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn android_address(path: &std::path::Path) -> Option<String> {
    let hex = path.to_str()?.strip_prefix("/android/")?.split('/').next()?;
    let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}

#[cfg(test)]
#[test]
fn android_files_keep_their_address_and_name() {
    let at = "content://com.android.externalstorage.documents/document/primary%3ADownload%2FCaf\u{e9}.pcraft";
    let p = android_path(at, "Jo/Sam's Caf\u{e9}.pcraft").unwrap();
    assert_eq!(android_address(&p).as_deref(), Some(at));
    assert_eq!(p.file_stem().unwrap(), "Jo_Sam's Caf\u{e9}");
    assert_eq!(android_path("", "x.pcraft"), None);
    assert_eq!(android_address(std::path::Path::new("/home/x.pcraft")), None);
}

/// Android's Back button: is there something in PrintCraft for it to close,
/// and was it pressed?
pub static CAN_GO_BACK: AtomicBool = AtomicBool::new(false);
static BACK: AtomicBool = AtomicBool::new(false);

pub fn take_back() -> bool {
    BACK.swap(false, Ordering::Relaxed)
}

fn deliver(want: Want, file: Opened) {
    PICKED.lock().unwrap().push((want, file));
}

/// Files chosen since the last call (the browser delivers them a moment
/// after the choice, so the app collects them every frame).
pub fn take_picked() -> Vec<(Want, Opened)> {
    std::mem::take(&mut *PICKED.lock().unwrap())
}

/// Run work in the background: a thread on the desktop. In the browser it
/// runs straight away; the only work sent here there is quick or reports
/// that it needs the desktop app.
pub fn spawn(f: impl FnOnce() + Send + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(f);
    #[cfg(target_arch = "wasm32")]
    f();
}

/// `spawn` for work that waits on the internet or on the browser. On the
/// desktop every step simply waits its turn on the thread.
#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_waiting(work: impl Future<Output = ()> + Send + 'static) {
    std::thread::spawn(move || {
        let mut work = std::pin::pin!(work);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        while work.as_mut().poll(&mut cx).is_pending() {
            std::thread::yield_now();
        }
    });
}
#[cfg(target_arch = "wasm32")]
pub fn spawn_waiting(work: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(work);
}

/// Milliseconds since 1970.
pub fn now_ms() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now() as u64
    }
}

pub use imp::*;

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;
    use std::path::Path;

    fn dirs() -> Option<directories::ProjectDirs> {
        directories::ProjectDirs::from("org", "PrintCraft", "PrintCraft")
    }

    /// PrintCraft's own data folder (fonts, recovery copies, web cookies).
    pub fn data_dir() -> Option<PathBuf> {
        dirs().map(|d| d.data_dir().to_path_buf())
    }

    pub fn home_dir() -> Option<PathBuf> {
        directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf())
    }

    /// The person's Pictures folder.
    pub fn pictures_dir() -> Option<PathBuf> {
        directories::UserDirs::new().and_then(|u| u.picture_dir().map(|p| p.to_path_buf()))
    }

    /// The person's Downloads folder.
    pub fn downloads_dir() -> Option<PathBuf> {
        directories::UserDirs::new().and_then(|u| u.download_dir().map(|p| p.to_path_buf()))
    }

    fn settings_file() -> Option<PathBuf> {
        dirs().map(|d| d.config_dir().join("settings.json"))
    }

    pub fn load_settings() -> Option<Vec<u8>> {
        settings_file().and_then(|f| std::fs::read(f).ok())
    }

    pub fn store_settings(bytes: &[u8]) {
        if held_back("save settings") {
            return;
        }
        if let Some(f) = settings_file() {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, bytes);
        }
    }

    fn opener() -> &'static str {
        if cfg!(target_os = "windows") {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        }
    }

    /// Open a web address in the person's browser.
    pub fn open_url(url: &str) {
        if held_back(format!("open {url}")) {
            return;
        }
        let _ = std::process::Command::new(opener()).arg(url).spawn();
    }

    /// Show a folder (or open a file) with the computer's own program.
    pub fn open_path(path: &Path) {
        if held_back(format!("show {}", path.display())) {
            return;
        }
        let _ = std::process::Command::new(opener()).arg(path).spawn();
    }

    /// Ask for a file to open; it arrives through `take_picked`.
    pub fn pick_file(want: Want, filter: &str, exts: &[&str], _ctx: &egui::Context) {
        if held_back(format!("ask for a file ({filter})")) {
            return;
        }
        let mut d = rfd::FileDialog::new();
        if !exts.is_empty() {
            // Accept upper-case extensions too (older files often use them).
            let mut all: Vec<String> = exts.iter().map(|e| e.to_string()).collect();
            all.extend(exts.iter().map(|e| e.to_uppercase()));
            d = d.add_filter(filter, &all).add_filter("All files", &["*"]);
        }
        if let Some(p) = d.pick_file() {
            match std::fs::read(&p) {
                Ok(bytes) => {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
                    deliver(want, Opened { name, bytes, path: Some(p) });
                }
                Err(e) => eprintln!("couldn't read {}: {e}", p.display()),
            }
        }
    }

    /// Get a file from the internet (one that lets web pages have it, for
    /// the browser version's sake).
    pub async fn fetch(url: &str, agent: &str, seconds: u64) -> Result<Vec<u8>, String> {
        http_get(url, agent, seconds)
    }

    /// Keep an added font for next time.
    pub async fn keep_font(name: &str, bytes: &[u8]) -> Result<(), String> {
        if held_back(format!("keep the font {name}")) {
            return Ok(());
        }
        let dir = crate::fonts::user_font_dir().ok_or("No place to keep fonts.")?;
        std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join(name), bytes)).map_err(|e| e.to_string())
    }

    /// Is this the Android app?
    pub fn in_app() -> bool {
        false
    }

    pub fn keep_copy(_id: u64, _name: &str, _bytes: &[u8]) {}
    pub fn drop_copy(_id: u64) {}
    pub async fn kept_copies() -> Vec<(u64, String, Vec<u8>)> {
        Vec::new()
    }

    /// Fonts kept earlier. Here they're files, found with the computer's own.
    pub async fn kept_fonts() -> Vec<Vec<u8>> {
        Vec::new()
    }

    pub fn pick_folder() -> Option<PathBuf> {
        if held_back("ask for a folder") {
            return None;
        }
        rfd::FileDialog::new().pick_folder()
    }

    /// Ask where to save, then write what `make` produces for the chosen
    /// file's extension. `Ok(None)` when the person canceled.
    pub fn save_file(name: &str, filters: &[(&str, &[&str])], make: impl FnOnce(&str) -> Result<Vec<u8>, String>) -> Result<Option<Saved>, String> {
        if held_back(format!("ask where to save {name}")) {
            return Ok(None);
        }
        let mut d = rfd::FileDialog::new().set_file_name(name);
        for (label, exts) in filters {
            d = d.add_filter(*label, exts);
        }
        let Some(mut path) = d.save_file() else { return Ok(None) };
        if path.extension().is_none()
            && let Some(first) = filters.first().and_then(|f| f.1.first())
        {
            path.set_extension(first);
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let bytes = make(&ext)?;
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(Some(Saved::File(path)))
    }

    /// Write straight to a known file (Save on a design that has a file).
    pub fn write_path(path: &Path, bytes: &[u8]) -> Result<(), String> {
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }

    pub fn clipboard_text() -> Option<String> {
        if dry_run() {
            return None;
        }
        arboard::Clipboard::new().ok()?.get_text().ok()
    }

    /// Files copied in the file manager (Windows File Explorer puts no text
    /// beside them).
    pub fn clipboard_files() -> Vec<PathBuf> {
        if dry_run() {
            return Vec::new();
        }
        arboard::Clipboard::new().ok().and_then(|mut c| c.get().file_list().ok()).unwrap_or_default()
    }

    /// A picture on the clipboard: width, height, RGBA.
    pub fn clipboard_image() -> Option<(u32, u32, Vec<u8>)> {
        if dry_run() {
            return None;
        }
        let img = arboard::Clipboard::new().ok()?.get_image().ok()?;
        Some((img.width as u32, img.height as u32, img.bytes.into_owned()))
    }

    pub fn set_clipboard_text(_ctx: &egui::Context, text: &str) {
        if held_back("copy to the clipboard") {
            return;
        }
        if let Ok(mut cb) = arboard::Clipboard::new() {
            let _ = cb.set_text(text);
        }
    }

    // Only the web version has to help a phone's keyboard along.
    pub fn keyboard_sync(_ctx: &eframe::egui::Context, _key: &str, _text: &str, _sel: (usize, usize)) {}
    pub fn keyboard_take(_key: &str) -> Option<(String, (usize, usize))> {
        None
    }
    pub fn keyboard_stop() {}

    /// Download from the internet (at most 60 MB), with a time limit.
    pub fn http_get(url: &str, agent: &str, seconds: u64) -> Result<Vec<u8>, String> {
        if offline() {
            return Err("offline (test)".into());
        }
        let resp = ureq::get(url).set("User-Agent", agent).timeout(std::time::Duration::from_secs(seconds)).call().map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), 60_000_000), &mut out).map_err(|e| e.to_string())?;
        Ok(out)
    }

    /// The reasons a JSON request can fail.
    pub enum PostError {
        /// The service answered with an error code and maybe a JSON body.
        Status(u16, Option<serde_json::Value>),
        /// The service couldn't be reached.
        Unreachable,
    }

    /// Send JSON and read the JSON answer.
    pub fn http_post_json(url: &str, auth: Option<&str>, body: serde_json::Value, seconds: u64) -> Result<serde_json::Value, PostError> {
        if offline() {
            return Err(PostError::Unreachable);
        }
        let mut req = ureq::post(url).set("Content-Type", "application/json").timeout(std::time::Duration::from_secs(seconds));
        if let Some(a) = auth {
            req = req.set("Authorization", &format!("Bearer {a}"));
        }
        match req.send_json(body) {
            Ok(r) => r.into_json().map_err(|_| PostError::Unreachable),
            Err(ureq::Error::Status(code, r)) => Err(PostError::Status(code, r.into_json::<serde_json::Value>().ok())),
            Err(_) => Err(PostError::Unreachable),
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;
    use std::path::Path;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen::closure::Closure;

    const SETTINGS_KEY: &str = "printcraft.settings";

    fn window() -> Option<web_sys::Window> {
        web_sys::window()
    }

    pub fn data_dir() -> Option<PathBuf> {
        None
    }

    pub fn home_dir() -> Option<PathBuf> {
        None
    }

    pub fn pictures_dir() -> Option<PathBuf> {
        None
    }

    pub fn downloads_dir() -> Option<PathBuf> {
        None
    }

    fn storage() -> Option<web_sys::Storage> {
        window()?.local_storage().ok().flatten()
    }

    /// Settings live in the browser's local storage for this site.
    pub fn load_settings() -> Option<Vec<u8>> {
        storage()?.get_item(SETTINGS_KEY).ok().flatten().map(String::into_bytes)
    }

    pub fn store_settings(bytes: &[u8]) {
        if let (Some(s), Ok(text)) = (storage(), std::str::from_utf8(bytes)) {
            let _ = s.set_item(SETTINGS_KEY, text);
        }
    }

    /// Open a web address in a new browser tab.
    pub fn open_url(url: &str) {
        if let Some(w) = window() {
            let _ = w.open_with_url_and_target(url, "_blank");
        }
    }

    pub fn open_path(_path: &Path) {}

    /// Show the browser's file chooser; the file arrives through
    /// `take_picked` once the browser has read it.
    pub fn pick_file(want: Want, _filter: &str, exts: &[&str], ctx: &egui::Context) {
        let Some(doc) = window().and_then(|w| w.document()) else { return };
        let Ok(input) = doc.create_element("input").map(|e| e.unchecked_into::<web_sys::HtmlInputElement>()) else { return };
        input.set_type("file");
        // Android grays out font files it has no name for, so there every
        // file can be chosen.
        if !exts.is_empty() && !(want == Want::Font && crate::phone::TOUCH.load(std::sync::atomic::Ordering::Relaxed)) {
            let accept: Vec<String> = exts.iter().map(|e| format!(".{e}")).collect();
            input.set_accept(&accept.join(","));
        }
        let ctx = ctx.clone();
        let picked = input.clone();
        let on_change = Closure::<dyn FnMut()>::new(move || {
            let Some(file) = picked.files().and_then(|l| l.get(0)) else { return };
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(bytes) = read_file(&file).await {
                    let name = file.name();
                    let path = android_path(&pc_chosen(), &name);
                    deliver(want, Opened { name, bytes, path });
                    ctx.request_repaint();
                }
            });
        });
        input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
        on_change.forget();
        input.click();
    }

    async fn read_file(file: &web_sys::File) -> Option<Vec<u8>> {
        let buf = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await.ok()?;
        Some(js_sys::Uint8Array::new(&buf).to_vec())
    }

    /// Pictures pasted with Ctrl+V (for example after Copy Image on another
    /// site) arrive like chosen files. Text pastes are left to egui.
    pub fn listen_for_pasted_pictures(ctx: &egui::Context) {
        let Some(doc) = window().and_then(|w| w.document()) else { return };
        let ctx = ctx.clone();
        let on_paste = Closure::<dyn FnMut(web_sys::ClipboardEvent)>::new(move |e: web_sys::ClipboardEvent| {
            let Some(files) = e.clipboard_data().and_then(|d| d.files()) else { return };
            let mut took = false;
            for i in 0..files.length() {
                let Some(file) = files.get(i) else { continue };
                if !file.type_().starts_with("image/") {
                    continue;
                }
                took = true;
                let ctx = ctx.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Some(bytes) = read_file(&file).await {
                        let name = if file.name().is_empty() || file.name() == "image.png" { "Pasted picture.png".to_string() } else { file.name() };
                        deliver(Want::Picture, Opened { name, bytes, path: None });
                        ctx.request_repaint();
                    }
                });
            }
            if took {
                e.prevent_default();
                e.stop_propagation();
            }
        });
        let _ = doc.add_event_listener_with_callback_and_bool("paste", on_paste.as_ref().unchecked_ref(), true);
        on_paste.forget();
    }

    /// Files dropped on the page: read them, then hand them over.
    pub fn take_dropped(files: Vec<egui::DroppedFileHandle>, ctx: &egui::Context) {
        for f in files {
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let name = f.path().file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
                if let Ok(bytes) = f.bytes_async().await {
                    deliver(Want::Any, Opened { name, bytes, path: None });
                    ctx.request_repaint();
                }
            });
        }
    }

    pub fn pick_folder() -> Option<PathBuf> {
        None
    }

    /// Browsers can't ask where to save: the file is downloaded under its
    /// suggested name.
    pub fn save_file(name: &str, _filters: &[(&str, &[&str])], make: impl FnOnce(&str) -> Result<Vec<u8>, String>) -> Result<Option<Saved>, String> {
        let ext = Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let bytes = make(&ext)?;
        if in_app() {
            return if pc_save(name, js_sys::Uint8Array::from(&bytes[..])) { Ok(Some(Saved::Asked)) } else { Err(NO_ROOM.into()) };
        }
        download(name, &bytes)?;
        Ok(Some(Saved::Downloaded))
    }

    pub fn write_path(path: &Path, bytes: &[u8]) -> Result<(), String> {
        if let Some(at) = android_address(path) {
            return if pc_save_to(&at, js_sys::Uint8Array::from(bytes)) { Ok(()) } else { Err(NO_ROOM.into()) };
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("My Project.pcraft");
        download(name, bytes)
    }

    fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
        let fail = |_| "The browser didn't allow the download.".to_string();
        let doc = window().and_then(|w| w.document()).ok_or("No page to download from.")?;
        let parts = js_sys::Array::new();
        parts.push(&js_sys::Uint8Array::from(bytes));
        let opts = web_sys::BlobPropertyBag::new();
        opts.set_type("application/octet-stream");
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts).map_err(fail)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(fail)?;
        let a = doc.create_element("a").map_err(fail)?.unchecked_into::<web_sys::HtmlAnchorElement>();
        a.set_href(&url);
        a.set_download(name);
        a.click();
        let _ = web_sys::Url::revoke_object_url(&url);
        Ok(())
    }

    /// The browser only hands over clipboard contents with a paste
    /// (Ctrl+V), which egui handles for text boxes.
    pub fn clipboard_text() -> Option<String> {
        None
    }

    pub fn clipboard_files() -> Vec<PathBuf> {
        Vec::new()
    }

    pub fn clipboard_image() -> Option<(u32, u32, Vec<u8>)> {
        None
    }

    pub fn set_clipboard_text(ctx: &egui::Context, text: &str) {
        ctx.copy_text(text.to_string());
    }

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        // web/index.html
        #[wasm_bindgen(js_namespace = window, js_name = pcSync)]
        fn pc_sync(key: &str, text: &str, a: u32, b: u32);
        #[wasm_bindgen(js_namespace = window, js_name = pcTake)]
        fn pc_take(key: &str) -> JsValue;
        #[wasm_bindgen(js_namespace = window, js_name = pcStop)]
        fn pc_stop();
    }

    /// Show the phone's keyboard the text being typed and its cursor (counted
    /// in characters). `key` tells one text box from another.
    pub fn keyboard_sync(ctx: &eframe::egui::Context, key: &str, text: &str, sel: (usize, usize)) {
        thread_local!(static WAKE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
        if !WAKE.replace(true) {
            let ctx = ctx.clone();
            let wake = Closure::<dyn Fn()>::new(move || ctx.request_repaint());
            if let Some(w) = web_sys::window() {
                let _ = js_sys::Reflect::set(&w, &"pcWake".into(), wake.as_ref());
            }
            wake.forget();
        }
        let (field, a, b) = super::to_field(text, sel);
        pc_sync(key, &field, a, b);
    }

    /// The text and cursor, if the keyboard changed them.
    pub fn keyboard_take(key: &str) -> Option<(String, (usize, usize))> {
        let v = pc_take(key);
        if v.is_undefined() {
            return None;
        }
        let v = js_sys::Array::from(&v);
        Some(super::from_field(&v.get(0).as_string()?, v.get(1).as_f64()? as u32, v.get(2).as_f64()? as u32))
    }

    pub fn keyboard_stop() {
        pc_stop();
    }

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        // web/index.html
        #[wasm_bindgen(js_namespace = window, js_name = pcFetch, catch)]
        async fn pc_fetch(url: &str, seconds: f64) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_namespace = window, js_name = pcKeepFont, catch)]
        async fn pc_keep_font(name: &str, bytes: js_sys::Uint8Array) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_namespace = window, js_name = pcKeptFonts, catch)]
        async fn pc_kept_fonts() -> Result<JsValue, JsValue>;
    }

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        // web/index.html, for the Android app
        #[wasm_bindgen(js_namespace = window, js_name = pcInApp)]
        fn pc_in_app() -> bool;
        #[wasm_bindgen(js_namespace = window, js_name = pcSave)]
        fn pc_save(name: &str, bytes: js_sys::Uint8Array) -> bool;
        #[wasm_bindgen(js_namespace = window, js_name = pcSaveTo)]
        fn pc_save_to(address: &str, bytes: js_sys::Uint8Array) -> bool;
        #[wasm_bindgen(js_namespace = window, js_name = pcChosen)]
        fn pc_chosen() -> String;
        #[wasm_bindgen(js_namespace = window, js_name = pcPrint)]
        fn pc_print(name: &str, bytes: js_sys::Uint8Array, wide: bool) -> bool;
        #[wasm_bindgen(js_namespace = window, js_name = pcReady)]
        fn pc_ready();
        #[wasm_bindgen(js_namespace = window, js_name = pcKeepCopy, catch)]
        async fn pc_keep_copy(id: &str, name: &str, bytes: js_sys::Uint8Array) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_namespace = window, js_name = pcDropCopy, catch)]
        async fn pc_drop_copy(id: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_namespace = window, js_name = pcKeptCopies, catch)]
        async fn pc_kept_copies() -> Result<JsValue, JsValue>;
    }

    const NO_ROOM: &str = "Android couldn't take the file. There may not be enough room on this device.";

    /// Is this the Android app? (It's the browser version in a window of its
    /// own; see android/.)
    pub fn in_app() -> bool {
        thread_local!(static APP: bool = pc_in_app());
        APP.with(|a| *a)
    }

    /// Show Android's print window.
    pub fn print_pdf(name: &str, bytes: &[u8], wide: bool) -> Result<(), String> {
        if pc_print(name, js_sys::Uint8Array::from(bytes), wide) { Ok(()) } else { Err(NO_ROOM.into()) }
    }

    /// Listen for what the Android app has to say, and tell it we're up.
    pub fn listen_to_app(ctx: &egui::Context) {
        let Some(w) = window().filter(|_| in_app()) else { return };
        let c = ctx.clone();
        let open = Closure::<dyn Fn(String, js_sys::Uint8Array, String)>::new(move |name: String, bytes: js_sys::Uint8Array, at: String| {
            let path = android_path(&at, &name);
            deliver(Want::Any, Opened { name, bytes: bytes.to_vec(), path });
            c.request_repaint();
        });
        let c = ctx.clone();
        let saved = Closure::<dyn Fn(String, String, String)>::new(move |how: String, at: String, name: String| {
            SAVED.lock().unwrap().push((how, android_path(&at, &name)));
            c.request_repaint();
        });
        let c = ctx.clone();
        let back = Closure::<dyn Fn() -> bool>::new(move || {
            let can = CAN_GO_BACK.load(Ordering::Relaxed);
            BACK.store(can, Ordering::Relaxed);
            c.request_repaint();
            can
        });
        let _ = js_sys::Reflect::set(&w, &"pcOpen".into(), open.as_ref());
        let _ = js_sys::Reflect::set(&w, &"pcSaved".into(), saved.as_ref());
        let _ = js_sys::Reflect::set(&w, &"pcBack".into(), back.as_ref());
        open.forget();
        saved.forget();
        back.forget();
        pc_ready();
    }

    /// Safety copies (recovery.rs), kept in the Android app. Not in a
    /// browser, where another tab may still have the design open.
    pub fn keep_copy(id: u64, name: &str, bytes: &[u8]) {
        if in_app() {
            let (id, name, bytes) = (id.to_string(), name.to_string(), js_sys::Uint8Array::from(bytes));
            wasm_bindgen_futures::spawn_local(async move { _ = pc_keep_copy(&id, &name, bytes).await });
        }
    }

    pub fn drop_copy(id: u64) {
        if in_app() {
            wasm_bindgen_futures::spawn_local(async move { _ = pc_drop_copy(&id.to_string()).await });
        }
    }

    pub async fn kept_copies() -> Vec<(u64, String, Vec<u8>)> {
        if !in_app() {
            return Vec::new();
        }
        let Ok(list) = pc_kept_copies().await else { return Vec::new() };
        js_sys::Array::from(&list)
            .iter()
            .filter_map(|c| {
                let c = js_sys::Array::from(&c);
                Some((c.get(0).as_string()?.parse().ok()?, c.get(1).as_string()?, js_sys::Uint8Array::new(&c.get(2)).to_vec()))
            })
            .collect()
    }

    /// Get a file from the internet, from a site that lets web pages have it.
    pub async fn fetch(url: &str, _agent: &str, seconds: u64) -> Result<Vec<u8>, String> {
        match pc_fetch(url, seconds as f64).await {
            Ok(v) => Ok(js_sys::Uint8Array::new(&v).to_vec()),
            // a "status code" from the site, or no connection
            Err(e) => Err(e.as_string().unwrap_or_else(|| "couldn't connect".into())),
        }
    }

    /// Keep an added font in the browser's storage for next time.
    pub async fn keep_font(name: &str, bytes: &[u8]) -> Result<(), String> {
        pc_keep_font(name, js_sys::Uint8Array::from(bytes)).await.map(|_| ()).map_err(|_| "The browser didn't keep the font, so it's only here until PrintCraft is closed.".into())
    }

    /// Fonts kept earlier.
    pub async fn kept_fonts() -> Vec<Vec<u8>> {
        let Ok(list) = pc_kept_fonts().await else { return Vec::new() };
        js_sys::Array::from(&list).iter().map(|b| js_sys::Uint8Array::new(&b).to_vec()).collect()
    }

    pub fn http_get(_url: &str, _agent: &str, _seconds: u64) -> Result<Vec<u8>, String> {
        Err(DESKTOP_ONLY.into())
    }

    #[allow(dead_code)]
    pub enum PostError {
        Status(u16, Option<serde_json::Value>),
        Unreachable,
    }

    pub fn http_post_json(_url: &str, _auth: Option<&str>, _body: serde_json::Value, _seconds: u64) -> Result<serde_json::Value, PostError> {
        Err(PostError::Unreachable)
    }
}
