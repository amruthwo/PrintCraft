//! Puts PrintCraft in Windows' "Open with" list for older project files
//! (.sig, .car, .ban and the rest) without changing what opens them by
//! default; the person can still choose PrintCraft as the default there.
//!
//! Done by the app itself, for the current person only (no admin rights),
//! so it works for every way of installing, including the portable zip,
//! and repairs itself if the program moves.

use std::os::windows::ffi::OsStrExt;
use std::ptr::null;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};

const PROG_ID: &str = "PrintCraft.OlderProject";
const RRF_RT_REG_SZ: u32 = 0x0000_0002;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set(key: &str, name: Option<&str>, value: &str) -> bool {
    let key = wide(&format!("Software\\Classes\\{key}"));
    let name = name.map(wide);
    let data = wide(value);
    let r = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ref().map_or(null(), |n| n.as_ptr()),
            REG_SZ,
            data.as_ptr() as *const _,
            (data.len() * 2) as u32,
        )
    };
    r == 0
}

fn get(key: &str) -> Option<String> {
    let key = wide(&format!("Software\\Classes\\{key}"));
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            null(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut len,
        )
    };
    if r != 0 {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

/// Registers PrintCraft for the older extensions if it isn't already (or moved).
pub fn offer_for_older_projects() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe_s: String =
        String::from_utf16_lossy(&exe.as_os_str().encode_wide().collect::<Vec<_>>());
    // Builds run from the source tree aren't installed copies.
    if exe_s.contains("\\target\\debug\\") {
        return;
    }
    let command = format!("\"{exe_s}\" \"%1\"");
    let open_key = format!("{PROG_ID}\\shell\\open\\command");
    if get(&open_key).as_deref() == Some(command.as_str()) {
        return;
    }
    let exe_name = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "printcraft.exe".into());
    let app = format!("Applications\\{exe_name}");
    let mut ok = set(PROG_ID, None, "Older project (opens in PrintCraft)");
    ok &= set(
        &format!("{PROG_ID}\\DefaultIcon"),
        None,
        &format!("\"{exe_s}\",0"),
    );
    ok &= set(&open_key, None, &command);
    ok &= set(&app, Some("FriendlyAppName"), "PrintCraft");
    ok &= set(&format!("{app}\\shell\\open\\command"), None, &command);
    for ext in crate::kinds::Kind::legacy_extensions() {
        ok &= set(&format!(".{ext}\\OpenWithProgids"), Some(PROG_ID), "");
        ok &= set(
            &format!("{app}\\SupportedTypes"),
            Some(&format!(".{ext}")),
            "",
        );
    }
    // Tell Explorer the lists changed.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
    crate::gfx::log(if ok {
        "Added PrintCraft to \"Open with\" for older projects."
    } else {
        "Couldn't add PrintCraft to \"Open with\" for older projects."
    });
}
