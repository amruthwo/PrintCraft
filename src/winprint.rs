//! Printing on Windows, straight to the printer through GDI.
//!
//! Each sheet is drawn by our own renderer and placed at its true size,
//! measured from the paper's corner (not from the printable area), so
//! labels and envelopes line up exactly as they do on Linux and macOS.
//! Copies, collating, two-sided printing, paper size and orientation are
//! handed to the printer driver.

use crate::export::{PrintOptions, Sheet};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CreateDCW, DEVMODEW, DeleteDC, GetDeviceCaps, HDC, ResetDCW,
    SetBrushOrgEx, SetStretchBltMode, StretchDIBits,
};
use windows_sys::Win32::Graphics::Printing::{
    ClosePrinter, DocumentPropertiesW, EnumPrintersW, GetDefaultPrinterW, OpenPrinterW,
    PRINTER_HANDLE, PRINTER_INFO_4W,
};
use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;

// GetDeviceCaps
const LOGPIXELSX: i32 = 88;
const LOGPIXELSY: i32 = 90;
const PHYSICALOFFSETX: i32 = 112;
const PHYSICALOFFSETY: i32 = 113;
// DocumentProperties modes
const DM_OUT_BUFFER: u32 = 2;
const DM_IN_BUFFER: u32 = 8;
const DM_IN_PROMPT: u32 = 4;
// DEVMODE fields
const DM_ORIENTATION: u32 = 0x0000_0001;
const DM_PAPERSIZE: u32 = 0x0000_0002;
const DM_PAPERLENGTH: u32 = 0x0000_0004;
const DM_PAPERWIDTH: u32 = 0x0000_0008;
const DM_COPIES: u32 = 0x0000_0100;
const DM_DUPLEX: u32 = 0x0000_1000;
const DM_COLLATE: u32 = 0x0000_8000;
const DMORIENT_PORTRAIT: i16 = 1;
const DMORIENT_LANDSCAPE: i16 = 2;
const DMDUP_SIMPLEX: i16 = 1;
const DMDUP_VERTICAL: i16 = 2;
const DMDUP_HORIZONTAL: i16 = 3;
const DMCOLLATE_TRUE: i16 = 1;
// EnumPrinters
const PRINTER_ENUM_LOCAL: u32 = 2;
const PRINTER_ENUM_CONNECTIONS: u32 = 4;
// StretchDIBits
const HALFTONE: i32 = 4;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;
const ERROR_CANCELLED: u32 = 1223;

/// Windows' error number, for the end of a message ("(error 5)").
fn code() -> String {
    format!(" (error {})", unsafe { GetLastError() })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn from_wide(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    while unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) })
}

/// The printer Windows uses when none is picked.
pub fn default_printer() -> Option<String> {
    let mut len = 0u32;
    unsafe { GetDefaultPrinterW(null_mut(), &mut len) };
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    if unsafe { GetDefaultPrinterW(buf.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    Some(unsafe { from_wide(buf.as_ptr()) }).filter(|s| !s.is_empty())
}

/// Every printer this computer can print to, the default first.
pub fn printers() -> Vec<String> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut need, mut count) = (0u32, 0u32);
    unsafe { EnumPrintersW(flags, null(), 4, null_mut(), 0, &mut need, &mut count) };
    let mut names = Vec::new();
    if need > 0 {
        // u64 storage keeps the PRINTER_INFO_4W records aligned
        let mut buf = vec![0u64; (need as usize).div_ceil(8)];
        if unsafe {
            EnumPrintersW(
                flags,
                null(),
                4,
                buf.as_mut_ptr() as *mut u8,
                need,
                &mut need,
                &mut count,
            )
        } != 0
        {
            let infos = unsafe {
                std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, count as usize)
            };
            names = infos
                .iter()
                .map(|i| unsafe { from_wide(i.pPrinterName) })
                .filter(|n| !n.is_empty())
                .collect();
        }
    }
    if let Some(d) = default_printer() {
        names.retain(|n| *n != d);
        names.insert(0, d);
    }
    names
}

/// Closes the printer handle when dropped.
struct Printer(PRINTER_HANDLE);
impl Drop for Printer {
    fn drop(&mut self) {
        unsafe { ClosePrinter(self.0) };
    }
}

/// Closes the device context when dropped.
struct Dc(HDC);
impl Drop for Dc {
    fn drop(&mut self) {
        unsafe { DeleteDC(self.0) };
    }
}

