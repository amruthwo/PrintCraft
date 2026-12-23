//! Online pictures and fonts. Picture search happens in Google Images in
//! the person's own browser (see dialogs::google_images_url); this module
//! downloads a copied picture address and fetches open-licensed fonts from
//! Fontsource.

use std::sync::mpsc::{Receiver, Sender, channel};

const AGENT: &str = concat!("PrintCraft/", env!("CARGO_PKG_VERSION"), " (open-source design app; https://github.com/amruthwo/PrintCraft)");

#[derive(Clone, Debug)]
pub struct WebPicture {
    pub title: String,
    pub thumb_url: String,
    pub full_url: String,
    pub credit: String,
}

/// The styles in the Online Fonts window; a WebFont's `style` points here.
pub const FONT_STYLES: [&str; 5] = ["Handwriting", "Decorative", "Serif", "Sans Serif", "Typewriter"];

/// A font offered in the Online Fonts window.
#[derive(Clone, Debug, PartialEq)]
pub struct WebFont {
    pub id: String,
    pub family: String,
    pub style: usize,
    /// The weight nearest to regular (most have 400, a few don't).
    weight: u64,
    bold: bool,
    upright: bool,
    italic: bool,
}

impl WebFont {
    fn address(&self, weight: u64, slant: &str) -> String {
        format!("https://cdn.jsdelivr.net/fontsource/fonts/{}@latest/latin-{weight}-{slant}", self.id)
    }

    /// One face as a normal font file. Many of the fonts that aren't Google's
    /// come only packed for web pages.
    async fn face(&self, weight: u64, slant: &str) -> Option<Vec<u8>> {
        let at = self.address(weight, slant);
        if let Some(b) = get(&format!("{at}.ttf")).await.ok().and_then(as_font) {
            return Some(b);
        }
        get(&format!("{at}.woff")).await.ok().and_then(as_font)
    }

    /// Do the typed words fit its name or its style? "Script" is what many
    /// people call handwriting.
    /// Regular, bold, italic and bold italic, where offered: file names and
    /// font files.
    async fn faces(&self) -> Vec<(String, Vec<u8>)> {
        let heavy = self.bold && self.weight != 700;
        let mut out = Vec::new();
        for (weight, style, offered) in [(self.weight, "normal", self.upright), (700, "normal", self.upright && heavy), (self.weight, "italic", self.italic), (700, "italic", self.italic && heavy)] {
            if offered && let Some(b) = self.face(weight, style).await {
                out.push((format!("{}-{weight}-{style}.ttf", self.id), b));
            }
        }
        out
    }

    pub fn matches(&self, words: &str) -> bool {
        let all = format!("{} {}{}", self.family, FONT_STYLES[self.style], if self.style == 0 { " script cursive" } else { "" }).to_lowercase();
        words.to_lowercase().split_whitespace().all(|w| all.contains(w))
    }
}

/// These bytes as a normal font file, unpacked if need be.
pub fn as_font(b: Vec<u8>) -> Option<Vec<u8>> {
    let b = if b.starts_with(b"wOFF") { unpack_woff(&b)? } else { b };
    ttf_parser::Face::parse(&b, 0).is_ok().then_some(b)
}

