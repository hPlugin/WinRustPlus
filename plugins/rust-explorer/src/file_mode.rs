//! Standalone browser style and the default folder verb. Never enter desktop mode here.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub(crate) fn label() -> &'static str {
    if matches!(winrust_common::lang!(), winrust_common::Lang::Ru) { "Проводник+" } else { "Explorer+" }
}

pub(crate) fn caption(mut text: String) -> String {
    text.push_str(" — ");
    text.push_str(label());
    text
}

pub(crate) fn windows11() -> bool {
    static MODERN: OnceLock<bool> = OnceLock::new();
    !cfg!(test) && *MODERN.get_or_init(|| {
        let args = winrust_common::launch::args();
        for arg in args.skip(1) {
            match arg.as_str() {
                "--winrust" | "--desktop" => return false,
                "--windows11" => return true,
                _ => {}
            }
        }
        let standalone = std::env::current_exe().ok().is_some_and(|p| {
            p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(std::ffi::OsStr::new("rs-files.exe")))
        });
        standalone && winrust_common::reg::get_dword(r"HKCU\Software\WinRust\Explorer", "Windows11Style") != Some(0)
    })
}

fn folder(raw: &str) -> Option<PathBuf> {
    let path = raw.strip_suffix(r"\.").unwrap_or(raw);
    if path.is_empty() || path.contains('"') { return None; }
    let path = PathBuf::from(path);
    path.is_absolute().then_some(path)
}

fn open_native(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // Only the default verb was changed. Request the original verb explicitly.
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), crate::w("open").as_ptr(), path.as_ptr(),
            std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

fn launch(path: &Path) -> std::io::Result<bool> {
    let mut child = std::process::Command::new(std::env::current_exe()?)
        .arg("--new-window").arg(path).spawn()?;
    // A native child may fail during initialization. No watchdog remains after startup.
    let until = Instant::now() + Duration::from_secs(4);
    while Instant::now() < until {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.success()),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => break,
        }
    }
    Ok(true)
}

pub(super) fn handle_verb() -> bool {
    let mut args = winrust_common::launch::args().skip(1);
    if args.next().as_deref() != Some("--open-folder") { return false; }
    if let Some(path) = args.next().as_deref().and_then(folder) {
        if !launch(&path).unwrap_or(false) { open_native(&path); }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_the_shell_guard_without_losing_drive_roots() {
        for p in [r"C:\", r"D:\Два слова", r"C:\One, Two", r"\\server\share\A"] {
            assert_eq!(folder(&format!(r"{p}\.")).as_deref(), Some(Path::new(p)));
        }
        for p in ["", "--desktop", r"relative\.", "C:", "file\""] {
            assert!(folder(p).is_none());
        }
    }
}