/// The printer's settings (DEVMODE) to start from: the ones chosen in
/// "Printer settings…" for this printer, else the printer's defaults.
/// Kept as u64s so the record is aligned; DEVMODE has driver data after it.
fn base_settings(
    pr: &Printer,
    name: &[u16],
    name_s: &str,
    o: &PrintOptions,
) -> Result<Vec<u64>, String> {
    let size =
        unsafe { DocumentPropertiesW(null_mut(), pr.0, name.as_ptr(), null_mut(), null(), 0) };
    if size <= 0 {
        return Err(format!("Couldn't read the printer's settings.{}", code()));
    }
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    match &o.driver {
        Some((for_printer, bytes)) if for_printer == name_s && bytes.len() <= buf.len() * 8 => {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    bytes.as_ptr(),
                    buf.as_mut_ptr() as *mut u8,
                    bytes.len(),
                )
            };
        }
        _ => {
            if unsafe {
                DocumentPropertiesW(
                    null_mut(),
                    pr.0,
                    name.as_ptr(),
                    buf.as_mut_ptr() as *mut DEVMODEW,
                    null(),
                    DM_OUT_BUFFER,
                )
            } < 0
            {
                return Err(format!("Couldn't read the printer's settings.{}", code()));
            }
        }
    }
    Ok(buf)
}

/// Puts PrintCraft's choices into the settings: paper and orientation from
/// the sheet, copies and two-sided printing from the print window.
fn apply(buf: &mut [u64], first: Option<&Sheet>, o: &PrintOptions) {
    let d = unsafe { &mut *(buf.as_mut_ptr() as *mut DEVMODEW) };
    let paper = unsafe { &mut d.Anonymous1.Anonymous1 };
    if let Some(first) = first {
        // Our sheets are always described upright; landscape turns them.
        let landscape = first.w > first.h + 0.01;
        let (pw, ph) = if landscape {
            (first.h, first.w)
        } else {
            (first.w, first.h)
        };
        paper.dmOrientation = if landscape {
            DMORIENT_LANDSCAPE
        } else {
            DMORIENT_PORTRAIT
        };
        d.dmFields |= DM_ORIENTATION;
        match paper_code(pw, ph) {
            Some(code) => {
                paper.dmPaperSize = code;
                d.dmFields |= DM_PAPERSIZE;
                d.dmFields &= !(DM_PAPERWIDTH | DM_PAPERLENGTH);
            }
            None => {
                // tenths of a millimetre
                paper.dmPaperSize = 0;
                paper.dmPaperWidth = (pw * 254.0).round() as i16;
                paper.dmPaperLength = (ph * 254.0).round() as i16;
                d.dmFields |= DM_PAPERWIDTH | DM_PAPERLENGTH;
                d.dmFields &= !DM_PAPERSIZE;
            }
        }
    }
    paper.dmCopies = o.copies.clamp(1, 999) as i16;
    d.dmFields |= DM_COPIES;
    d.dmCollate = DMCOLLATE_TRUE;
    d.dmFields |= DM_COLLATE;
    d.dmDuplex = match (o.two_sided, o.short_edge) {
        (false, _) => DMDUP_SIMPLEX,
        // Windows names the binding edge as if the page were portrait.
        (true, false) => DMDUP_VERTICAL,
        (true, true) => DMDUP_HORIZONTAL,
    };
    d.dmFields |= DM_DUPLEX;
}

/// The settings to print with, checked by the driver.
fn settings(
    pr: &Printer,
    name: &[u16],
    name_s: &str,
    first: &Sheet,
    o: &PrintOptions,
) -> Result<Vec<u64>, String> {
    let mut buf = base_settings(pr, name, name_s, o)?;
    apply(&mut buf, Some(first), o);
    let dm = buf.as_mut_ptr() as *mut DEVMODEW;
    // Let the driver merge our changes with what it supports.
    if unsafe {
        DocumentPropertiesW(
            null_mut(),
            pr.0,
            name.as_ptr(),
            dm,
            dm,
            DM_IN_BUFFER | DM_OUT_BUFFER,
        )
    } < 0
    {
        return Err(format!(
            "The printer didn't accept the page settings.{}",
            code()
        ));
    }
    Ok(buf)
}