/// Turn a web font (WOFF 1) back into the font file it was made from: the
/// same tables, each one squeezed by itself.
fn unpack_woff(b: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let u16_at = |i: usize| Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
    if b.get(..4)? != b"wOFF" {
        return None;
    }
    let count = u16_at(12)?;
    let top = count.checked_ilog2()?;
    let range = 16u16.checked_shl(top).filter(|r| *r >= 16)?;
    let mut out = b.get(4..8)?.to_vec();
    for v in [count, range, top as u16, count.checked_mul(16)?.checked_sub(range)?] {
        out.extend(v.to_be_bytes());
    }
    let mut data = Vec::new();
    let start = 12 + 16 * count as usize;
    for t in 0..count as usize {
        let e = 44 + 20 * t;
        let (from, packed, full) = (u32_at(e + 4)? as usize, u32_at(e + 8)? as usize, u32_at(e + 12)? as usize);
        let raw = b.get(from..from.checked_add(packed)?)?;
        let mut table = Vec::new();
        if packed < full {
            // no font table is anywhere near this big
            flate2::read::ZlibDecoder::new(raw).take(60_000_000).read_to_end(&mut table).ok()?;
        } else {
            table.extend(raw);
        }
        if table.len() != full || data.len() > 100_000_000 {
            return None;
        }
        out.extend(b.get(e..e + 4)?); // its name
        out.extend(b.get(e + 16..e + 20)?); // its checksum
        out.extend(((start + data.len()) as u32).to_be_bytes());
        out.extend((full as u32).to_be_bytes());
        data.extend(table);
        data.resize(data.len().next_multiple_of(4), 0);
    }
    out.extend(data);
    Some(out)
}

/// The font a design means by this name.
fn by_name<'a>(list: &'a [WebFont], name: &str) -> Option<&'a WebFont> {
    let is = |n: &str| list.iter().find(|f| f.family.eq_ignore_ascii_case(n.trim()));
    is(name).or_else(|| is(crate::fonts::plain_name(name.trim())))
}

/// Fontsource's list, by name: fonts with our letters, without icon sets.
fn read_fonts(json: &[u8]) -> Result<Vec<WebFont>, String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let has = |f: &serde_json::Value, key: &str, what: &str| f[key].as_array().is_some_and(|s| s.iter().any(|x| x == what));
    let mut list: Vec<WebFont> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| has(f, "subsets", "latin") && f["category"] != "icons")
        .filter_map(|f| {
            let weights: Vec<u64> = f["weights"].as_array().into_iter().flatten().filter_map(|w| w.as_u64()).collect();
            Some(WebFont {
                id: f["id"].as_str()?.to_string(),
                family: f["family"].as_str()?.to_string(),
                style: match f["category"].as_str().unwrap_or_default() {
                    "handwriting" => 0,
                    "serif" | "slab-serif" => 2,
                    "sans-serif" => 3,
                    "monospace" => 4,
                    _ => 1,
                },
                weight: weights.iter().copied().min_by_key(|w| w.abs_diff(400)).unwrap_or(400),
                bold: weights.contains(&700),
                upright: has(f, "styles", "normal"),
                italic: has(f, "styles", "italic"),
            })
        })
        .collect();
    list.sort_by_cached_key(|f| f.family.to_lowercase());
    Ok(list)
}

/// A design's missing fonts, looked for among the free ones.
#[derive(Default)]
pub struct FoundFonts {
    pub got: Vec<(String, Vec<Vec<u8>>)>,
    pub not_listed: Vec<String>,
    pub failed: Vec<String>,
}

pub enum Reply {
    Full(Result<(WebPicture, Vec<u8>), String>),
    Fonts(Result<Vec<WebFont>, String>),
    /// A font's faces, ready to add: its name, the faces, and what went wrong
    /// keeping them for next time.
    FontSaved(Result<(String, Vec<Vec<u8>>, Option<String>), String>),
    /// What came of looking for a design's missing fonts.
    MissingFonts(Result<FoundFonts, String>),
    /// Unsaved designs from last time (Android app).
    KeptCopies(Vec<(u64, String, Vec<u8>)>),
    /// Fonts kept from earlier visits (browser version).
    KeptFonts(Vec<Vec<u8>>),
    FontPreview(String, Vec<u8>),
    /// A picture chosen in the Google Images window: its address (or the
    /// picture itself as a data: address) and Google's description.
    WebPick { src: String, alt: String },
}

