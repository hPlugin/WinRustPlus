use super::*;

struct Selection {
    folder: PathBuf,
    index: Option<usize>,
}

thread_local! {
    static LAST: RefCell<Option<Selection>> = const { RefCell::new(None) };
}

pub(crate) fn reset() { LAST.set(None); }

/// Hover and scroll animations do not change the path or pane contents.
pub(super) fn selected(rows: &[NavItem], height: i32) -> Option<usize> {
    let is_recent = recent();
    ST.with(|state| {
        let state = state.try_borrow().ok()?;
        let folder = if is_recent { Path::new(RECENT) } else { &state.dir };
        LAST.with_borrow_mut(|last| {
            if let Some(hit) = last.as_ref().filter(|hit| hit.folder == folder) { return hit.index; }
            let modern = crate::windows11();
            let index = locate(rows, folder, modern);
            if let Some(i) = index.filter(|_| modern && height > 0) {
                let top = nav_top() + rows[..i].iter().map(nav_h).sum::<i32>();
                let bottom = top + nav_h(&rows[i]);
                let context = rows.iter().skip(i + 1).take(2).map(nav_h).sum::<i32>();
                let end = if bottom > height && bottom - top + context <= height { bottom + context } else { bottom };
                NAVSCROLL.set(reveal(NAVSCROLL.get(), height, top, end));
            }
            *last = Some(Selection { folder: folder.into(), index });
            index
        })
    })
}

fn reveal(offset: i32, height: i32, top: i32, bottom: i32) -> i32 {
    offset.max(bottom - height).min(top)
}

#[test]
fn reveal_moves_only_as_far_as_needed() {
    assert_eq!(reveal(0, 100, 120, 152), 52);
    assert_eq!(reveal(80, 100, 40, 72), 40);
    assert_eq!(reveal(25, 100, 40, 72), 25);
}

fn locate(rows: &[NavItem], folder: &Path, modern: bool) -> Option<usize> {
    let current = folder.to_string_lossy().to_lowercase();
    let mut best = None;
    let mut rank = (0, false);
    for (i, row) in rows.iter().enumerate() {
        if row.path.as_os_str().is_empty() { continue; }
        let root = row.path.to_string_lossy().to_lowercase();
        if !is_inside(&current, &root) { continue; }
        // A pinned folder represents itself. Its children belong to the drive in the tree.
        if modern && row.path.parent().is_some() && current.trim_end_matches('\\') != root.trim_end_matches('\\') {
            continue;
        }
        let key = (root.len(), row.glyph != FAVORITE_GLYPH);
        if key >= rank { best = Some(i); rank = key; }
    }
    if best.is_some() || !modern { return best; }
    if current.starts_with(r"\\") { return rows.iter().position(|row| crate::is_network(&row.path)); }
    if folder.is_absolute() { return rows.iter().position(|row| this_pc(&row.path)); }
    None
}

#[test]
fn exact_pin_then_drive_then_collapsed_computer() {
    let rows = [r"C:\Work", THIS_PC, r"C:\"].map(|p| NavItem {
        path: p.into(), title: String::new(), glyph: "", cap: None, sec: None,
    });
    let sub = Path::new(r"C:\Work\child");
    assert_eq!(locate(&rows, Path::new(r"c:\WORK"), true), Some(0));
    assert_eq!(locate(&rows, sub, true), Some(2));
    assert_eq!(locate(&rows[..2], sub, true), Some(1));
    assert_eq!(locate(&rows, sub, false), Some(0));
    assert_eq!(locate(&rows, Path::new(r"C:\Work2"), true), Some(2));
}