/// Opens the printer's own settings window (tray, paper type, quality…).
/// Returns false if the person cancelled. Copies and two-sided choices made
/// there come back into the print window.
pub fn printer_settings(o: &mut PrintOptions, first: Option<&Sheet>) -> Result<bool, String> {
    let name_s = match &o.printer {
        Some(p) => p.clone(),
        None => default_printer().ok_or("This computer has no printer set up. Add one in Windows Settings › Printers & scanners.")?,
    };
    let name = wide(&name_s);
    let mut handle = PRINTER_HANDLE::default();
    if unsafe { OpenPrinterW(name.as_ptr(), &mut handle, null()) } == 0 {
        return Err(format!(
            "Couldn't reach the printer \"{name_s}\".{}",
            code()
        ));
    }
    let pr = Printer(handle);
    let mut buf = base_settings(&pr, &name, &name_s, o)?;
    apply(&mut buf, first, o);
    let dm = buf.as_mut_ptr() as *mut DEVMODEW;
    let owner = unsafe { GetActiveWindow() };
    let r = unsafe {
        DocumentPropertiesW(
            owner,
            pr.0,
            name.as_ptr(),
            dm,
            dm,
            DM_IN_BUFFER | DM_IN_PROMPT | DM_OUT_BUFFER,
        )
    };
    const IDOK: i32 = 1;
    if r < 0 {
        return Err(format!("Couldn't open the printer's settings.{}", code()));
    }
    if r != IDOK {
        return Ok(false);
    }
    let d = unsafe { &*dm };
    if d.dmFields & DM_COPIES != 0 {
        o.copies = (unsafe { d.Anonymous1.Anonymous1.dmCopies }).max(1) as u32;
    }
    if d.dmFields & DM_DUPLEX != 0 {
        o.two_sided = d.dmDuplex != DMDUP_SIMPLEX;
        o.short_edge = d.dmDuplex == DMDUP_HORIZONTAL;
    }
    let len = (d.dmSize as usize + d.dmDriverExtra as usize).min(buf.len() * 8);
    let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, len) }.to_vec();
    o.driver = Some((name_s, bytes));
    Ok(true)
}

/// Windows' number for a common paper size (inches, portrait), if it has one.
fn paper_code(w: f32, h: f32) -> Option<i16> {
    let near = |a: f32, b: f32| (a - b).abs() < 0.03;
    const SIZES: [(f32, f32, i16); 7] = [
        (8.5, 11.0, 1),   // Letter
        (8.5, 14.0, 5),   // Legal
        (11.0, 17.0, 3),  // Tabloid
        (5.5, 8.5, 6),    // Statement
        (8.27, 11.69, 9), // A4
        (5.83, 8.27, 11), // A5
        (4.125, 9.5, 20), // #10 envelope
    ];
    SIZES
        .iter()
        .find(|(sw, sh, _)| near(w, *sw) && near(h, *sh))
        .map(|s| s.2)
}

