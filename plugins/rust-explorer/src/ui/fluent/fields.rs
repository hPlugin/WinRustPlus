use super::*;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus;

unsafe fn field(dc: HDC, rect: RECT, search: bool, focused: bool, hover: bool) {
    let edge = mix(pal().bg, pal().dim, if hover { 0.22 } else { 0.035 });
    fill(dc, rect, edge, sc(10));
    fill(dc, rc(rect.left + 1, rect.top + 1, rect.right - 1, rect.bottom - 1), pill(), sc(9));
    if focused {
        fill(dc, rc(rect.left + sc(3), rect.bottom - sc(2), rect.right - sc(3), rect.bottom), pal().accent, sc(2));
    }
    let prev = SelectObject(dc, kept_font(if search { 12 } else { 16 }, 400, winrust_common::style::icon_face()) as HFONT);
    let x = if search { rect.right - sc(34) } else { rect.left + sc(6) };
    text(dc, if search { "\u{E721}" } else { "\u{E770}" }, rc(x, rect.top, x + sc(29), rect.bottom),
        if focused { pal().text } else { pal().dim }, DT_CENTER);
    SelectObject(dc, prev);
}

unsafe fn scope(dc: HDC, hwnd: HWND, dir: &Path, r: RECT) -> i32 {
    SCOPE_RECT.set(rc(0, 0, 0, 0));
    let Some((label, width)) = scope_chip_metrics(hwnd, dir) else { return r.right - sc(36) };
    let width = chip_width(r.right - r.left, width);
    let area = rc(r.right - width - sc(34), r.top + sc(4), r.right - sc(34), r.bottom - sc(4));
    SCOPE_RECT.set(area);
    let bg = mix(pill(), pal().accent, 0.10);
    fill(dc, area, bg, sc(8));
    glow(dc, SCOPE, area, bg, pal().active, sc(8), HOT.get() == SCOPE);
    let old = SelectObject(dc, kept_font(12, 400, ui_face()) as HFONT);
    text(dc, &label, area, pal().accent, DT_CENTER);
    SelectObject(dc, old);
    area.left - sc(8)
}

fn first_part(widths: &[i32], width: i32, gap: i32, ellipsis: i32) -> usize {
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
}

impl Address {
    unsafe fn prepare(dc: HDC, dir: &Path) -> Self {
        let measure = |s: &str| {
            let mut r = RECT::default();
            DrawTextW(dc, w(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            r.right + sc(12)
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
        let widths = labels.iter().map(|(name, _)| measure(name)).collect();
        Self { path: dir.into(), dpi: DPI_GEN.get(), created: Instant::now(), labels, widths, dots: measure("…") }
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
        let mut x = area.left + sc(38);
        let right = area.right - sc(6);
        let gap = sc(16);
        let start = if a.labels.len() <= 1 { 0 } else { first_part(&a.widths, right - x, gap, a.dots) };
        let mut n = 0;
        CRUMBS.with_borrow_mut(|boxes| {
            for i in start.saturating_sub(1)..a.labels.len() {
                let (label, path) = &a.labels[i];
                let (name, width) = if i < start { ("…", a.dots) } else { (label.as_str(), a.widths[i]) };
                let r = rc(x, area.top + sc(3), (x + width).min(right), area.bottom - sc(3));
                if r.right <= r.left { break; }
                let key = CRUMB + n as i32;
                glow(dc, key, r, pill(), pal().hover, sc(7), HOT.get() == key);
                text(dc, name, r, pal().text, DT_CENTER);
                if let Some((rect, target)) = boxes.get_mut(n) {
                    *rect = r;
                    if target != path { target.clone_from(path); }
                } else {
                    boxes.push((r, path.clone()));
                }
                n += 1;
                x = r.right;
                if x + gap <= right {
                    let prev = SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
                    text(dc, "\u{E76C}", rc(x, r.top, x + gap, r.bottom), pal().text, DT_CENTER);
                    SelectObject(dc, prev);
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
    let right = scope(dc, hwnd, dir, l.search);
    if !searching {
        let query = search_query().filter(|_| !recent());
        let color = if query.is_some() { pal().text } else { pal().dim };
        let label = query.unwrap_or_else(|| crate::finding::search_hint(search_scope(), dir));
        text(dc, &label, rc(l.search.left + sc(14), l.search.top, right, l.search.bottom), color, DT_LEFT);
    }
    SelectObject(dc, old);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_hides_only_leading_components() {
        assert_eq!(first_part(&[35, 40, 60], 155, 10, 20), 0);
        assert_eq!(first_part(&[35, 40, 60], 140, 10, 20), 1);
        assert_eq!(first_part(&[35, 40, 60], 78, 10, 20), 2);
    }
}
