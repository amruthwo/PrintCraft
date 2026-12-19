//! Opening files from Finder on macOS (double-click, "Open With", dropping
//! on the Dock icon).
//!
//! macOS hands these to the application's delegate as
//! `application:openURLs:`, which winit's delegate doesn't answer. The
//! message for files that launched the app arrives before any of our code
//! runs, so the method is added to the Objective-C runtime before the event
//! loop starts; it queues the paths, and the app opens them on its next frame.
//!
//! The method goes on NSObject because winit creates its delegate class only
//! when the event loop is built, too late to add it there. Only AppKit sends
//! this message, and only to the app delegate.

use eframe::egui;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;
use objc2_foundation::{NSArray, NSURL};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static WAITING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static CTX: OnceLock<egui::Context> = OnceLock::new();

unsafe extern "C-unwind" fn open_urls(
    _this: *mut AnyObject,
    _cmd: Sel,
    _app: *mut AnyObject,
    urls: *mut NSArray<NSURL>,
) {
    let Some(urls) = (unsafe { urls.as_ref() }) else {
        return;
    };
    let mut waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner());
    for i in 0..urls.count() {
        if let Some(path) = urls.objectAtIndex(i).to_file_path() {
            waiting.push(path);
        }
    }
    drop(waiting);
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

/// Call once, before the event loop starts.
pub fn install() {
    let Some(class) = AnyClass::get(c"NSObject") else {
        return;
    };
    let imp: Imp = unsafe {
        std::mem::transmute(
            open_urls
                as unsafe extern "C-unwind" fn(
                    *mut AnyObject,
                    Sel,
                    *mut AnyObject,
                    *mut NSArray<NSURL>,
                ),
        )
    };
    // v = returns nothing; @ self, : selector, @ the application, @ the URLs
    unsafe {
        objc2::ffi::class_addMethod(
            class as *const AnyClass as *mut AnyClass,
            sel!(application:openURLs:),
            imp,
            c"v@:@@".as_ptr(),
        )
    };
}

/// Lets a file opened while PrintCraft is idle wake it up.
pub fn set_context(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

/// Files Finder asked us to open since the last call.
pub fn take() -> Vec<PathBuf> {
    std::mem::take(&mut *WAITING.lock().unwrap_or_else(|e| e.into_inner()))
}
