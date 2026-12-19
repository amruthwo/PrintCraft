//! Dragging things into PrintCraft on macOS.
//!
//! winit's window only takes file names from a drag. Safari and Chrome
//! offer a dragged picture as the picture itself (TIFF or PNG), its web
//! address and the page's HTML instead. This registers our window for
//! those too and puts our own versions of the drag methods on winit's
//! window delegate (the same runtime technique as macopen.rs), which read
//! everything and hand it to drop.rs.

use crate::drop::Dropped;
use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSArray, NSData, NSString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

const FILES: &str = "NSFilenamesPboardType";
const PICTURES: [&str; 3] = ["public.png", "public.jpeg", "public.tiff"];
const URL: &str = "public.url";
const HTML: &str = "public.html";
const TEXT: &str = "public.utf8-plain-text";

/// What the drag over us offers that we can use.
static ACCEPT: AtomicBool = AtomicBool::new(false);

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}
unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    origin: Point,
    size: Point,
}
unsafe impl Encode for Rect {
    const ENCODING: Encoding = Encoding::Struct(
        "CGRect",
        &[
            Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]),
            Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]),
        ],
    );
}

fn all_types() -> Vec<&'static str> {
    let mut t = vec![FILES, "public.file-url", URL, HTML, TEXT];
    t.extend(PICTURES);
    t
}

fn pasteboard(sender: &AnyObject) -> Option<Retained<AnyObject>> {
    unsafe { msg_send![sender, draggingPasteboard] }
}

fn usable(sender: &AnyObject) -> bool {
    let Some(pb) = pasteboard(sender) else {
        return false;
    };
    let Some(types): Option<Retained<NSArray<NSString>>> = (unsafe { msg_send![&*pb, types] })
    else {
        return false;
    };
    let ours = all_types();
    types.iter().any(|t| ours.contains(&t.to_string().as_str()))
}

fn string(pb: &AnyObject, ty: &str) -> Option<String> {
    let ty = NSString::from_str(ty);
    let s: Option<Retained<NSString>> = unsafe { msg_send![pb, stringForType: &*ty] };
    s.map(|s| s.to_string()).filter(|s| !s.is_empty())
}

fn data(pb: &AnyObject, ty: &str) -> Option<Vec<u8>> {
    let ty = NSString::from_str(ty);
    let d: Option<Retained<NSData>> = unsafe { msg_send![pb, dataForType: &*ty] };
    d.map(|d| d.to_vec()).filter(|d| !d.is_empty())
}

/// TIFF (what Safari and Preview drag) as PNG, which the picture reader takes.
fn tiff_to_png(tiff: &[u8]) -> Option<Vec<u8>> {
    let class = AnyClass::get(c"NSBitmapImageRep")?;
    let d = NSData::with_bytes(tiff);
    let rep: Option<Retained<AnyObject>> = unsafe { msg_send![class, imageRepWithData: &*d] };
    let rep = rep?;
    let props = objc2_foundation::NSDictionary::<NSString, AnyObject>::new();
    // NSBitmapImageFileTypePNG = 4
    let png: Option<Retained<NSData>> =
        unsafe { msg_send![&*rep, representationUsingType: 4usize, properties: &*props] };
    png.map(|p| p.to_vec())
}

/// Where the drag is, in the window's own units from its top-left corner.
fn location(sender: &AnyObject) -> Option<(f32, f32)> {
    unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![sender, draggingDestinationWindow];
        let view: Option<Retained<AnyObject>> = msg_send![&*window?, contentView];
        let view = view?;
        let loc: Point = msg_send![sender, draggingLocation];
        let none: *const AnyObject = std::ptr::null();
        let p: Point = msg_send![&*view, convertPoint: loc, fromView: none];
        let flipped: Bool = msg_send![&*view, isFlipped];
        let bounds: Rect = msg_send![&*view, bounds];
        let y = if flipped.as_bool() {
            p.y
        } else {
            bounds.size.y - p.y
        };
        Some((p.x as f32, y as f32))
    }
}

