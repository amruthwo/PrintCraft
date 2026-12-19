//! Dragging things into PrintCraft on Windows.
//!
//! winit's drop target only takes real files (CF_HDROP). A picture dragged
//! from Chrome, Edge or Firefox comes as a "virtual file" (the picture's
//! bytes with a name), plus the page's HTML and the web address. This drop
//! target replaces winit's on our window and reads all of those, then
//! hands them to drop.rs.

use crate::drop::Dropped;
use std::cell::Cell;
use std::path::PathBuf;
use windows::Win32::Foundation::{HGLOBAL, HWND, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_DIB, CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget,
    IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DragQueryFileW, FILEGROUPDESCRIPTORW, HDROP};
use windows::core::{Ref, Result, implement, w};

/// Formats a drag can offer that we know how to use.
#[derive(Clone, Copy)]
struct Formats {
    file_group: u16,
    file_contents: u16,
    png: u16,
    html: u16,
    url: u16,
}

impl Formats {
    fn get() -> Self {
        unsafe {
            Formats {
                file_group: RegisterClipboardFormatW(w!("FileGroupDescriptorW")) as u16,
                file_contents: RegisterClipboardFormatW(w!("FileContents")) as u16,
                png: RegisterClipboardFormatW(w!("PNG")) as u16,
                html: RegisterClipboardFormatW(w!("HTML Format")) as u16,
                url: RegisterClipboardFormatW(w!("UniformResourceLocatorW")) as u16,
            }
        }
    }
    fn all(&self) -> [u16; 7] {
        [
            CF_HDROP.0,
            self.file_group,
            self.png,
            CF_DIB.0,
            self.html,
            self.url,
            CF_UNICODETEXT.0,
        ]
    }
}

fn format(cf: u16, index: i32, tymed: u32) -> FORMATETC {
    FORMATETC {
        cfFormat: cf,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: index,
        tymed,
    }
}

/// Reads one format's data, from memory or from a stream.
fn read(data: &IDataObject, cf: u16, index: i32) -> Option<Vec<u8>> {
    let fe = format(cf, index, (TYMED_HGLOBAL.0 | TYMED_ISTREAM.0) as u32);
    let mut medium: STGMEDIUM = unsafe { data.GetData(&fe) }.ok()?;
    let mut out = None;
    if medium.tymed == TYMED_HGLOBAL.0 as u32 {
        let h: HGLOBAL = unsafe { medium.u.hGlobal };
        unsafe {
            let p = GlobalLock(h) as *const u8;
            if !p.is_null() {
                out = Some(std::slice::from_raw_parts(p, GlobalSize(h)).to_vec());
                let _ = GlobalUnlock(h);
            }
        }
    } else if medium.tymed == TYMED_ISTREAM.0 as u32 {
        if let Some(stream) = unsafe { medium.u.pstm.as_ref() } {
            let mut bytes = Vec::new();
            let mut chunk = vec![0u8; 64 * 1024];
            loop {
                let mut got = 0u32;
                let hr = unsafe {
                    stream.Read(
                        chunk.as_mut_ptr() as *mut _,
                        chunk.len() as u32,
                        Some(&mut got),
                    )
                };
                if hr.is_err() || got == 0 {
                    break;
                }
                bytes.extend_from_slice(&chunk[..got as usize]);
                // a picture this big isn't a picture
                if bytes.len() > 200 * 1024 * 1024 {
                    break;
                }
            }
            out = Some(bytes);
        }
    }
    unsafe { ReleaseStgMedium(&mut medium) };
    out
}

fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn files(data: &IDataObject) -> Vec<PathBuf> {
    let fe = format(CF_HDROP.0, -1, TYMED_HGLOBAL.0 as u32);
    let Ok(mut medium) = (unsafe { data.GetData(&fe) }) else {
        return Vec::new();
    };
    let hdrop = HDROP(unsafe { medium.u.hGlobal.0 });
    let mut out = Vec::new();
    unsafe {
        let n = DragQueryFileW(hdrop, u32::MAX, None);
        for i in 0..n {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(hdrop, i, Some(&mut buf));
            out.push(PathBuf::from(String::from_utf16_lossy(&buf[..len])));
        }
        ReleaseStgMedium(&mut medium);
    }
    out
}