/// Prints the sheets; returns a message for the person.
pub fn print(
    sheets: &[&Sheet],
    o: &PrintOptions,
    title: &str,
    mut draw: impl FnMut(&Sheet, f32) -> Option<tiny_skia::Pixmap>,
) -> Result<String, String> {
    let first = *sheets.first().ok_or("No sheets were chosen to print.")?;
    let name_s = match &o.printer {
        Some(p) => p.clone(),
        None => default_printer().ok_or("This computer has no printer set up. Add one in Windows Settings › Printers & scanners.")?,
    };
    let name = wide(&name_s);
    let mut handle = PRINTER_HANDLE::default();
    if unsafe { OpenPrinterW(name.as_ptr(), &mut handle, null()) } == 0 {
        return Err(format!(
            "Couldn't reach the printer \"{name_s}\". Is it turned on and connected?{}",
            code()
        ));
    }
    let pr = Printer(handle);
    let mut dm = settings(&pr, &name, &name_s, first, o)?;
    let dc = unsafe {
        CreateDCW(
            wide("WINSPOOL").as_ptr(),
            name.as_ptr(),
            null(),
            dm.as_ptr() as *const DEVMODEW,
        )
    };
    if dc.is_null() {
        return Err(format!(
            "Couldn't start printing on \"{name_s}\".{}",
            code()
        ));
    }
    let dc = Dc(dc);
    let doc_name = wide(&format!("PrintCraft – {title}"));
    // For tests: print to a file instead of paper (and skip "Save as" prompts).
    let to_file = std::env::var("PRINTCRAFT_PRINT_TO_FILE")
        .ok()
        .map(|f| wide(&f));
    let info = DOCINFOW {
        cbSize: std::mem::size_of::<DOCINFOW>() as i32,
        lpszDocName: doc_name.as_ptr(),
        lpszOutput: to_file.as_ref().map_or(null(), |f| f.as_ptr()),
        lpszDatatype: null(),
        fwType: 0,
    };
    if unsafe { StartDocW(dc.0, &info) } <= 0 {
        // e.g. "Microsoft Print to PDF" asks for a file name and the person cancels
        return if unsafe { GetLastError() } == ERROR_CANCELLED {
            Ok("Printing was cancelled.".into())
        } else {
            Err(format!(
                "\"{name_s}\" wouldn't start the printout.{}",
                code()
            ))
        };
    }
    let mut landscape_now = first.w > first.h + 0.01;
    for s in sheets {
        // A sheet turned the other way (rare: mixed projects) needs the page turned too.
        let landscape = s.w > s.h + 0.01;
        if landscape != landscape_now {
            let d = unsafe { &mut *(dm.as_mut_ptr() as *mut DEVMODEW) };
            d.Anonymous1.Anonymous1.dmOrientation = if landscape {
                DMORIENT_LANDSCAPE
            } else {
                DMORIENT_PORTRAIT
            };
            unsafe { ResetDCW(dc.0, d) };
            landscape_now = landscape;
        }
        if unsafe { StartPage(dc.0) } <= 0 {
            unsafe { AbortDoc(dc.0) };
            return Err(format!(
                "The printer stopped before the first page.{}",
                code()
            ));
        }
        let (dpx, dpy) = unsafe {
            (
                GetDeviceCaps(dc.0, LOGPIXELSX) as f32,
                GetDeviceCaps(dc.0, LOGPIXELSY) as f32,
            )
        };
        // Draw no finer than the printer can print.
        let ppi = o.dpi.min(dpx.max(dpy)).max(72.0);
        let Some(pm) = draw(s, ppi) else {
            unsafe { AbortDoc(dc.0) };
            return Err("Couldn't draw the page.".into());
        };
        // Device origin is the printable area's corner; ours is the paper's.
        let (ox, oy) = unsafe {
            (
                GetDeviceCaps(dc.0, PHYSICALOFFSETX),
                GetDeviceCaps(dc.0, PHYSICALOFFSETY),
            )
        };
        blit(dc.0, &pm, ppi, dpx, dpy, -ox, -oy);
        if unsafe { EndPage(dc.0) } <= 0 {
            unsafe { AbortDoc(dc.0) };
            return Err(format!("The printer stopped part way through.{}", code()));
        }
    }
    if unsafe { EndDoc(dc.0) } <= 0 {
        return Err(format!("The printer didn't finish the printout.{}", code()));
    }
    let n = sheets.len();
    Ok(format!(
        "Sent {n} {} to {name_s}.",
        if n == 1 { "sheet" } else { "sheets" }
    ))
}

/// Copies the picture onto the page in bands (some drivers fail on one huge bitmap).
fn blit(dc: HDC, pm: &tiny_skia::Pixmap, ppi: f32, dpx: f32, dpy: f32, x0: i32, y0: i32) {
    const BAND: u32 = 256;
    let (w, h) = (pm.width(), pm.height());
    let sx = dpx / ppi;
    let sy = dpy / ppi;
    let dest_w = (w as f32 * sx).round() as i32;
    unsafe {
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
    }
    let data = pm.data();
    let mut row = 0;
    while row < h {
        let rows = BAND.min(h - row);
        // RGBA (opaque: sheets are filled white) to the BGRx Windows wants
        let start = (row * w * 4) as usize;
        let end = ((row + rows) * w * 4) as usize;
        let bgr: Vec<u8> = data[start..end]
            .chunks_exact(4)
            .flat_map(|c| [c[2], c[1], c[0], 0])
            .collect();
        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(rows as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0, // BI_RGB
            ..unsafe { std::mem::zeroed() }
        };
        // Round each band's edges from the top so bands meet without gaps.
        let top = (row as f32 * sy).round() as i32;
        let bottom = ((row + rows) as f32 * sy).round() as i32;
        unsafe {
            StretchDIBits(
                dc,
                x0,
                y0 + top,
                dest_w,
                bottom - top,
                0,
                0,
                w as i32,
                rows as i32,
                bgr.as_ptr() as *const c_void,
                &bmi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
        row += rows;
    }
}

#[cfg(test)]
mod tests {
    use super::paper_code;

    #[test]
    fn common_papers_have_codes() {
        assert_eq!(paper_code(8.5, 11.0), Some(1));
        assert_eq!(paper_code(8.27, 11.69), Some(9));
        assert_eq!(paper_code(4.125, 9.5), Some(20));
        assert_eq!(paper_code(4.0, 6.0), None);
    }
}
