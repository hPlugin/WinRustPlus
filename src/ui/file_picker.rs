//! Use the native accessible dialog for both the initial choice and later changes.
use super::*;
use crate::file_options::{Choice, restore_text};
use windows_sys::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDCBF_CANCEL_BUTTON,
    TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW, TDF_VERIFICATION_FLAG_CHECKED,
    TaskDialogIndirect,
};

const SAVE: i32 = 201;
const RESTORE: i32 = 202;
const MODERN: i32 = 301;
const ORIGINAL: i32 = 302;

fn notification(parent: HWND, message: &str, error: bool) {
    let icon = if error { MB_ICONERROR } else { MB_ICONINFORMATION };
    unsafe { MessageBoxW(parent, wide(message).as_ptr(), wide("WinRust+").as_ptr(), MB_OK | icon); }
}

enum Action {
    Save(Choice),
    Restore,
    Cancel,
}

fn choose(parent: HWND, initial: Choice, installing: bool) -> Action {
    let title = wide(t!("Проводник+", "Explorer+", tw: "檔案總管+"));
    let heading = wide(t!("Оформление файлового менеджера", "File manager style", tw: "檔案管理員樣式"));
    let body = wide(t!(
        "Выберите вид новых окон. Без галочки WinRust+ запускается отдельно. Рабочий стол и панель задач Windows останутся прежними.",
        "Choose the style for new windows. Leave the box unchecked to run separately. The Windows desktop and taskbar stay in place.", tw: "選擇新視窗的樣式。不勾選即可獨立執行。Windows 桌面與工作列會保持不變。"
    ));
    let check = wide(t!("Открывать папки и диски в WinRust+ вместо Проводника",
                        "Open folders and drives in WinRust+ by default", tw: "預設使用 WinRust+ 開啟資料夾與磁碟機"));
    let win = wide(t!("В стиле Windows 11", "Windows 11 style", tw: "Windows 11 樣式"));
    let classic = wide(t!("Классический WinRust+", "Classic WinRust+", tw: "經典 WinRust+"));
    let save = wide(if installing { t!("Продолжить", "Continue", tw: "繼續") } else { t!("Сохранить", "Save", tw: "儲存") });
    let restore = wide(t!("Вернуть Проводник Windows", "Restore Windows Explorer", tw: "還原 Windows 檔案總管"));
    let buttons = [
        TASKDIALOG_BUTTON { nButtonID: SAVE, pszButtonText: save.as_ptr() },
        TASKDIALOG_BUTTON { nButtonID: RESTORE, pszButtonText: restore.as_ptr() },
    ];
    let radios = [
        TASKDIALOG_BUTTON { nButtonID: MODERN, pszButtonText: win.as_ptr() },
        TASKDIALOG_BUTTON { nButtonID: ORIGINAL, pszButtonText: classic.as_ptr() },
    ];
    let mut flags = TDF_POSITION_RELATIVE_TO_WINDOW | TDF_ALLOW_DIALOG_CANCELLATION;
    if initial.folders { flags |= TDF_VERIFICATION_FLAG_CHECKED; }
    let cfg = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: parent,
        dwFlags: flags,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: title.as_ptr(),
        pszMainInstruction: heading.as_ptr(),
        pszContent: body.as_ptr(),
        cButtons: if installing || !files_mode::has_backup() { 1 } else { 2 },
        pButtons: buttons.as_ptr(),
        nDefaultButton: SAVE,
        cRadioButtons: radios.len() as u32,
        pRadioButtons: radios.as_ptr(),
        nDefaultRadioButton: if initial.windows11 { MODERN } else { ORIGINAL },
        pszVerificationText: check.as_ptr(),
        cxWidth: 310,
        ..unsafe { zeroed() }
    };
    let (mut button, mut radio, mut checked) = (0, 0, 0);
    if unsafe { TaskDialogIndirect(&cfg, &mut button, &mut radio, &mut checked) } < 0 {
        notification(parent, t!("Не удалось открыть настройки.", "Could not open settings.", tw: "無法開啟設定。"), true);
        return Action::Cancel;
    }
    match button {
        SAVE => Action::Save(Choice { windows11: radio == MODERN, folders: checked != 0 }),
        RESTORE => Action::Restore,
        _ => Action::Cancel,
    }
}

thread_local! { static PENDING_CHOICE: Cell<Option<Choice>> = const { Cell::new(None) }; }

pub(crate) fn settings(parent: HWND) {
    let installing = !files_dir().join(FILES_EXE).is_file();
    let initial = PENDING_CHOICE.get().unwrap_or_else(Choice::current);
    let result = match choose(parent, initial, installing) {
        Action::Save(c) if installing => {
            PENDING_CHOICE.set(Some(c));
            if let Some(i) = PLUGINS.iter().position(|p| p.name == "rust-explorer-app") {
                SELECTED[i].store(true, Relaxed);
            }
            return;
        }
        Action::Save(c) => c.save(),
        Action::Restore => restore_text(),
        Action::Cancel => return,
    };
    match result {
        Ok(s) => notification(parent, &s, false),
        Err(e) => notification(parent, &e, true),
    }
}

pub(super) fn begin(hwnd: HWND) {
    let (_, add) = diff();
    let adding = |name| add.iter().any(|&i| PLUGINS[i].name == name);
    let choice = if adding("rust-explorer-app") && !adding(RUST_EXPLORER) && !rx_installed() {
        let initial = PENDING_CHOICE.get().unwrap_or_else(Choice::current);
        let Action::Save(c) = choose(hwnd, initial, true) else { return };
        PENDING_CHOICE.set(None);
        Some(c)
    } else {
        None
    };
    let h = hwnd as isize;
    start(hwnd, STARTING, move || {
        let result = apply(h)?;
        if let Some(c) = choice { return Ok(format!("{result} {}", c.save()?)); }
        Ok(result)
    });
}
