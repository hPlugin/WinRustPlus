//! Read the same ordered folder items as the Windows Home namespace. The caller owns a background STA.
use super::*;
use winrust_common::reg::get_dword;

pub(super) fn allowed() -> bool {
    recent_allowed() && get_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer", "ShowFrequent") != Some(0)
}

pub(super) fn frequent(shell: bool) -> Vec<PathBuf> {
    if !allowed() { return Vec::new(); }
    let candidates = if shell { home_folders() } else { None };
    let pinned = if candidates.is_some() { crate::explorer_pins::pinned_folders() } else { Vec::new() };
    candidates.unwrap_or_else(|| crate::folders::popular(Path::new(""))).into_iter()
        .filter_map(|path| pins::normalize(&path))
        .filter(|p| p.parent().is_some() && !crate::finding::remote(p))
        .filter(|p| !pinned.iter().any(|pin| pins::same_path(pin, p)) && p.is_dir())
        .take(32)
        .collect()
}

/// Only called on the STA worker, after rejecting remote and missing folders.
pub(super) fn folder_label(path: &Path) -> String {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut info: crate::SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        crate::SHGetFileInfoW(wide.as_ptr(), 0, &mut info, size_of::<crate::SHFILEINFOW>() as u32, crate::SHGFI_DISPLAYNAME)
    };
    let raw = info.szDisplayName;
    if ok == 0 || raw[0] == 0 { return pins::title(path, &[]); }
    let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    String::from_utf16_lossy(&raw[..end])
}

fn home_folders() -> Option<Vec<PathBuf>> {
    use windows::Win32::{
        System::Com::{CoTaskMemFree, IBindCtx},
        UI::Shell::{BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH},
    };
    unsafe {
        let home: IShellItem = SHCreateItemFromParsingName(windows::core::PCWSTR(w(crate::HOME).as_ptr()), None::<&IBindCtx>).ok()?;
        let items: IEnumShellItems = home.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems).ok()?;
        let mut paths = Vec::new();
        for _ in 0..128 {
            let mut next = [None];
            let mut count = 0;
            items.Next(&mut next, Some(&mut count)).ok()?;
            let Some(item) = next[0].take() else { break };
            let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else { continue };
            let path = PathBuf::from(wstr(name.0));
            CoTaskMemFree(Some(name.0 as *const _));
            paths.push(path);
        }
        Some(paths)
    }
}

/// A leftover OneDrive directory alone does not mean Explorer has a visible sync root.
pub(super) fn cloud_visible(folder: &Path) -> bool {
    use winrust_common::reg::{get_text, subkeys};
    const CLASS: &str = r"HKCU\Software\Classes\CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}";
    const ACCOUNTS: &str = r"HKCU\Software\Microsoft\OneDrive\Accounts";
    match get_dword(CLASS, "System.IsPinnedToNameSpaceTree") {
        Some(visible) => visible != 0,
        None => subkeys(ACCOUNTS).iter().any(|account| {
            get_text(&format!(r"{ACCOUNTS}\{account}"), "UserFolder").is_some_and(|p| pins::same_path(folder, Path::new(&p)))
        }),
    }
}
