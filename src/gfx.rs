//! How the window is drawn, and getting past graphics drivers that crash.
//!
//! Some graphics drivers crash the whole program while the window is being
//! set up (an older Intel Vulkan driver did, on a Windows 10 laptop). A crash
//! inside a driver can't be caught, so instead:
//!
//! - Windows never uses Vulkan: Direct3D 12 first, then OpenGL.
//! - If there's no working graphics chip, drawing falls back to software
//!   (Windows' WARP, or llvmpipe on Linux), which is slower but works anywhere.
//! - A note is written just before the window opens and removed once it has
//!   drawn. If a start finds the note, the last start crashed, so it switches
//!   to software drawing and remembers that.
//! - On Windows a small watcher process starts PrintCraft and waits until the
//!   window has drawn, so the very first start already recovers.
//!
//! `startup.log` in the data folder records each start: the graphics chip,
//! its driver, and what happened. Settings > Troubleshooting can switch
//! software drawing on or off. `PRINTCRAFT_GRAPHICS=software|auto` overrides
//! both, and `WGPU_BACKEND` still picks a backend for testing.

use std::io::Write;
use std::path::PathBuf;

use eframe::egui_wgpu::{WgpuSetup, wgpu};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// The graphics chip, falling back to software if there is none.
    Auto,
    /// Software only: slower, but doesn't depend on the graphics driver.
    Software,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Software => "software",
        }
    }

    fn parse(s: &str) -> Option<Mode> {
        match s.trim() {
            "auto" => Some(Mode::Auto),
            "software" | "safe" => Some(Mode::Software),
            _ => None,
        }
    }
}

const ENV: &str = "PRINTCRAFT_GRAPHICS";
/// Set on the copy that the Windows watcher starts.
#[cfg(target_os = "windows")]
const WATCHED_ENV: &str = "PRINTCRAFT_WATCHED";

fn file(name: &str) -> Option<PathBuf> {
    crate::platform::data_dir().map(|d| d.join(name))
}

fn starting_note() -> Option<PathBuf> {
    file("graphics-starting")
}

/// The choice saved in Settings.
pub fn saved() -> Mode {
    file("graphics.txt")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| Mode::parse(&s))
        .unwrap_or(Mode::Auto)
}

pub fn save(mode: Mode) {
    if let Some(p) = file("graphics.txt") {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, mode.name());
    }
}

/// Add a line to startup.log, keeping the file small.
pub fn log(line: &str) {
    let Some(p) = file("startup.log") else { return };
    let _ = p.parent().map(std::fs::create_dir_all);
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 64 * 1024)
        && let Ok(old) = std::fs::read_to_string(&p)
    {
        let keep = old
            .lines()
            .skip(old.lines().count() / 2)
            .collect::<Vec<_>>()
            .join("\n");
        let _ = std::fs::write(&p, keep + "\n");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)
    {
        let _ = writeln!(f, "[{}] {line}", crate::platform::now_ms() / 1000);
    }
}

pub fn log_path() -> Option<PathBuf> {
    file("startup.log")
}

/// The last lines of startup.log, for problem reports.
pub fn log_tail(lines: usize) -> String {
    let text = file("startup.log")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// How to draw this time: the environment variable, else the saved choice,
/// switching to software if the last start crashed while opening the window.
pub fn choose() -> Mode {
    if let Some(m) = std::env::var(ENV).ok().and_then(|v| Mode::parse(&v)) {
        return m;
    }
    let mode = saved();
    if mode == Mode::Auto && starting_note().is_some_and(|p| p.exists()) {
        log("The last start closed before its window appeared; switching to software drawing.");
        save(Mode::Software);
        return Mode::Software;
    }
    mode
}

/// Set up drawing for `mode`.
pub fn configure(options: &mut eframe::NativeOptions, mode: Mode) {
    let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup else {
        return;
    };
    if cfg!(target_os = "windows") {
        setup.instance_descriptor.backends =
            wgpu::Backends::from_env().unwrap_or(wgpu::Backends::DX12 | wgpu::Backends::GL);
    }
    // Only ask for what the chip has (very old chips stop short of 8192).
    let base = setup.device_descriptor.clone();
    setup.device_descriptor = std::sync::Arc::new(move |adapter: &wgpu::Adapter| {
        let mut d = base(adapter);
        d.required_limits.max_texture_dimension_2d = d
            .required_limits
            .max_texture_dimension_2d
            .min(adapter.limits().max_texture_dimension_2d);
        d
    });
    if mode == Mode::Auto && !cfg!(target_os = "windows") {
        return;
    }
    setup.native_adapter_selector = Some(std::sync::Arc::new(
        move |adapters: &[wgpu::Adapter], surface: Option<&wgpu::Surface<'_>>| {
            let usable: Vec<&wgpu::Adapter> = adapters
                .iter()
                .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                .collect();
            let software = |a: &&wgpu::Adapter| a.get_info().device_type == wgpu::DeviceType::Cpu;
            // Graphics chips first (Direct3D before OpenGL, as listed), software last.
            let pick = match mode {
                Mode::Auto => usable
                    .iter()
                    .find(|a| !software(a))
                    .or_else(|| usable.iter().find(|a| software(a))),
                Mode::Software => usable
                    .iter()
                    .find(|a| software(a))
                    .or_else(|| usable.first()),
            };
            let list = adapters.iter().map(describe).collect::<Vec<_>>().join("; ");
            match pick {
                Some(a) => {
                    log(&format!(
                        "Drawing with {} ({} mode). Available: {list}",
                        describe(a),
                        mode.name()
                    ));
                    Ok((*a).clone())
                }
                None => {
                    log(&format!(
                        "No way to draw the window was found. Available: {list}"
                    ));
                    Err(format!(
                        "No graphics adapter could draw the window ({list})"
                    ))
                }
            }
        },
    ));
}