pub struct Online {
    tx: Sender<Reply>,
    pub rx: Receiver<Reply>,
    pub busy: bool,
    /// Fonts picked in the Online Fonts window: true once they're here.
    pub font_picks: std::collections::HashMap<String, bool>,
    /// How the last one went, said in that window.
    pub font_note: String,
    /// Fonts added on earlier visits are back (they take a moment in the
    /// browser version).
    pub fonts_back: bool,
    /// The Google Images window, while it's open.
    web_window: Option<std::process::Child>,
    /// What was searched for, for the picture's name and credit.
    pub web_words: String,
    /// Also keep pictures chosen there in My Art.
    pub web_keep: bool,
}

impl Default for Online {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, busy: false, font_picks: Default::default(), font_note: String::new(), fonts_back: !crate::platform::WEB, web_window: None, web_words: String::new(), web_keep: false }
    }
}

/// Used for fonts, which the browser version gets too.
async fn get(url: &str) -> Result<Vec<u8>, String> {
    crate::platform::fetch(url, AGENT, 30).await.map_err(|e| friendly(&e).replace("picture service", "font service"))
}

/// Picture hosts found through Google often turn away anything that
/// doesn't look like a web browser.
const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

fn get_as(url: &str, agent: &str) -> Result<Vec<u8>, String> {
    crate::platform::http_get(url, agent, 30).map_err(|e| friendly(&e))
}

fn friendly(e: &str) -> String {
    if e == crate::platform::DESKTOP_ONLY {
        e.into()
    } else if e.contains("dns") || e.contains("resolve") || e.contains("onnect") {
        "PrintCraft couldn't reach the internet. Check the connection and try again.".into()
    } else {
        let code = e.split("status code ").nth(1).unwrap_or("").trim_end_matches(|c: char| !c.is_ascii_digit()).to_string();
        if code.is_empty() {
            "The picture service didn't answer. Please try again in a moment.".into()
        } else {
            format!("The picture service is busy or unavailable right now (code {code}). Please try again in a moment.")
        }
    }
}

impl Drop for Online {
    fn drop(&mut self) {
        if let Some(mut c) = self.web_window.take() {
            let _ = c.kill();
        }
    }
}

impl Online {
    /// Open Google Images in PrintCraft's own window (a small companion
    /// program beside PrintCraft that uses the computer's web engine).
    /// Fails when the companion or the web engine isn't there.
    #[cfg(target_arch = "wasm32")]
    pub fn google_window(&mut self, _url: &str, _ctx: &eframe::egui::Context) -> Result<(), String> {
        Err(crate::platform::DESKTOP_ONLY.into())
    }