/// A Windows DIB (no file header) as a .bmp file the picture reader understands.
fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let header = u32::from_le_bytes(dib[0..4].try_into().ok()?) as usize;
    let bits = u16::from_le_bytes(dib[14..16].try_into().ok()?) as usize;
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let used = u32::from_le_bytes(dib[32..36].try_into().ok()?) as usize;
    let palette = if bits <= 8 {
        (if used == 0 { 1 << bits } else { used }) * 4
    } else {
        0
    };
    // BI_BITFIELDS keeps three colour masks after a 40-byte header
    let masks = if compression == 3 && header == 40 {
        12
    } else {
        0
    };
    let offset = 14 + header + masks + palette;
    let mut out = Vec::with_capacity(14 + dib.len());
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((14 + dib.len()) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(offset as u32).to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

/// Everything useful in a drag.
fn collect(data: &IDataObject, f: &Formats) -> Dropped {
    let mut d = Dropped {
        files: files(data),
        ..Default::default()
    };
    if !d.files.is_empty() {
        return d;
    }
    // A virtual file: the picture's bytes and its name
    if let Some(group) = read(data, f.file_group, -1)
        && group.len() >= std::mem::size_of::<FILEGROUPDESCRIPTORW>()
    {
        // packed, so copy it out rather than borrow into the buffer
        let g: FILEGROUPDESCRIPTORW =
            unsafe { std::ptr::read_unaligned(group.as_ptr() as *const FILEGROUPDESCRIPTORW) };
        let count = g.cItems;
        if count > 0 {
            let chars = g.fgd[0].cFileName;
            let name = String::from_utf16_lossy(
                &chars[..chars.iter().position(|&c| c == 0).unwrap_or(chars.len())],
            );
            if let Some(bytes) = read(data, f.file_contents, 0).filter(|b| !b.is_empty()) {
                d.picture = Some((name, bytes));
            }
        }
    }
    if d.picture.is_none() {
        if let Some(png) = read(data, f.png, -1).filter(|b| b.starts_with(b"\x89PNG")) {
            d.picture = Some(("Dropped picture.png".into(), png));
        } else if let Some(bmp) = read(data, CF_DIB.0, -1).and_then(|dib| dib_to_bmp(&dib)) {
            d.picture = Some(("Dropped picture.bmp".into(), bmp));
        }
    }
    d.html = read(data, f.html, -1).map(|b| {
        String::from_utf8_lossy(&b)
            .trim_end_matches('\0')
            .to_string()
    });
    d.url = read(data, f.url, -1)
        .map(|b| utf16(&b))
        .filter(|s| !s.is_empty());
    let text = read(data, CF_UNICODETEXT.0, -1)
        .map(|b| utf16(&b))
        .unwrap_or_default();
    let t = text.trim();
    if (t.starts_with("http://") || t.starts_with("https://") || t.starts_with("data:image/"))
        && !t.contains(char::is_whitespace)
    {
        if d.url.is_none() {
            d.url = Some(t.to_string());
        }
    } else if !t.is_empty() {
        d.text = Some(text.replace("\r\n", "\n"));
    }
    d
}

#[implement(IDropTarget)]
struct Target {
    formats: Formats,
    accept: Cell<bool>,
    /// Our window (as a number, to turn drop points into its own units).
    hwnd: isize,
}

impl Target {
    fn usable(&self, data: &IDataObject) -> bool {
        self.formats.all().iter().any(|&cf| {
            let fe = format(cf, -1, (TYMED_HGLOBAL.0 | TYMED_ISTREAM.0) as u32);
            unsafe { data.QueryGetData(&fe) }.is_ok()
        })
    }
    /// A screen point (pixels) as a point in the window, in its own units.
    fn in_window(&self, pt: &POINTL) -> Option<(f32, f32)> {
        if self.hwnd == 0 {
            return None;
        }
        let hwnd = HWND(self.hwnd as *mut _);
        let mut p = POINT { x: pt.x, y: pt.y };
        unsafe {
            if !ScreenToClient(hwnd, &mut p).as_bool() {
                return None;
            }
            let scale = GetDpiForWindow(hwnd).max(1) as f32 / 96.0;
            Some((p.x as f32 / scale, p.y as f32 / scale))
        }
    }
    fn effect(&self, out: *mut DROPEFFECT) {
        if !out.is_null() {
            unsafe {
                *out = if self.accept.get() {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                }
            };
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let ok = data.as_ref().is_some_and(|d| self.usable(d));
        self.accept.set(ok);
        crate::drop::set_hover(ok);
        self.effect(effect);
        Ok(())
    }
    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        _pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.effect(effect);
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        crate::drop::set_hover(false);
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.effect(effect);
        let mut got = data
            .as_ref()
            .map(|d| collect(d, &self.formats))
            .unwrap_or_default();
        got.at = self.in_window(pt);
        crate::drop::push(got);
        Ok(())
    }
}

/// Puts our drop target on the main window in place of winit's. winit has
/// already set up OLE on this thread for its own.
pub fn install(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(h.hwnd.get() as *mut _);
    let target: IDropTarget = Target {
        formats: Formats::get(),
        accept: Cell::new(false),
        hwnd: hwnd.0 as isize,
    }
    .into();
    unsafe {
        let _ = RevokeDragDrop(hwnd);
        match RegisterDragDrop(hwnd, &target) {
            Ok(()) => {
                crate::gfx::log("Drag and drop: ready for files and pictures from web browsers.")
            }
            Err(e) => crate::gfx::log(&format!(
                "Drag and drop: couldn't set up ours ({e}); files only."
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc};
    use windows::Win32::System::Ole::OleInitialize;
    use windows::Win32::UI::Shell::SHCreateDataObject;

    fn put(obj: &IDataObject, cf: u16, index: i32, bytes: &[u8]) {
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).unwrap();
            let p = GlobalLock(h) as *mut u8;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(h);
            let medium = STGMEDIUM {
                tymed: TYMED_HGLOBAL.0 as u32,
                u: windows::Win32::System::Com::STGMEDIUM_0 { hGlobal: h },
                pUnkForRelease: std::mem::ManuallyDrop::new(None),
            };
            obj.SetData(&format(cf, index, TYMED_HGLOBAL.0 as u32), &medium, true)
                .unwrap();
        }
    }

    fn wide_bytes(s: &str) -> Vec<u8> {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(|u| u.to_le_bytes())
            .collect()
    }

    /// A picture dragged from Chrome or Edge: a named virtual file holding the
    /// picture, the page's HTML and the picture's address.
    #[test]
    fn takes_a_picture_dragged_from_a_browser() {
        unsafe { OleInitialize(None).ok() };
        let f = Formats::get();
        let obj: IDataObject = unsafe { SHCreateDataObject(None, None, None) }.unwrap();
        let mut group = FILEGROUPDESCRIPTORW {
            cItems: 1,
            ..Default::default()
        };
        let mut name = [0u16; 260];
        for (i, u) in "kitten.png".encode_utf16().enumerate() {
            name[i] = u;
        }
        group.fgd[0].cFileName = name;
        let group_bytes = unsafe {
            std::slice::from_raw_parts(
                &group as *const _ as *const u8,
                std::mem::size_of::<FILEGROUPDESCRIPTORW>(),
            )
        }
        .to_vec();
        let png = b"\x89PNG\r\n\x1a\nnot really a picture".to_vec();
        put(&obj, f.file_group, -1, &group_bytes);
        put(&obj, f.file_contents, 0, &png);
        put(
            &obj,
            f.html,
            -1,
            b"Version:0.9\r\n<img src=\"https://example.com/kitten.png\">",
        );
        put(
            &obj,
            f.url,
            -1,
            &wide_bytes("https://example.com/kitten.png"),
        );

        let target: IDropTarget = Target {
            formats: f,
            accept: Cell::new(false),
            hwnd: 0,
        }
        .into();
        let mut effect = DROPEFFECT_NONE;
        unsafe {
            target
                .DragEnter(&obj, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut effect)
                .unwrap();
            assert_eq!(effect, DROPEFFECT_COPY, "the drag should be accepted");
            target
                .Drop(&obj, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut effect)
                .unwrap();
        }
        let got = crate::drop::take();
        assert_eq!(got.len(), 1);
        let (pic_name, bytes) = got[0].picture.clone().expect("the picture's bytes");
        assert_eq!(pic_name, "kitten.png");
        assert_eq!(bytes, png);
        assert_eq!(
            got[0].url.as_deref(),
            Some("https://example.com/kitten.png")
        );
        assert_eq!(
            got[0].picture_addresses(),
            vec!["https://example.com/kitten.png".to_string()]
        );
    }

    #[test]
    fn dib_gets_a_bmp_header() {
        // 1x1, 24-bit, BI_RGB
        let mut dib = vec![0u8; 40];
        dib[0] = 40;
        dib[4] = 1;
        dib[8] = 1;
        dib[12] = 1;
        dib[14] = 24;
        dib.extend_from_slice(&[0, 0, 255, 0]);
        let bmp = dib_to_bmp(&dib).unwrap();
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 54);
    }
}
