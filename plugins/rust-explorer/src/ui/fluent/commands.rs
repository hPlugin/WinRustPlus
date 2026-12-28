use super::*;

thread_local! {
    static HAD_SELECTION: Cell<bool> = const { Cell::new(false) };
    static CAN_PASTE: Cell<Option<bool>> = const { Cell::new(None) };
}

pub(crate) unsafe fn selection_changed(list: HWND) {
    let selected = put(list, LVM_GETSELECTEDCOUNT, 0, 0) > 0;
    if HAD_SELECTION.replace(selected) != selected { invalidate_commands(); }
}

/// WM_CLIPCUE is posted after the clipboard changes. Read format flags once
/// on the next paint instead of polling OLE and registry settings every frame.
pub(super) unsafe fn clipboard_changed() {
    CAN_PASTE.set(None);
    invalidate_commands();
}

unsafe fn invalidate_commands() {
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
    fill_rect_solid(dc, &rc(x, sc(98), x + 1, sc(129)), light_surface(239, pal().line));
}

fn caption(key: i32) -> &'static str {
    match key {
        SIDE => t!("Сведения", "Details", tw: "詳細資料"),
        VIEW => t!("Просмотреть", "View", tw: "檢視"),
        _ => tip_text(key),
    }
}

fn enabled_command(index: usize, selected: bool, paste: impl FnOnce() -> bool) -> bool {
    if index == 2 { paste() } else { selected }
}

fn paste_available() -> bool {
    if let Some(value) = CAN_PASTE.get() { return value; }
    let value = crate::sh::can_paste();
    CAN_PASTE.set(Some(value));
    value
}

unsafe fn action(dc: HDC, key: i32, rect: RECT, glyph: &str, enabled: bool, toggled: bool) {
    if rect.right <= rect.left { return; }
    let bg = if key < SEARCH { navigation_bg() } else { surface() };
    let base = if toggled { mix(bg, pal().accent, 0.13) } else { bg };
    if toggled { fill(dc, rect, base, sc(8)); }
    if enabled { glow(dc, key, rect, base, mix(bg, pal().text, 0.075), sc(8), HOT.get() == key); }
    let ink = if !enabled {
        light_surface(if key < SEARCH { 173 } else { 194 }, mix(bg, pal().text, 0.30))
    } else if toggled { pal().accent } else { light_surface(27, pal().text) };
    let labeled = rect.right - rect.left > sc(50);
    let icon = if labeled { rc(rect.left + sc(6), rect.top, rect.left + sc(28), rect.bottom) } else { rect };
    let color = if enabled && key >= SEARCH && key != MORE && !toggled {
        light_surface(85, ink)
    } else { ink };
    symbols::paint(dc, icon, key, glyph, color, enabled);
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
    let old = SelectObject(dc, kept_font(12, 400, winrust_common::style::icon_face()) as HFONT);
    action(dc, BACK, l.back, "\u{E72B}", back, false);
    action(dc, FWD, l.fwd, "\u{E72A}", forward, false);
    action(dc, UP, l.up, "\u{E74A}", true, false);
    action(dc, RELOAD, l.reload, "\u{E72C}", true, false);
    SelectObject(dc, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT);
    action(dc, NEW, l.new, "\u{E710}", true, false);
    let list = ST.with(|s| s.try_borrow().map_or(ptr::null_mut(), |st| st.list));
    let has_selection = !list.is_null() && put(list, LVM_GETSELECTEDCOUNT, 0, 0) > 0;
    if l.new.right > 0 { separator(dc, l.new.right + sc(7)); }
    for (i, &rect) in l.cmds.iter().enumerate() {
        action(dc, CMD + i as i32, rect, CMD_GLYPHS[i], enabled_command(i, has_selection, paste_available), false);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_depends_on_clipboard_not_selection() {
        for selected in [true, false] {
            assert!(enabled_command(2, selected, || true));
            assert!(!enabled_command(2, selected, || false));
            for i in [0, 1, 3, 4] {
                assert_eq!(enabled_command(i, selected, || unreachable!()), selected);
            }
        }
    }
}
