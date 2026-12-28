use super::*;

pub(crate) const SORT_ACTION: usize = 32;
pub(crate) const SHARE_ACTION: usize = 33;

mod commands;
mod symbols;
mod actions;
pub(crate) use actions::{sort_menu, share_menu};
mod fields;
pub(crate) mod title;
mod title_buttons;
pub(super) use commands::paint_commands;
pub(crate) use commands::selection_changed;
pub(super) use fields::paint_fields;

pub(super) fn active(width: i32) -> bool {
    crate::windows11() && width > 0
}

pub(super) fn surface() -> u32 {
    if winrust_common::style::style().light() {
        winrust_common::style::rgb(255, 255, 255)
    } else {
        winrust_common::style::rgb(25, 25, 25)
    }
}

thread_local! {
    static CONTRAST: Cell<bool> = Cell::new(winrust_common::style::high_contrast());
}

fn light_surface(value: u8, fallback: u32) -> u32 {
    if winrust_common::style::style().light() && !CONTRAST.get() {
        winrust_common::style::rgb(value, value, value)
    } else {
        fallback
    }
}

fn navigation_bg() -> u32 { light_surface(248, pal().bg) }

pub(super) fn separator_color() -> u32 { light_surface(214, pal().line) }

/// Keep navigation and file actions on distinct rows. An action omitted here remains in More.
pub(super) fn arrange(width: i32, count: usize, active: usize, create: bool, drives: bool) -> Layout {
    let TabStrip { tabs, close, prev: tabs_prev, next: tabs_next, plus, first: tab_first, visible: tab_visible } =
        layout_tabs(width, count, active);
    let compact = width < sc(560);
    let nav = |x| rc(sc(x), sc(48), sc(x + if compact { 30 } else { 36 }), sc(82));
    let stride = if width >= sc(800) { 48 } else { 38 };
    let (back, fwd, up, reload, left) = if width < sc(420) {
        (nav(6), RECT::default(), nav(40), RECT::default(), sc(76))
    } else if compact {
        (nav(6), nav(40), nav(74), nav(108), sc(144))
    } else {
        let reload = nav(10 + stride * 3);
        (nav(10), nav(10 + stride), nav(10 + stride * 2), reload, reload.right + sc(11))
    };
    let right = width - sc(11);
    let search_width = if compact {
        (width / 3).clamp(sc(136), sc(192))
    } else {
        ((width * 3 + 5) / 10 - sc(78)).clamp(sc(204), sc(300))
    };
    let search = rc(right - search_width, sc(49), right, sc(81));
    let pill = rc(left, search.top, search.left - sc(8), search.bottom);
    let tool = |x, w| rc(x, sc(95), x + w, sc(131));
    let side_w = if width >= sc(884) { sc(96) } else { sc(36) };
    let side = tool(right - side_w, side_w);
    let labeled = width >= sc(820);
    let sort_w = if drives { 0 } else if labeled { sc(133) } else { sc(36) };
    let view_w = if labeled { sc(126) } else { sc(36) };
    let new = if create && width < sc(500) {
        tool(sc(10), sc(36))
    } else if create {
        tool(sc(10), (new_button_w() - sc(5)).min(sc(155)))
    } else {
        RECT::default()
    };
    let start = if create { new.right + sc(14) } else { sc(10) };
    let limit = side.left - sort_w - view_w - sc(72);
    let room = limit - start;
    let step = (room / 6).clamp(sc(33), sc(48));
    let button = |i| tool(start + i * step, (step - sc(2)).min(sc(42)));
    let mut cmds = Vec::with_capacity(5);
    let mut share = RECT::default();
    let mut end = start;
    if !drives {
        for i in [0, 1, 2, 3, 5] {
            let r = button(i);
            if r.right > limit { break; }
            if i == 5 { share = button(4); }
            cmds.push(r);
            end = r.right + sc(15);
        }
    }
    let sort = tool(end, sort_w);
    let view = tool(sort.right + sc(4), view_w);
    let more = tool(view.right + sc(10), sc(36));
    Layout { tabs, close, tabs_prev, tabs_next, tab_first, tab_visible, plus,
        back, fwd, up, reload, new, pill, search, view, side, more, sort, share, cmds }
}