    /// Open Google Images in PrintCraft's own window (see above).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn google_window(&mut self, url: &str, ctx: &eframe::egui::Context) -> Result<(), String> {
        use std::io::BufRead;
        use std::process::{Command, Stdio};
        if let Some(mut c) = self.web_window.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if crate::platform::offline() || crate::platform::held_back(format!("open the Google Images window at {url}")) {
            return Err("The Google Images window isn't available in a test run.".into());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let helper = exe.with_file_name(if cfg!(windows) { "printcraft-web.exe" } else { "printcraft-web" });
        if !helper.exists() {
            return Err("The Google Images window isn't installed beside PrintCraft.".into());
        }
        let mut child = Command::new(&helper).arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        let out = child.stdout.take().ok_or("no output")?;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line)
                    && let Some(src) = v["src"].as_str()
                {
                    let _ = tx.send(Reply::WebPick { src: src.to_string(), alt: v["alt"].as_str().unwrap_or("").to_string() });
                    ctx.request_repaint();
                }
            }
        });
        // If the web engine is missing the companion stops at once.
        std::thread::sleep(std::time::Duration::from_millis(400));
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("The Google Images window couldn't start ({status})."));
        }
        self.web_window = Some(child);
        Ok(())
    }

    pub fn fetch_picture(&mut self, pic: WebPicture, ctx: &eframe::egui::Context) {
        self.busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        crate::platform::spawn(move || {
            let r = get_as(&pic.full_url, BROWSER).and_then(|b| {
                image::guess_format(&b).map_err(|_| "That address didn't give a picture.".to_string())?;
                Ok((pic, b))
            });
            let _ = tx.send(Reply::Full(r));
            ctx.request_repaint();
        });
    }

    pub fn list_fonts(&mut self, ctx: &eframe::egui::Context) {
        self.busy = true;
        self.send(ctx, async { Reply::Fonts(get("https://api.fontsource.org/v1/fonts").await.and_then(|b| read_fonts(&b))) });
    }

    /// Do something that takes a while and hand over what comes of it.
    #[cfg(not(target_arch = "wasm32"))]
    fn send(&self, ctx: &eframe::egui::Context, work: impl Future<Output = Reply> + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        crate::platform::spawn_waiting(async move {
            let _ = tx.send(work.await);
            ctx.request_repaint();
        });
    }
    #[cfg(target_arch = "wasm32")]
    fn send(&self, ctx: &eframe::egui::Context, work: impl Future<Output = Reply> + 'static) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        crate::platform::spawn_waiting(async move {
            let _ = tx.send(work.await);
            ctx.request_repaint();
        });
    }

    /// Fetch just the regular face of a font to show what it looks like.
    pub fn font_preview(&self, font: WebFont, ctx: &eframe::egui::Context) {
        self.send(ctx, async move {
            let bytes = font.face(font.weight, if font.upright { "normal" } else { "italic" }).await.unwrap_or_default();
            Reply::FontPreview(font.id, bytes)
        });
    }

    /// Download regular, bold, italic and bold-italic faces where offered.
    pub fn install_font(&mut self, font: WebFont, ctx: &eframe::egui::Context) {
        self.busy = true;
        self.font_picks.insert(font.family.clone(), false);
        self.send(ctx, async move {
            let faces = font.faces().await;
            if faces.is_empty() {
                return Reply::FontSaved(Err(format!("{} couldn't be downloaded.", font.family)));
            }
            keep_fonts(font.family, faces).await
        });
    }

    /// Look for a design's fonts by name, and add the ones that are free.
    pub fn get_missing(&mut self, missing: Vec<String>, ctx: &eframe::egui::Context) {
        self.busy = true;
        self.send(ctx, async move {
            let list = match get("https://api.fontsource.org/v1/fonts").await.and_then(|b| read_fonts(&b)) {
                Ok(l) => l,
                Err(e) => return Reply::MissingFonts(Err(e)),
            };
            let mut found = FoundFonts::default();
            for name in missing {
                let Some(font) = by_name(&list, &name) else {
                    found.not_listed.push(name);
                    continue;
                };
                let faces = font.faces().await;
                if faces.is_empty() {
                    found.failed.push(name);
                    continue;
                }
                for (file, b) in &faces {
                    let _ = crate::platform::keep_font(file, b).await;
                }
                found.got.push((name, faces.into_iter().map(|f| f.1).collect()));
            }
            Reply::MissingFonts(Ok(found))
        });
    }

    /// Add a font file the person chose or dropped in.
    pub fn add_font_file(&mut self, name: &str, bytes: Vec<u8>, ctx: &eframe::egui::Context) {
        let stem = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or("Font").to_string();
        let Some(b) = as_font(bytes) else {
            let _ = self.tx.send(Reply::FontSaved(Err(format!("{name} isn't a font PrintCraft can use. Choose a .ttf, .otf or .woff file."))));
            return;
        };
        let file = format!("{stem}.{}", if b.starts_with(b"OTTO") { "otf" } else { "ttf" });
        self.send(ctx, keep_fonts(stem, vec![(file, b)]));
    }

    /// Bring back the fonts added on earlier visits (browser version; on a
    /// computer they're found with its other fonts).
    #[allow(dead_code)]
    pub fn bring_back_fonts(&self, ctx: &eframe::egui::Context) {
        self.send(ctx, async { Reply::KeptFonts(crate::platform::kept_fonts().await) });
        if crate::platform::in_app() {
            self.send(ctx, async { Reply::KeptCopies(crate::platform::kept_copies().await) });
        }
    }
}

