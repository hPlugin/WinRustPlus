use super::*;
use std::time::{Duration, Instant};
#[path = "search_labels.rs"]
mod search_labels;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus;

unsafe fn field(dc: HDC, rect: RECT, search: bool, focused: bool, hover: bool) {
    let base = if focused { pill() } else { light_surface(253, pill()) };
    if hover || focused {
        fill(dc, rect, mix(pal().bg, pal().dim, 0.18), sc(9));
        fill(dc, rc(rect.left + 1, rect.top + 1, rect.right - 1, rect.bottom - 1), base, sc(8));
    } else {
        fill(dc, rect, base, sc(8));
    }
    if focused {
        fill(dc, rc(rect.left + sc(3), rect.bottom - sc(2), rect.right - sc(3), rect.bottom), pal().accent, sc(2));
    }
    if search {
        let prev = SelectObject(dc, kept_font(11, 400, winrust_common::style::icon_face()) as HFONT);
        let x = rect.right - sc(34);
        text(dc, "\u{E721}", rc(x, rect.top, x + sc(29), rect.bottom), pal().text, DT_CENTER);
        SelectObject(dc, prev);
    } else {
        symbols::monitor(dc, rect, focused);
    }
}

unsafe fn scope(dc: HDC, chip: Option<&(String, i32)>, r: RECT) -> i32 {
    SCOPE_RECT.set(rc(0, 0, 0, 0));
    let Some((label, width)) = chip else { return r.right - sc(36) };
    let width = chip_width(r.right - r.left, *width);
    let area = rc(r.right - width - sc(34), r.top + sc(4), r.right - sc(34), r.bottom - sc(4));
    SCOPE_RECT.set(area);
    let bg = mix(pill(), pal().accent, 0.10);
    fill(dc, area, bg, sc(8));
    glow(dc, SCOPE, area, bg, pal().active, sc(8), HOT.get() == SCOPE);
    let (font, caption) = if width < sc(55) {
        (kept_font(10, 400, winrust_common::style::icon_face()), "\u{E70D}")
    } else {
        (kept_font(12, 400, ui_face()), label.as_str())
    };
    let old = SelectObject(dc, font as HFONT);
    text(dc, caption, area, pal().accent, DT_CENTER);
    SelectObject(dc, old);
    area.left - sc(8)
}

fn first_part(widths: &[i32], width: i32, gap: i32, ellipsis: i32) -> usize {
    if widths.len() <= 1 { return 0; }
    let mut total = widths.iter().sum::<i32>() + gap * widths.len().saturating_sub(1) as i32;
    if total <= width { return 0; }
    for (i, part) in widths.iter().enumerate() {
        total -= part + gap;
        if total + ellipsis + gap <= width || i + 2 >= widths.len() { return i + 1; }
    }
    0
}

struct Address {
    path: PathBuf,
    dpi: u32,
    created: Instant,
    labels: Vec<(String, PathBuf)>,
    widths: Vec<i32>,
    dots: i32,
    shortcut: bool,
}