fn collect(sender: &AnyObject) -> Dropped {
    let mut d = Dropped {
        at: location(sender),
        ..Default::default()
    };
    let Some(pb) = pasteboard(sender) else {
        return d;
    };
    let ty = NSString::from_str(FILES);
    let files: Option<Retained<AnyObject>> = unsafe { msg_send![&*pb, propertyListForType: &*ty] };
    if let Some(files) = files {
        let files: Retained<NSArray<NSString>> = unsafe { Retained::cast_unchecked(files) };
        d.files = files.iter().map(|f| PathBuf::from(f.to_string())).collect();
        if !d.files.is_empty() {
            return d;
        }
    }
    for ty in PICTURES {
        if let Some(bytes) = data(&pb, ty) {
            let bytes = if ty == "public.tiff" {
                tiff_to_png(&bytes)
            } else {
                Some(bytes)
            };
            if let Some(b) = bytes {
                d.picture = Some(("Dropped picture.png".into(), b));
                break;
            }
        }
    }
    d.html = string(&pb, HTML);
    d.url = string(&pb, URL);
    if let Some(t) = string(&pb, TEXT) {
        let trimmed = t.trim();
        if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
            && !trimmed.contains(char::is_whitespace)
        {
            if d.url.is_none() {
                d.url = Some(trimmed.to_string());
            }
        } else if !trimmed.is_empty() {
            d.text = Some(t);
        }
    }
    d
}

/// NSDragOperationCopy, or none.
fn operation() -> usize {
    if ACCEPT.load(Ordering::Relaxed) { 1 } else { 0 }
}

unsafe extern "C-unwind" fn dragging_entered(
    _this: *mut AnyObject,
    _cmd: Sel,
    sender: *mut AnyObject,
) -> usize {
    let ok = unsafe { sender.as_ref() }.is_some_and(usable);
    ACCEPT.store(ok, Ordering::Relaxed);
    crate::drop::set_hover(ok);
    operation()
}

unsafe extern "C-unwind" fn dragging_updated(
    _this: *mut AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
) -> usize {
    operation()
}

unsafe extern "C-unwind" fn dragging_exited(
    _this: *mut AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
) {
    crate::drop::set_hover(false);
}

unsafe extern "C-unwind" fn perform_drag(
    _this: *mut AnyObject,
    _cmd: Sel,
    sender: *mut AnyObject,
) -> Bool {
    let Some(sender) = (unsafe { sender.as_ref() }) else {
        return Bool::NO;
    };
    crate::drop::push(collect(sender));
    Bool::YES
}

/// Puts our drag handling on the main window. Call once it exists.
pub fn install(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else {
        return;
    };
    let view = h.ns_view.as_ptr() as *mut AnyObject;
    unsafe {
        let Some(view) = view.as_ref() else { return };
        let window: Option<Retained<AnyObject>> = msg_send![view, window];
        let Some(window) = window else { return };
        let delegate: Option<Retained<AnyObject>> = msg_send![&*window, delegate];
        let Some(delegate) = delegate else { return };
        let class = objc2::ffi::object_getClass(&*delegate as *const AnyObject) as *mut AnyClass;
        if class.is_null() {
            return;
        }
        // q/Q = NSUInteger (NSDragOperation), B = BOOL on Apple silicon, c on Intel
        #[cfg(target_arch = "aarch64")]
        let perform_types = c"B@:@";
        #[cfg(not(target_arch = "aarch64"))]
        let perform_types = c"c@:@";
        let entered: Imp = std::mem::transmute(
            dragging_entered
                as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize,
        );
        let updated: Imp = std::mem::transmute(
            dragging_updated
                as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize,
        );
        let exited: Imp = std::mem::transmute(
            dragging_exited as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject),
        );
        let perform: Imp = std::mem::transmute(
            perform_drag
                as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> Bool,
        );
        objc2::ffi::class_replaceMethod(class, sel!(draggingEntered:), entered, c"Q@:@".as_ptr());
        objc2::ffi::class_replaceMethod(class, sel!(draggingUpdated:), updated, c"Q@:@".as_ptr());
        objc2::ffi::class_replaceMethod(class, sel!(draggingExited:), exited, c"v@:@".as_ptr());
        objc2::ffi::class_replaceMethod(
            class,
            sel!(performDragOperation:),
            perform,
            perform_types.as_ptr(),
        );
        let types: Vec<Retained<NSString>> =
            all_types().into_iter().map(NSString::from_str).collect();
        let types = NSArray::from_retained_slice(&types);
        let _: () = msg_send![&*window, registerForDraggedTypes: &*types];
    }
    crate::gfx::log("Drag and drop: ready for files and pictures from web browsers.");
}
