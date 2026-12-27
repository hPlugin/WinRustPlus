use crate::{sid_text, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
    Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
    System::Threading::{CreateMutexW, GetCurrentThread, OpenThreadToken, ReleaseMutex, WaitForSingleObject},
};

pub(super) struct Guard(HANDLE);

impl Guard {
    pub(super) fn acquire() -> Result<Self, String> {
        let name = wide(r"Global\WinRustPlus-FilesMode");
        let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        if !handle.is_null() {
            if matches!(unsafe { WaitForSingleObject(handle, 0) }, WAIT_OBJECT_0 | WAIT_ABANDONED) {
                return Ok(Self(handle));
            }
            unsafe { CloseHandle(handle) };
        }
        Err(t!("Привязки папок заняты", "Folder associations are busy", tw: "資料夾關聯忙碌中").into())
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

pub(super) fn wrong_user() -> String {
    t!("Проверьте учётную запись Windows для привязок папок", "Check the Windows account for folder associations", tw: "請檢查資料夾關聯的 Windows 帳戶").into()
}

fn thread_sid() -> Option<String> {
    let mut token = null_mut();
    let mut buf = [0usize; 32];
    let mut size = 0;
    unsafe {
        if OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) == 0 {
            return None;
        }
        let bytes = std::mem::size_of_val(&buf) as u32;
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), bytes, &mut size);
        CloseHandle(token);
        if ok == 0 || size > bytes || size < size_of::<TOKEN_USER>() as u32 {
            return None;
        }
        let sid = (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid.cast::<u8>();
        let offset = (sid as usize).checked_sub(buf.as_ptr() as usize)?;
        let len = (size as usize).checked_sub(offset)?;
        if len < 8 {
            return None;
        }
        Some(sid_text(std::slice::from_raw_parts(sid, len)))
    }
}

/// The installer may have been elevated by a different account. Restrict writes to the
/// desktop token and verify its SID against the session and the protected snapshot.
pub(super) fn as_owner<T>(sid: &str, action: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    winrust_common::launch::as_user(|| {
        if thread_sid().as_deref() != Some(sid) || !super::registry::exists(&format!(r"HKU\{sid}"))? {
            return Err(wrong_user());
        }
        action()
    }).ok_or_else(wrong_user)?
}

pub(super) fn notify() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_FLUSHNOWAIT};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_FLUSHNOWAIT, null(), null()) };
}
