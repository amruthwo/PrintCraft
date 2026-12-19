//! Things dragged into PrintCraft from other programs.
//!
//! Each operating system offers a drag in its own formats (files, the
//! picture's bytes, a web address, a piece of a web page). Its drop code
//! turns what it finds into one [`Dropped`] and queues it here; the app
//! takes it on its next frame and turns it into a picture or an open
//! project. A web browser usually offers the same picture several ways at
//! once, so a drop carries every form found and the app uses the best one
//! that works.

use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Default, Clone)]
pub struct Dropped {
    /// Real files (from a file manager, or a browser that saved the picture).
    pub files: Vec<PathBuf>,
    /// The picture itself, with a file name if one was given.
    pub picture: Option<(String, Vec<u8>)>,
    /// A piece of web page (the dragged picture's tag).
    pub html: Option<String>,
    /// The web address of the picture or link.
    pub url: Option<String>,
    /// Plain words (dragged from a web page, a document, an email…).
    pub text: Option<String>,
    /// Where it was let go, in the window's own units from its top-left
    /// corner (as the desktop counts them, before PrintCraft's zoom).
    pub at: Option<(f32, f32)>,
}

impl Dropped {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
            && self.picture.is_none()
            && self.html.is_none()
            && self.url.is_none()
            && self.text.is_none()
    }

    /// Could this be a single picture (rather than projects, several files
    /// or words)? Only then is dropping it onto a picture a swap.
    pub fn maybe_one_picture(&self) -> bool {
        match self.files.as_slice() {
            [] => self.picture.is_some() || !self.picture_addresses().is_empty(),
            [one] => {
                let ext = one
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                ext != "pcraft" && crate::kinds::Kind::from_legacy_extension(&ext).is_none()
            }
            _ => false,
        }
    }

    /// Picture addresses worth trying, best first: the picture tag's source,
    /// then the dragged address.
    pub fn picture_addresses(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(src) = self.html.as_deref().and_then(img_src) {
            out.push(src);
        }
        if let Some(u) = &self.url {
            let u = u
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
                .unwrap_or("")
                .to_string();
            if !u.is_empty() && !out.contains(&u) {
                out.push(u);
            }
        }
        out.retain(|u| {
            u.starts_with("https://") || u.starts_with("http://") || u.starts_with("data:image/")
        });
        out
    }
}

static WAITING: Mutex<Vec<Dropped>> = Mutex::new(Vec::new());
static HOVER: AtomicBool = AtomicBool::new(false);
static CTX: OnceLock<egui::Context> = OnceLock::new();
/// The desktop's scale (screen pixels per window unit), as an f32's bits.
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// Kept up to date by the app, for drop code that only gets screen pixels.
pub fn set_window_scale(k: f32) {
    if k.is_finite() && k > 0.0 {
        SCALE.store(k.to_bits(), Ordering::Relaxed);
    }
}

pub fn window_scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// Lets a drop wake the app when it's idle.
pub fn set_context(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

fn wake() {
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

pub fn push(d: Dropped) {
    HOVER.store(false, Ordering::Relaxed);
    if !d.is_empty() {
        WAITING.lock().unwrap_or_else(|e| e.into_inner()).push(d);
    }
    wake();
}

/// Something we can use is being dragged over the window.
pub fn set_hover(on: bool) {
    if HOVER.swap(on, Ordering::Relaxed) != on {
        wake();
    }
}

pub fn hovering() -> bool {
    HOVER.load(Ordering::Relaxed)
}

pub fn take() -> Vec<Dropped> {
    std::mem::take(&mut *WAITING.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The `src` of the first `<img>` in a piece of HTML.
pub fn img_src(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("<img") {
        let tag_start = from + i;
        let tag_end = lower[tag_start..]
            .find('>')
            .map_or(lower.len(), |e| tag_start + e);
        let tag = &lower[tag_start..tag_end];
        // " src=" so data-src and srcset don't match
        for pat in [" src=\"", " src='", "\tsrc=\"", "\nsrc=\""] {
            if let Some(s) = tag.find(pat) {
                let start = tag_start + s + pat.len();
                let quote = &pat[pat.len() - 1..];
                if let Some(len) = html[start..].find(quote) {
                    let v = html[start..start + len].trim().replace("&amp;", "&");
                    if !v.is_empty() {
                        return Some(v);
                    }
                }
            }
        }
        from = tag_end;
    }
    None
}

/// The bytes of a `data:image/...;base64,` address.
pub fn data_url_bytes(url: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let rest = url.strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    if !meta.ends_with(";base64") {
        return None;
    }
    base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_picture_in_dragged_html() {
        let html = r#"Version:0.9<html><body><!--StartFragment--><a href="/x"><img data-src="no.png" alt="cat" src="https://example.com/cat.png?a=1&amp;b=2" srcset="x 2x"></a><!--EndFragment-->"#;
        assert_eq!(
            img_src(html).as_deref(),
            Some("https://example.com/cat.png?a=1&b=2")
        );
        assert_eq!(img_src("<p>no pictures</p>"), None);
    }

    #[test]
    fn addresses_come_best_first() {
        let d = Dropped {
            html: Some("<img src=\"https://a/p.jpg\">".into()),
            url: Some("https://a/page\n".into()),
            ..Default::default()
        };
        assert_eq!(
            d.picture_addresses(),
            vec!["https://a/p.jpg".to_string(), "https://a/page".to_string()]
        );
        let d = Dropped {
            url: Some("javascript:void(0)".into()),
            ..Default::default()
        };
        assert!(d.picture_addresses().is_empty());
    }

    #[test]
    fn reads_data_addresses() {
        assert_eq!(
            data_url_bytes("data:image/png;base64,iVBORw==").unwrap(),
            vec![0x89, 0x50, 0x4e, 0x47]
        );
        assert!(data_url_bytes("data:text/plain,hi").is_none());
    }
}
