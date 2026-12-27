//! Opt-in default verb for physical folders and drives. The built-in Open verb,
//! virtual shell folders, taskbar, desktop and shell configuration remain intact.
mod context;
mod plan;
mod registry;

use context::{Guard, as_owner, notify, wrong_user};
use plan::{CLASSES, LABEL, Snapshot, VERB, Value, restore_if_owned, text};
use registry::{exists, read, remove_empty, write};
use super::{FILES_EXE, files_dir, rx_installed, session, task_sid};

fn handler() -> Value {
    text(&plan::command(&files_dir().join(FILES_EXE).to_string_lossy()))
}

fn conflict(key: &str) -> String {
    format!("{} · {key}", t!("Привязка папки уже изменена", "Folder association has already changed", tw: "資料夾關聯已變更"))
}

struct Binding {
    shell: String,
    verb: String,
    command: String,
}

impl Binding {
    fn new(sid: &str, class: &str) -> Self {
        let shell = format!(r"HKU\{sid}\Software\Classes\{class}\shell");
        let verb = format!(r"{shell}\{VERB}");
        let command = format!(r"{verb}\command");
        Self { shell, verb, command }
    }

    fn original(&self) -> Result<Option<Value>, String> {
        let value = read(&self.shell)?;
        let points_here = value.as_ref().and_then(|(ty, bytes)| winrust_common::reg::text(*ty, bytes))
            .is_some_and(|s| s.trim().eq_ignore_ascii_case(VERB));
        if points_here || exists(&self.verb)? {
            return Err(conflict(&self.verb));
        }
        Ok(value)
    }

    fn active(&self) -> Result<bool, String> {
        Ok(read(&self.shell)? == Some(text(VERB))
            && read(&self.command)? == Some(handler())
            && super::reg_get(&self.command, "DelegateExecute")?.is_none())
    }

    fn install(&self, before: &Option<Value>) -> Result<(), String> {
        if self.original()? != *before {
            return Err(conflict(&self.shell));
        }
        write(&self.verb, Some(&text(LABEL)))?;
        write(&self.command, Some(&handler()))?;
        if read(&self.shell)? != *before {
            return Err(conflict(&self.shell));
        }
        write(&self.shell, Some(&text(VERB)))?;
        if !self.active()? {
            return Err(conflict(&self.command));
        }
        Ok(())
    }

    fn restore(&self, before: &Option<Value>) -> Result<(), String> {
        if restore_if_owned(read(&self.shell)?.as_ref(), &text(VERB)) {
            write(&self.shell, before.as_ref())?;
        }
        for (key, ours) in [(&self.command, handler()), (&self.verb, text(LABEL))] {
            if restore_if_owned(read(key)?.as_ref(), &ours) {
                write(key, None)?;
            }
            remove_empty(key)?;
        }
        Ok(())
    }
}

fn active(sid: &str) -> bool {
    files_dir().join(FILES_EXE).is_file()
        && CLASSES.iter().all(|class| Binding::new(sid, class).active() == Ok(true))
}

pub(crate) fn enabled() -> bool {
    registry::load().ok().flatten().is_some_and(|s| s.sid == task_sid() && active(&s.sid))
}

pub(crate) fn has_backup() -> bool {
    !matches!(registry::load(), Ok(None))
}

fn owner() -> Result<&'static str, String> {
    let sid = &session::init()?.sid;
    if !winrust_common::reg::valid_sid(sid) {
        return Err(wrong_user());
    }
    Ok(sid)
}

fn restore(snapshot: &Snapshot) -> Result<(), String> {
    let sid = &snapshot.sid;
    let result = as_owner(sid, || {
        let errors: Vec<_> = CLASSES.iter().zip(&snapshot.original)
            .filter_map(|(class, before)| Binding::new(sid, class).restore(before).err())
            .collect();
        if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
    });
    notify();
    result?;
    registry::forget()
}

pub(crate) fn enable() -> Result<(), String> {
    let _guard = Guard::acquire()?;
    let sid = owner()?;
    if rx_installed() || !files_dir().join(FILES_EXE).is_file() {
        return Err(t!("Нужна отдельная установка WinRust+ Файлы", "Install WinRust+ Files in standalone mode first", tw: "請先安裝獨立版 WinRust+ 檔案管理員").into());
    }
    if let Some(snapshot) = registry::load()? {
        if snapshot.sid != sid {
            return Err(wrong_user());
        }
        if active(sid) {
            return Ok(());
        }
        restore(&snapshot)?;
        return Err(t!("Предыдущая привязка отменена. Повторите включение.", "Previous binding reverted. Enable again.", tw: "已還原先前的關聯。請重新啟用。").into());
    }
    let bindings = CLASSES.map(|class| Binding::new(sid, class));
    let original = as_owner(sid, || {
        for class in CLASSES {
            let machine = format!(r"HKLM\Software\Classes\{class}\shell\{VERB}");
            if exists(&machine)? {
                return Err(conflict(&machine));
            }
        }
        Ok([bindings[0].original()?, bindings[1].original()?])
    })?;
    let snapshot = Snapshot { sid: sid.into(), original };
    registry::save(&snapshot)?;
    let result = as_owner(sid, || {
        for (binding, before) in bindings.iter().zip(&snapshot.original) {
            binding.install(before)?;
        }
        Ok(())
    });
    if let Err(error) = result {
        return match restore(&snapshot) {
            Ok(()) => Err(error),
            Err(undo) => Err(format!("{error}\n{undo}")),
        };
    }
    notify();
    Ok(())
}

pub(crate) fn disable() -> Result<(), String> {
    let _guard = Guard::acquire()?;
    let Some(snapshot) = registry::load()? else { return Ok(()) };
    if snapshot.sid != owner()? {
        return Err(wrong_user());
    }
    restore(&snapshot)
}