fn describe(a: &wgpu::Adapter) -> String {
    let i = a.get_info();
    format!(
        "{} [{:?}, {:?}, driver {} {}]",
        i.name, i.backend, i.device_type, i.driver, i.driver_info
    )
}

/// Just before the window opens.
pub fn starting(mode: Mode) {
    log(&format!(
        "PrintCraft {} starting on {} {}, {} drawing.",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        mode.name()
    ));
    if let Some(p) = starting_note() {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, mode.name());
    }
    // For testing the recovery (CI): act like a driver that crashes.
    if mode == Mode::Auto && std::env::var_os("PRINTCRAFT_TEST_CRASH").is_some() {
        std::process::abort();
    }
}

/// Once the window has drawn a few times.
pub fn started() {
    if let Some(p) = starting_note() {
        let _ = std::fs::remove_file(p);
    }
    log("The window is up.");
}

/// For testing (CI): close once the window is up.
pub fn quit_when_up() -> bool {
    std::env::var_os("PRINTCRAFT_TEST_QUIT").is_some()
}

/// Windows: start PrintCraft as a watched copy and stay until its window has
/// drawn. If it closes before that, start it again with software drawing.
/// Returns the exit code to use, or None to carry on in this process.
#[cfg(target_os = "windows")]
pub fn watch() -> Option<i32> {
    use std::process::Command;
    use std::time::{Duration, Instant};
    if std::env::var_os(WATCHED_ENV).is_some() || std::env::var_os(ENV).is_some() {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let note = starting_note()?;
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    // Let the watched copy bring its window to the front.
    allow_foreground();
    let launch = |software: bool| {
        let mut c = Command::new(&exe);
        c.args(&args).env(WATCHED_ENV, "1");
        if software {
            c.env(ENV, "software");
        }
        c.spawn()
    };
    let mut child = launch(false).ok()?;
    let mut retried = false;
    let mut began = Instant::now();
    // The watched copy writes the note as it starts and removes it once its
    // window has drawn; until the note shows up, nothing is known yet.
    let mut seen = false;
    loop {
        std::thread::sleep(Duration::from_millis(150));
        seen |= note.exists();
        match child.try_wait() {
            Ok(Some(status)) => {
                if note.exists() && !retried && saved() == Mode::Auto {
                    log(&format!(
                        "The window didn't appear ({status}); trying again with software drawing."
                    ));
                    save(Mode::Software);
                    let _ = std::fs::remove_file(&note);
                    retried = true;
                    seen = false;
                    began = Instant::now();
                    allow_foreground();
                    child = launch(true).ok()?;
                    continue;
                }
                if note.exists() {
                    log(&format!(
                        "The window didn't appear with software drawing either ({status})."
                    ));
                }
                return Some(status.code().unwrap_or(1));
            }
            // Drawn, or the note can't be written here: leave it running.
            Ok(None) if seen && !note.exists() => return Some(0),
            Ok(None) if !seen && began.elapsed() > Duration::from_secs(5) => return Some(0),
            Ok(None) if began.elapsed() > Duration::from_secs(300) => return Some(0),
            Ok(None) => {}
            Err(_) => return Some(1),
        }
    }
}

/// A window opened by a process this one started may otherwise stay behind
/// File Explorer instead of coming to the front.
#[cfg(target_os = "windows")]
fn allow_foreground() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process_id: u32) -> i32;
    }
    const ASFW_ANY: u32 = u32::MAX;
    // SAFETY: a plain Win32 call with no pointers.
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
    }
}

#[cfg(test)]
mod tests {
    use super::Mode;

    #[test]
    fn mode_names_round_trip() {
        for m in [Mode::Auto, Mode::Software] {
            assert_eq!(Mode::parse(m.name()), Some(m));
        }
        assert_eq!(Mode::parse("safe"), Some(Mode::Software));
        assert_eq!(Mode::parse("vulkan"), None);
    }
}