async fn keep_fonts(name: String, faces: Vec<(String, Vec<u8>)>) -> Reply {
    let mut trouble = None;
    for (file, b) in &faces {
        if let Err(e) = crate::platform::keep_font(file, b).await {
            trouble = Some(e);
        }
    }
    Reply::FontSaved(Ok((name, faces.into_iter().map(|f| f.1).collect(), trouble)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_list_by_name_and_style() {
        let one = |id: &str, name: &str, cat: &str, subset: &str, weights: &str| format!(r#"{{"id":"{id}","family":"{name}","category":"{cat}","subsets":["{subset}"],"weights":{weights},"styles":["normal"]}}"#);
        let json = format!(
            "[{},{},{},{},{}]",
            one("pacifico", "Pacifico", "handwriting", "latin", "[400]"),
            one("buda", "Buda", "display", "latin", "[300]"),
            one("abel", "abel", "sans-serif", "latin", "[400,700]"),
            one("pictures", "Pictures", "icons", "latin", "[400]"),
            one("other-letters", "Other Letters", "serif", "thai", "[400]")
        );
        let l = read_fonts(json.as_bytes()).unwrap();
        assert_eq!(l.iter().map(|f| f.family.as_str()).collect::<Vec<_>>(), ["abel", "Buda", "Pacifico"]);
        assert!(l[1].address(l[1].weight, "normal").ends_with("/buda@latest/latin-300-normal"));
        assert_eq!(by_name(&l, "pacifico").map(|f| f.id.as_str()), Some("pacifico"));
        assert_eq!(by_name(&l, "Abel Thin").map(|f| f.id.as_str()), Some("abel"));
        assert!(by_name(&l, "Paci").is_none());
        assert!(l[2].matches("script") && l[2].matches("PACI") && !l[0].matches("script") && l[0].matches("sans"));
    }

    #[test]
    fn web_font_unpacks_to_the_same_tables() {
        use std::io::Write;
        // pack one of PrintCraft's own fonts the way WOFF does, and back
        let font = include_bytes!("../assets/fonts/Nunito-Regular.ttf");
        let n = u16::from_be_bytes([font[4], font[5]]) as usize;
        let (mut dir, mut data) = (Vec::new(), Vec::new());
        for t in 0..n {
            let e = &font[12 + 16 * t..28 + 16 * t];
            let at = |i: usize| u32::from_be_bytes(e[i..i + 4].try_into().unwrap()) as usize;
            let table = &font[at(8)..at(8) + at(12)];
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(table).unwrap();
            let mut packed = z.finish().unwrap();
            if packed.len() >= table.len() {
                packed = table.to_vec();
            }
            dir.extend(&e[..4]);
            for v in [44 + 20 * n + data.len(), packed.len(), table.len()] {
                dir.extend((v as u32).to_be_bytes());
            }
            dir.extend(&e[4..8]);
            data.extend(packed);
        }
        let mut woff = b"wOFF".to_vec();
        woff.extend(&font[..4]);
        woff.extend([0; 4]);
        woff.extend((n as u16).to_be_bytes());
        woff.resize(44, 0);
        woff.extend(dir);
        woff.extend(data);
        let back = unpack_woff(&woff).unwrap();
        let (a, b) = (ttf_parser::Face::parse(font, 0).unwrap(), ttf_parser::Face::parse(&back, 0).unwrap());
        for t in a.raw_face().table_records {
            assert_eq!(a.raw_face().table(t.tag), b.raw_face().table(t.tag), "{}", t.tag);
        }
        // damaged files are turned down, not a crash
        for cut in [3, 13, 60, woff.len() / 2] {
            assert!(unpack_woff(&woff[..cut]).is_none());
        }
    }
}
