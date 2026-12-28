use super::*;

thread_local! {
    static HAD_SELECTION: Cell<bool> = const { Cell::new(false) };
}

pub(crate) unsafe fn selection_changed(list: HWND) {
    let selected = put(list, LVM_GETSELECTEDCOUNT, 0, 0) > 0;
    if HAD_SELECTION.replace(selected) == selected { return; }
    let Some(tab) = ST.with(|s| s.try_borrow().ok().map(|st| st.tab)) else { return };
    if tab.is_null() { return; }
    let mut dirty = RECT::default();
    GetClientRect(tab, &mut dirty);
    if active(dirty.right) {
        dirty.top = sc(89);
        InvalidateRect(tab, &dirty, 0);
    }
}

unsafe fn separator(dc: HDC, x: i32) {
    fill_rect_solid(dc, &rc(x, sc(97), x + 1, sc(126)), pal().line);
}

fn caption(key: i32) -> &'static str {
    match key {
        SIDE => t!("Сведения", "Details", tw: "詳細資料"),
        VIEW => t!("Просмотреть", "View", tw: "檢視"),
        _ => tip_text(key),
    }
}

/// These small two-colour symbols are drawn at the window DPI. All pens, brushes
/// and fonts are stock or cached. Return the DC with its command font selected.
unsafe fn symbol(dc: HDC, area: RECT, key: i32, glyph: &str, ink: u32) {
    let cx = (area.left + area.right) / 2;
    let cy = (area.top + area.bottom) / 2;
    match key {
        NEW => {
            text(dc, "\u{EA3A}", area, ink, DT_CENTER);
            let old = SelectObject(dc, kept_font(9, 400, winrust_common::style::icon_face()) as HFONT);
            text(dc, "\u{E710}", area, pal().accent, DT_CENTER);
            SelectObject(dc, old);
        }
        SIDE => {
            let r = rc(cx - sc(8), cy - sc(6), cx + sc(8), cy + sc(6));
            let pen = SelectObject(dc, GetStockObject(DC_PEN));
            let brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
            let prev = SetDCPenColor(dc, ink);
            RoundRect(dc, r.left, r.top, r.right, r.bottom, sc(4), sc(4));
            SetDCPenColor(dc, prev);
            SelectObject(dc, brush);
            SelectObject(dc, pen);
            fill_rect_solid(dc, &rc(cx, r.top + 1, cx + sc(1), r.bottom - 1), pal().accent);
            for offset in [-3, 0, 3] {
                let y = cy + sc(offset);
                fill_rect_solid(dc, &rc(cx + sc(2), y, cx + sc(6), y + sc(1)), pal().accent);
            }
        }
        VIEW if glyph == "\u{E8FD}" => {
            for i in 0..4 {
                let y = cy - sc(5) + sc(i * 3);
                fill_rect_solid(dc, &rc(cx - sc(8), y, cx + sc(8), y + sc(1)), ink);
            }
        }
        SORT_FILES => {
            text(dc, glyph, area, ink, DT_CENTER);
            let saved = SaveDC(dc);
            if saved != 0 {
                IntersectClipRect(dc, cx, area.top, area.right, area.bottom);
                text(dc, glyph, area, pal().accent, DT_CENTER);
                RestoreDC(dc, saved);
            }
        }
        _ => text(dc, glyph, area, ink, DT_CENTER),
    }
}

unsafe fn action(dc: HDC, key: i32, rect: RECT, glyph: &str, enabled: bool, toggled: bool) {
    if rect.right <= rect.left { return; }
    let bg = if key < SEARCH { pal().bg } else { surface() };
    let base = if toggled { mix(bg, pal().accent, 0.13) } else { bg };
    if toggled { fill(dc, rect, base, sc(8)); }
    if enabled { glow(dc, key, rect, base, mix(bg, pal().text, 0.075), sc(8), HOT.get() == key); }
    let ink = if !enabled { mix(bg, pal().text, 0.30) } else if toggled { pal().accent } else { pal().text };
    let labeled = rect.right - rect.left > sc(50);
    let icon = if labeled { rc(rect.left + sc(6), rect.top, rect.left + sc(28), rect.bottom) } else { rect };
    let color = if key == SHARE_FILES && enabled { mix(ink, pal().accent, 0.62) } else { ink };
    symbol(dc, icon, key, glyph, color);
    if labeled {
        let menu = matches!(key, NEW | VIEW | SORT_FILES);
        let end = rect.right - if menu { sc(16) } else { sc(3) };
        let old = SelectObject(dc, kept_font(12, 400, ui_face()) as HFONT);
        text(dc, caption(key), rc(rect.left + sc(31), rect.top, end, rect.bottom), ink, DT_LEFT);
        if menu {
            SelectObject(dc, kept_font(8, 400, winrust_common::style::icon_face()) as HFONT);
            text(dc, "\u{E70D}", rc(end, rect.top, rect.right - sc(4), rect.bottom), pal().dim, DT_CENTER);
        }
        SelectObject(dc, old);
    }
}

pub(crate) unsafe fn paint_commands(dc: HDC, l: &Layout, back: bool, forward: bool, thumbs: bool) {
    let old = SelectObject(dc, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT);
    action(dc, BACK, l.back, "\u{E72B}", back, false);
    action(dc, FWD, l.fwd, "\u{E72A}", forward, false);
    action(dc, UP, l.up, "\u{E74A}", true, false);
    action(dc, RELOAD, l.reload, "\u{E72C}", true, false);
    action(dc, NEW, l.new, "\u{E710}", true, false);
    let list = ST.with(|s| s.try_borrow().map_or(ptr::null_mut(), |st| st.list));
    let has_selection = !list.is_null() && put(list, LVM_GETSELECTEDCOUNT, 0, 0) > 0;
    if l.new.right > 0 { separator(dc, l.new.right + sc(7)); }
    for (i, &rect) in l.cmds.iter().enumerate() {
        action(dc, CMD + i as i32, rect, CMD_GLYPHS[i], i == 2 || has_selection, false);
    }
    action(dc, SHARE_FILES, l.share, "\u{E72D}", has_selection, false);
    if !l.cmds.is_empty() { separator(dc, l.sort.left - sc(7)); }
    action(dc, SORT_FILES, l.sort, "\u{E8CB}", true, false);
    action(dc, VIEW, l.view, if thumbs { "\u{E80A}" } else { "\u{E8FD}" }, true, false);
    separator(dc, l.more.left - sc(5));
    action(dc, MORE, l.more, "\u{E712}", true, false);
    action(dc, SIDE, l.side, "\u{E89F}", true, crate::details::enabled());
    SelectObject(dc, old);
}
