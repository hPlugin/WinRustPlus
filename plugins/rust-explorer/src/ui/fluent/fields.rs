use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus;

unsafe fn field(dc: HDC, rect: RECT, glyph: &str, focused: bool, hover: bool) {
    let edge = mix(pal().line, pal().dim, if hover { 0.22 } else { 0.05 });
    fill(dc, rect, edge, sc(10));
    fill(dc, rc(rect.left + 1, rect.top + 1, rect.right - 1, rect.bottom - 1), pill(), sc(9));
    let line = if focused { pal().accent } else { mix(edge, pal().dim, 0.28) };
    let h = if focused { sc(2) } else { 1 };
    fill(dc, rc(rect.left + sc(3), rect.bottom - h, rect.right - sc(3), rect.bottom), line, h);
    let prev = SelectObject(dc, kept_font(15, 400, winrust_common::style::icon_face()) as HFONT);
    text(dc, glyph, rc(rect.left + sc(6), rect.top, rect.left + sc(35), rect.bottom),
        if focused { pal().accent } else { pal().dim }, DT_CENTER);
    SelectObject(dc, prev);
}

unsafe fn scope(dc: HDC, hwnd: HWND, dir: &Path, r: RECT) -> i32 {
    SCOPE_RECT.set(rc(0, 0, 0, 0));
    let Some((label, width)) = scope_chip_metrics(hwnd, dir) else { return r.right - sc(12) };
    let width = chip_width(r.right - r.left, width);
    let area = rc(r.right - width - sc(6), r.top + sc(5), r.right - sc(6), r.bottom - sc(5));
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

unsafe fn crumbs(dc: HDC, dir: &Path, area: RECT) {
    let entries = crumbs_of(dir);
    let mut x = area.left + sc(36);
    let right = area.right - sc(6);
    let gap = sc(16);
    let measure = |s: &str| {
        let mut r = RECT::default();
        DrawTextW(dc, w(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        r.right + sc(14)
    };
    let widths: Vec<_> = entries.iter().map(|(name, _)| measure(name)).collect();
    let dots = measure("…");
    let start = if entries.len() <= 1 { 0 } else { first_part(&widths, right - x, gap, dots) };
    let mut hitboxes = Vec::new();
    for i in start.saturating_sub(1)..entries.len() {
        let (label, path) = &entries[i];
        let (name, width) = if i < start { ("…", dots) } else { (label.as_str(), widths[i]) };
        let r = rc(x, area.top + sc(4), (x + width).min(right), area.bottom - sc(4));
        if r.right <= r.left { break; }
        let key = CRUMB + hitboxes.len() as i32;
        glow(dc, key, r, pill(), pal().hover, sc(7), HOT.get() == key);
        text(dc, name, r, pal().text, DT_CENTER);
        hitboxes.push((r, path.clone()));
        x = r.right;
        if i + 1 < entries.len() && x + gap <= right {
            let prev = SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
            text(dc, "\u{E76C}", rc(x, r.top, x + gap, r.bottom), pal().dim, DT_CENTER);
            SelectObject(dc, prev);
            x += gap;
        }
    }
    CRUMBS.set(hitboxes);
}

pub(crate) unsafe fn paint_fields(dc: HDC, hwnd: HWND, edit: HWND, dir: &Path, l: &Layout) {
    let focused = !edit.is_null() && GetFocus() == edit;
    let searching = focused && asking();
    let address = focused && !asking();
    field(dc, l.pill, "\u{E838}", address, false);
    field(dc, l.search, "\u{E721}", searching, HOT.get() == SEARCH);
    let old = SelectObject(dc, kept_font(14, 400, ui_face()) as HFONT);
    if address { CRUMBS.set(Vec::new()); } else { crumbs(dc, dir, l.pill); }
    let right = scope(dc, hwnd, dir, l.search);
    if !searching {
        let query = search_query().filter(|_| !recent());
        let color = if query.is_some() { pal().text } else { pal().dim };
        let label = query.unwrap_or_else(|| crate::finding::search_hint(search_scope(), dir));
        text(dc, &label, rc(l.search.left + sc(38), l.search.top, right, l.search.bottom), color, DT_LEFT);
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
