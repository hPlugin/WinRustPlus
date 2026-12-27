//! Independent of the desktop overlay. The preference belongs to the interactive user.
use crate::*;

const PREFS: &str = r"HKCU\Software\WinRust\Explorer";
const STYLE: &str = "Windows11Style";

#[derive(Clone, Copy)]
pub(crate) struct Choice {
    pub(crate) windows11: bool,
    pub(crate) folders: bool,
}

impl Choice {
    pub(crate) fn current() -> Self {
        init_soft();
        Self {
            windows11: reg_dword(PREFS, STYLE) != Some(0),
            folders: files_mode::enabled(),
        }
    }

    pub(crate) fn save(self) -> Result<String, String> {
        init()?;
        if self.folders && (!files_dir().join(FILES_EXE).is_file() || rx_installed()) {
            return Err(t!("Нужен отдельный файловый менеджер без замены рабочего стола.",
                "Install the standalone file manager and turn off desktop replacement first.", tw: "請先安裝獨立的檔案管理員並關閉桌面替代功能。").into());
        }
        let old = reg_dword(PREFS, STYLE);
        let style = u32::from(self.windows11);
        if old != Some(style) {
            reg_add_dword(PREFS, STYLE, style)?;
        }
        let binding = if self.folders { files_mode::enable() } else { restore() };
        if let Err(e) = binding {
            if old != Some(style) {
                match old {
                    Some(value) => reg_add_dword(PREFS, STYLE, value)?,
                    None => reg_del_val(PREFS, STYLE)?,
                }
            }
            return Err(e);
        }
        Ok(if self.folders {
            t!("Папки и диски открываются в WinRust+.", "Folders and drives now open in WinRust+.", tw: "現在會使用 WinRust+ 開啟資料夾與磁碟機。")
        } else {
            t!("WinRust+ работает отдельно.", "WinRust+ runs separately.", tw: "WinRust+ 以獨立模式執行。")
        }.into())
    }
}

pub(crate) fn restore() -> Result<(), String> {
    if files_mode::has_backup() || files_mode::enabled() {
        files_mode::disable()?;
    }
    Ok(())
}

pub(crate) fn restore_text() -> Result<String, String> {
    restore()?;
    Ok(t!("Прежние настройки открытия папок восстановлены.", "Previous folder settings restored.", tw: "已還原原本的資料夾開啟設定。").into())
}
