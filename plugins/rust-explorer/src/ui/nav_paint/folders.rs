use super::*;
use std::os::windows::fs::MetadataExt;
use std::sync::mpsc::{self, Receiver};

pub(super) const READY: u32 = WM_APP + 211;
const CHILD: &str = "\u{E838}";

struct Pending {
    root: PathBuf,
    result: Receiver<Vec<NavItem>>,
}

thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
}

pub(super) fn expandable(row: &NavItem) -> bool {
    row.glyph == "\u{EDA2}" && DRIVES.with_borrow(|drives| {
        drives.iter().any(|d| d.icon == SIID_DRIVEFIXED && row.path == Path::new(&d.root))
    })
}

pub(super) fn child(row: &NavItem) -> bool { row.glyph == CHILD }

pub(super) fn expanded(rows: &[NavItem], i: usize) -> bool {
    rows.get(i + 1).is_some_and(child)
        || PENDING.with_borrow(|pending| pending.as_ref().is_some_and(|p| p.root == rows[i].path))
}

fn read(root: &Path) -> Vec<NavItem> {
    let Ok(items) = std::fs::read_dir(root) else { return Vec::new() };
    let hidden = crate::SHOW_HIDDEN.load(Relaxed);
    let system = crate::SHOW_SYSTEM.load(Relaxed);
    let mut children = Vec::new();
    for entry in items.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_dir() || crate::concealed(meta.file_attributes(), hidden, system) { continue; }
        children.push(NavItem {
            path: entry.path(), title: entry.file_name().to_string_lossy().into_owned(), glyph: CHILD, sec: None, cap: None,
        });
        if children.len() == 512 { break; }
    }
    children.sort_by_cached_key(|row| row.title.to_lowercase());
    children
}

fn changed(h: HWND) {
    cancel_nav_drag();
    selection::reset();
    NAVHOT.set(-1);
    unsafe { nav_scroll(h, 0); }
    nav_dirty();
}

fn collapse(rows: &mut Vec<NavItem>, i: usize) {
    let count = rows.iter().skip(i + 1).take_while(|row| child(row)).count();
    rows.drain(i + 1..i + 1 + count);
}

/// Only the drive arrow starts a local read. The drive name always opens the root.
pub(super) fn click(h: HWND, i: usize, x: i32) -> bool {
    if !crate::windows11() || x >= sc(36) { return false; }
    let Some((root, open)) = NAV.with_borrow(|rows| {
        let row = rows.get(i).filter(|row| expandable(row))?;
        Some((row.path.clone(), expanded(rows, i)))
    }) else { return false };
    if open {
        PENDING.set(None);
        NAV.with_borrow_mut(|rows| collapse(rows, i));
        changed(h);
    } else {
        let hwnd = h as isize;
        let (sender, result) = mpsc::channel();
        let path = root.clone();
        let worker = std::thread::Builder::new().spawn(move || {
            if sender.send(read(&path)).is_ok() { unsafe { PostMessageW(hwnd as HWND, READY, 0, 0); } }
        });
        if worker.is_ok() { PENDING.set(Some(Pending { root, result })); }
        nav_dirty();
    }
    true
}

pub(super) fn finish(h: HWND) {
    let Some(children) = PENDING.with_borrow(|p| p.as_ref()?.result.try_recv().ok()) else { return };
    let Some(done) = PENDING.take() else { return };
    NAV.with_borrow_mut(|rows| {
        if let Some(i) = rows.iter().position(|row| row.path == done.root && expandable(row)) {
            rows.splice(i + 1..i + 1, children);
        }
    });
    changed(h);
}

#[test]
fn collapse_preserves_the_next_drive_and_its_children() {
    let row = |title: &str, glyph| NavItem { title: title.into(), path: title.into(), glyph, sec: None, cap: None };
    let mut rows = vec![row("C", ""), row("Work", CHILD), row("Docs", CHILD), row("D", ""), row("Photos", CHILD)];
    collapse(&mut rows, 0);
    assert_eq!(rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["C", "D", "Photos"]);
}