pub(super) fn chip_width(width: i32, measured: i32) -> i32 {
    measured.min((width - sc(106)).max(0))
}

pub(super) unsafe fn bands(dc: HDC, area: RECT) {
    let top = sc(40);
    let divider = sc(89);
    fill_rect_solid(dc, &rc(0, top, area.right, top + 1), light_surface(218, pal().line));
    fill_rect_solid(dc, &rc(0, top + 1, area.right, divider), navigation_bg());
    fill_rect_solid(dc, &rc(0, divider, area.right, divider + 1), separator_color());
    fill_rect_solid(dc, &rc(0, divider + 1, area.right, area.bottom), surface());
}

pub(super) unsafe fn tab(dc: HDC, t: RECT, selected: bool, hover: f32, dragged: Option<u32>) {
    if !selected && dragged.is_none() && hover <= 0.01 {
        fill_rect_solid(dc, &rc(t.right, t.top + sc(8), t.right + 1, t.bottom - sc(8)), separator_color());
        return;
    }
    let color = dragged.unwrap_or_else(|| {
        if selected { navigation_bg() } else { mix(title::background(), pal().active, hover) }
    });
    fill(dc, t, color, sc(16));
    if selected {
        fill_rect_solid(dc, &rc(t.left, t.bottom - sc(8), t.right, sc(40) + 1), color);
    }
}

pub(super) unsafe fn tab_glyph(dc: HDC, t: RECT, text_box: &mut RECT, glyph: HFONT) {
    if text_box.right - text_box.left < sc(48) { return; }
    if title::folder_icon(dc, t) {
        text_box.left = t.left + sc(34);
        return;
    }
    let old = SelectObject(dc, glyph);
    let amber = if winrust_common::style::style().light() {
        winrust_common::style::rgb(186, 114, 0)
    } else {
        winrust_common::style::rgb(255, 202, 92)
    };
    text(dc, "\u{E8B7}", rc(t.left + sc(10), t.top, t.left + sc(30), t.bottom), amber, DT_CENTER);
    SelectObject(dc, old);
    text_box.left = t.left + sc(36);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_and_search_match_125_percent_client_geometry() {
        set_dpi(120);
        for (width, search_left) in [(1575, 1186), (1282, 981)] {
            let l = arrange(width, 1, 0, false, false);
            assert_eq!((l.pill.left, l.pill.right), (252, search_left - 10));
            assert_eq!((l.search.left, l.search.right), (search_left, width - 14));
            assert_eq!((l.search.top, l.search.bottom), (61, 101));
        }
        set_dpi(96);
    }

    #[test]
    fn win11_controls_keep_distinct_click_targets() {
        for dpi in [96, 120, 144, 192, 240] {
            set_dpi(dpi);
            for width in [320, 328, 380, 419, 420, 499, 500, 559, 560, 679, 799, 800, 819, 820, 883, 884, 986, 1260, 1920] {
                for (create, drives) in [(true, false), (false, false), (false, true)] {
                    let l = arrange(sc(width), 5, 1, create, drives);
                    assert!(l.pill.right - l.pill.left >= sc(if width < 560 { 85 } else { 140 }));
                    assert!(l.search.right - l.search.left >= sc(if width < 560 { 136 } else { 204 }));
                    assert!(l.new.bottom <= sc(134));
                    let mut controls = vec![l.back, l.fwd, l.up, l.reload, l.pill, l.search,
                                            l.new, l.view, l.side, l.more, l.sort, l.share];
                    controls.extend(l.cmds.iter().copied());
                    for (i, a) in controls.iter().enumerate() {
                        assert!(a.left >= 0 && a.right <= sc(width));
                        for b in &controls[i + 1..] {
                            assert!(a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top);
                        }
                    }
                    let hit_at = |r: &RECT| hit(&l, (r.left + r.right) / 2, (r.top + r.bottom) / 2);
                    assert_eq!(hit_at(&l.search), SEARCH);
                    assert_eq!(hit_at(&l.view), VIEW);
                    assert_eq!(hit_at(&l.side), SIDE);
                    if !drives {
                        assert_eq!(hit_at(&l.sort), SORT_FILES);
                        if l.share.right > l.share.left { assert_eq!(hit_at(&l.share), SHARE_FILES); }
                    }
                }
            }
        }
        set_dpi(96);
    }
}
