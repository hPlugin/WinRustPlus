use super::plan::{Snapshot, Value};
use crate::{reg_del_val, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows_sys::Win32::System::Registry::*;
use winrust_common::reg;

const JOURNAL: &str = r"HKLM\SOFTWARE\WinRustPlus\FilesMode";

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn parts(key: &str) -> (HKEY, &str) {
    match key.strip_prefix("HKLM\\") {
        Some(path) => (HKEY_LOCAL_MACHINE, path),
        None => (HKEY_USERS, key.strip_prefix("HKU\\").expect("absolute per-user key")),
    }
}

fn error(key: &str, rc: u32) -> String {
    format!("{key}: {}", std::io::Error::from_raw_os_error(rc as i32))
}

fn open(key: &str) -> Result<Option<Key>, String> {
    let (root, path) = parts(key);
    let mut handle = null_mut();
    match unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_QUERY_VALUE, &mut handle) } {
        0 => Ok(Some(Key(handle))),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        rc => Err(error(key, rc)),
    }
}

pub(super) fn exists(key: &str) -> Result<bool, String> {
    Ok(open(key)?.is_some())
}

pub(super) fn read(key: &str) -> Result<Option<Value>, String> {
    let Some(handle) = open(key)? else { return Ok(None) };
    let (mut kind, mut bytes) = (0, 0);
    match unsafe { RegQueryValueExW(handle.0, null(), null(), &mut kind, null_mut(), &mut bytes) } {
        0 => {}
        ERROR_FILE_NOT_FOUND => return Ok(None),
        rc => return Err(error(key, rc)),
    }
    let limit = if key == JOURNAL { 256 * 1024 } else { 64 * 1024 };
    if bytes > limit {
        return Err(error(key, 234));
    }
    let mut data = vec![0u8; bytes.max(1) as usize];
    let rc = unsafe { RegQueryValueExW(handle.0, null(), null(), &mut kind, data.as_mut_ptr(), &mut bytes) };
    if rc != 0 {
        return Err(error(key, rc));
    }
    data.truncate(bytes as usize);
    Ok(Some((kind, data)))
}

pub(super) fn write(key: &str, value: Option<&Value>) -> Result<(), String> {
    match value {
        Some((kind, data)) => reg::set_value(key, "", *kind, data).map_err(|rc| error(key, rc))?,
        None => reg_del_val(key, "")?,
    }
    if read(key)?.as_ref() != value {
        return Err(error(key, 13));
    }
    Ok(())
}

/// Never remove a tree. A later extension may have attached its own values or subkeys.
pub(super) fn remove_empty(key: &str) -> Result<(), String> {
    let Some(handle) = open(key)? else { return Ok(()) };
    let (mut children, mut values) = (0, 0);
    let rc = unsafe {
        RegQueryInfoKeyW(handle.0, null_mut(), null_mut(), null(), &mut children, null_mut(), null_mut(),
            &mut values, null_mut(), null_mut(), null_mut(), null_mut())
    };
    if rc != 0 {
        return Err(error(key, rc));
    }
    if children != 0 || values != 0 {
        return Ok(());
    }
    drop(handle);
    let (root, path) = parts(key);
    match unsafe { RegDeleteKeyW(root, wide(path).as_ptr()) } {
        0 | ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
        rc => Err(error(key, rc)),
    }
}

pub(super) fn load() -> Result<Option<Snapshot>, String> {
    match read(JOURNAL)? {
        None => Ok(None),
        Some((REG_BINARY, data)) => Snapshot::decode(&data)
            .filter(|s| reg::valid_sid(&s.sid))
            .map(Some)
            .ok_or_else(|| error(JOURNAL, 13)),
        _ => Err(error(JOURNAL, 13)),
    }
}

/// Keep both preimages and their owner in a single admin-only registry value.
pub(super) fn save(snapshot: &Snapshot) -> Result<(), String> {
    write(JOURNAL, Some(&(REG_BINARY, snapshot.encode())))?;
    let handle = open(JOURNAL)?.ok_or_else(|| error(JOURNAL, 2))?;
    let rc = unsafe { RegFlushKey(handle.0) };
    if rc == 0 { Ok(()) } else { Err(error(JOURNAL, rc)) }
}

pub(super) fn forget() -> Result<(), String> {
    write(JOURNAL, None)?;
    remove_empty(JOURNAL)
}
