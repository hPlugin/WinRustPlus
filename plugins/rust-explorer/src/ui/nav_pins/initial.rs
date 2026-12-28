use super::*;
use std::sync::mpsc::{self, Receiver};

pub(crate) const READY: u32 = WM_APP + 210;

struct Initial {
    known: Vec<pins::KnownFolder>,
    popular: Vec<(PathBuf, String)>,
}

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
    static WAITING: RefCell<Option<Receiver<Initial>>> = const { RefCell::new(None) };
    static POPULAR: RefCell<Vec<(PathBuf, String)>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn waiting() -> bool { WAITING.with_borrow(Option::is_some) }

pub(crate) fn begin(h: HWND) {
    if !crate::windows11() || h.is_null() || STARTED.replace(true) { return; }
    let (sender, receiver) = mpsc::channel();
    let hwnd = h as isize;
    let worker = std::thread::Builder::new().spawn(move || {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let known = pins::known_folders();
        // Same edit lock as pin/unpin. Import checks for an existing list again under the lock.
        pins::import_explorer_once(&known);
        let popular = quick_access::frequent(initialized).into_iter().map(|path| {
            let name = quick_access::folder_label(&path);
            (path, name)
        }).collect();
        if initialized { unsafe { CoUninitialize() }; }
        if sender.send(Initial { known, popular }).is_ok() {
            unsafe { PostMessageW(hwnd as HWND, READY, 0, 0); }
        }
    });
    if worker.is_ok() { WAITING.set(Some(receiver)); }
}

pub(crate) fn finish() {
    let Some(initial) = WAITING.with_borrow(|slot| slot.as_ref()?.try_recv().ok()) else { return };
    WAITING.set(None);
    KNOWN_FOLDERS.with(|known| { let _ = known.set(initial.known); });
    POPULAR.set(initial.popular);
    nav_refresh_pins();
}

pub(super) fn append(rows: &mut Vec<NavItem>) {
    if !crate::windows11() || !quick_access::allowed() { return; }
    let cloud = env::var_os("OneDrive").map(PathBuf::from);
    POPULAR.with_borrow(|popular| append_distinct(rows, popular, cloud.as_deref()));
}

fn append_distinct(rows: &mut Vec<NavItem>, popular: &[(PathBuf, String)], cloud: Option<&Path>) {
    let limit = rows.len() + 4;
    for (path, title) in popular {
        if rows.len() == limit { break; }
        if cloud.is_some_and(|p| pins::same_path(p, path)) || rows.iter().any(|r| pins::same_path(&r.path, path)) { continue; }
        rows.push(NavItem {
            title: title.clone(), path: path.clone(), glyph: "\u{E8B7}", cap: None, sec: None,
        });
    }
}

#[test]
fn popular_folders_leave_the_ordered_pins_intact_and_skip_duplicates() {
    let mut rows = vec![NavItem {
        title: "Work".into(), path: r"C:\Work".into(), glyph: "", cap: None, sec: None,
    }];
    let paths = [r"C:\work", r"C:\Cloud", r"C:\a", r"C:\b", r"C:\A", r"C:\c", r"C:\d", r"C:\e"].map(|raw| {
        let path = PathBuf::from(raw);
        let label = if raw == r"C:\b" { "Локальное имя".into() } else { pins::title(&path, &[]) };
        (path, label)
    });
    append_distinct(&mut rows, &paths, Some(Path::new(r"C:\cloud")));
    assert_eq!(rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["Work", "a", "Локальное имя", "c", "d"]);
}