impl Address {
    unsafe fn prepare(dc: HDC, dir: &Path) -> Self {
        let measure = |s: &str| {
            let mut r = RECT::default();
            DrawTextW(dc, w(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            r.right + sc(16)
        };
        let mut labels = crumbs_of(dir);
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        for (name, path) in &mut labels {
            if path.parent().is_none() && name.ends_with(':') {
                let volume = drive_text(&path.to_string_lossy(), 0);
                if !volume.is_empty() { *name = volume; }
            }
            if let Some(home) = &home {
                if Some(path.as_path()) == home.parent() && name.eq_ignore_ascii_case("Users") {
                    *name = t!("Пользователи", "Users", tw: "使用者").into();
                } else if path.parent() == Some(home.as_path()) && name.eq_ignore_ascii_case("Desktop") {
                    *name = t!("Рабочий стол", "Desktop", tw: "桌面").into();
                }
            }
        }
        let shortcut = crate::finding::drive_of(dir).is_some();
        let dots = sc(33);
        let mut widths: Vec<_> = labels.iter().map(|(name, _)| measure(name)).collect();
        if shortcut {
            labels.insert(0, ("…".into(), PathBuf::from(THIS_PC)));
            widths.insert(0, dots);
        }
        Self { path: dir.into(), dpi: DPI_GEN.get(), created: Instant::now(), labels, widths, dots, shortcut }
    }
}

thread_local! {
    static ADDRESS: RefCell<Option<Address>> = const { RefCell::new(None) };
}

unsafe fn crumbs(dc: HDC, dir: &Path, area: RECT) {
    ADDRESS.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|a| a.path != dir || a.dpi != DPI_GEN.get()
            || a.created.elapsed() > Duration::from_secs(5)) {
            *cache = Some(Address::prepare(dc, dir));
        }
        let Some(a) = cache.as_ref() else { return };
        let mut x = area.left + sc(40);
        let right = area.right - sc(6);
        let gap = sc(24);
        let arrow = kept_font(11, 400, winrust_common::style::icon_face()) as HFONT;
        let chevron = |x: i32| {
            let prev = SelectObject(dc, arrow);
            text(dc, "\u{E76C}", rc(x, area.top, x + gap, area.bottom), pal().text, DT_CENTER);
            SelectObject(dc, prev);
        };
        if right - x >= sc(165) {
            chevron(x);
            x += gap;
        }
        // The ellipsis is itself a path shortcut. It directly precedes the next label.
        let room = right - x + if a.shortcut { gap } else { 0 };
        let start = first_part(&a.widths, room, gap, a.dots);
        let mut n = 0;
        CRUMBS.with_borrow_mut(|boxes| {
            for i in start.saturating_sub(1)..a.labels.len() {
                let (label, path) = &a.labels[i];
                let shortcut = i < start || (a.shortcut && i == 0);
                let width = if shortcut { a.dots } else { a.widths[i] };
                let r = rc(x, area.top + sc(3), (x + width).min(right), area.bottom - sc(3));
                if r.right <= r.left { break; }
                let key = CRUMB + n as i32;
                glow(dc, key, r, pill(), pal().hover, sc(7), HOT.get() == key);
                if shortcut {
                    let old = SelectObject(dc, arrow);
                    text(dc, "\u{E712}", r, pal().text, DT_CENTER);
                    SelectObject(dc, old);
                } else {
                    text(dc, label, r, light_surface(27, pal().text), DT_CENTER);
                }
                if let Some((rect, target)) = boxes.get_mut(n) {
                    *rect = r;
                    if target != path { target.clone_from(path); }
                } else {
                    boxes.push((r, path.clone()));
                }
                n += 1;
                x = r.right;
                if !shortcut && x + gap <= right {
                    chevron(x);
                    x += gap;
                }
            }
            boxes.truncate(n);
        });
    });
}

pub(crate) unsafe fn paint_fields(dc: HDC, hwnd: HWND, edit: HWND, dir: &Path, l: &Layout) {
    let focused = !edit.is_null() && GetFocus() == edit;
    let searching = focused && asking();
    let address = focused && !asking();
    field(dc, l.pill, false, address, false);
    field(dc, l.search, true, searching, HOT.get() == SEARCH);
    let old = SelectObject(dc, kept_font(14, 400, ui_face()) as HFONT);
    if address { CRUMBS.with_borrow_mut(Vec::clear); } else { crumbs(dc, dir, l.pill); }
    search_labels::paint(dc, hwnd, dir, l.search, searching);
    SelectObject(dc, old);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_hides_only_leading_components() {
        assert_eq!(first_part(&[], 50, 20, 20), 0);
        assert_eq!(first_part(&[250], 90, 20, 20), 0);
        assert_eq!(first_part(&[20, 40, 35, 60], 150, 15, 20), 2);
        assert_eq!(first_part(&[35, 40, 60], 155, 10, 20), 0);
        assert_eq!(first_part(&[35, 40, 60], 140, 10, 20), 1);
        assert_eq!(first_part(&[35, 40, 60], 78, 10, 20), 2);
    }
}
