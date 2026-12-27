use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, GetDriveTypeW, QueryDosDeviceW,
};
use winrust_common::reg;

pub(super) fn sync_roots() -> Vec<PathBuf> {
    const KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SyncRootManager";
    let mut roots = vec![];
    for id in reg::subkeys(KEY) {
        for (_, ty, value) in reg::values(&format!(r"{KEY}\{id}\UserSyncRoots")) {
            if let Some(path) = reg::text(ty, &value) {
                roots.push(PathBuf::from(path.to_lowercase()));
            }
        }
    }
    for key in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Ok(path) = std::env::var(key) {
            roots.push(PathBuf::from(path.to_lowercase()));
        }
    }
    roots
}

fn drive(dir: &Path, roots: &[PathBuf]) -> Option<u8> {
    let path = dir.to_str()?.to_lowercase();
    let mut parts = Path::new(&path).components();
    let Component::Prefix(prefix) = parts.next()? else { return None };
    let Prefix::Disk(letter) = prefix.kind() else { return None };
    if parts.next()? != Component::RootDir || parts.clone().next().is_none() {
        return None;
    }
    if path.len() > 512 || roots.iter().any(|root| Path::new(&path).starts_with(root)) {
        return None;
    }
    for part in parts {
        let Component::Normal(name) = part else { return None };
        let s = name.to_str()?;
        if s.contains(':') || s.ends_with(['.', ' ']) || s.starts_with("onedrive")
            || matches!(s, "dropbox" | "icloud drive" | "iclouddrive" | "google drive") {
            return None;
        }
    }
    Some(letter)
}

fn allowed(attrs: u32) -> bool {
    attrs & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_REPARSE_POINT
        | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS) == 0
}

/// Reject network mappings and SUBST before probing the path. Check ancestors from the root down.
pub(super) fn ordinary(dir: &Path, roots: &[PathBuf]) -> bool {
    let Some(letter) = drive(dir, roots) else { return false };
    let mut device = [0u16; 512];
    let drive = [letter as u16, b':' as u16, 0];
    let n = unsafe { QueryDosDeviceW(drive.as_ptr(), device.as_mut_ptr(), device.len() as u32) };
    if n == 0 || !String::from_utf16_lossy(&device[..n as usize]).starts_with(r"\Device\HarddiskVolume") {
        return false;
    }
    let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 { return false; }
    let ancestors: Vec<_> = dir.ancestors().collect();
    ancestors.iter().rev().all(|p| {
        std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && allowed(m.file_attributes()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefetch_rejects_nonlocal_syntax_and_cloud_roots() {
        let roots = [PathBuf::from(r"c:\sync")];
        for s in [r"\\server\share", r"\\?\C:\data", r"C:", r"C:\", r"X:relative", r"C:\a\..\b",
                  r"C:\Sync\A", r"C:\SYNC", r"C:\OneDrive - Work\Reports", r"C:\Dropbox\A", r"C:\a:stream"] {
            assert!(drive(Path::new(s), &roots).is_none(), "{s}");
        }
        assert_eq!(drive(Path::new(r"C:\Sync2\Отчёты"), &roots), Some(b'C'));
        for flag in [FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_OFFLINE,
                     FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS] {
            assert!(!allowed(0x10 | flag));
        }
        assert!(allowed(0x10));
    }
}
