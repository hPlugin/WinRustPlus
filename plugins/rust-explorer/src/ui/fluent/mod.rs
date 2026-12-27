use super::*;

mod commands;
mod fields;
pub(super) use commands::paint_commands;
pub(super) use fields::paint_fields;

pub(super) fn active(width: i32) -> bool {
    crate::windows11() && width >= sc(560)
}

pub(super) fn surface() -> u32 {
    if winrust_common::style::style().light() {
        winrust_common::style::rgb(255, 255, 255)
    } else {
        winrust_common::style::rgb(25, 25, 25)
    }
}

/// Keep navigation and file actions on distinct rows. An action omitted here remains in More.
pub(super) fn arrange(width: i32, count: usize, active: usize, create: bool, drives: bool) -> Layout {
    let TabStrip { tabs, close, prev: tabs_prev, next: tabs_next, plus, first: tab_first, visible: tab_visible } =
        layout_tabs(width, count, active);
    let nav = |x: i32| rc(sc(x), sc(47), sc(x + 32), sc(81));
    let (back, fwd, up, reload) = (nav(10), nav(46), nav(82), nav(118));
    let right = width - sc(12);
    let search_width = (width / 4).clamp(sc(220), sc(340));
    let search = rc(right - search_width, sc(47), right, sc(81));
    let pill = rc(sc(158), sc(47), search.left - sc(8), sc(81));
    let tool = |x, w| rc(x, sc(95), x + w, sc(127));
    let more = tool(right - sc(36), sc(36));
    let side_w = if width >= sc(904) { sc(162) } else { sc(36) };
    let side = tool(more.left - sc(4) - side_w, side_w);
    let view_w = if width >= sc(680) { sc(112) } else { sc(36) };
    let view = tool(side.left - sc(8) - view_w, view_w);
    let new = if create {
        tool(sc(12), (new_button_w() + sc(8)).min(sc(172)))
    } else {
        rc(0, 0, 0, 0)
    };
    let start = if create { new.right + sc(18) } else { sc(12) };
    let cmds = if drives {
        Vec::new()
    } else {
        (0..CMD_GLYPHS.len() as i32)
            .map(|i| tool(start + sc(i * 40 + if i >= 5 { 12 } else { 0 }), sc(36)))
            .take_while(|r| r.right <= view.left - sc(16))
            .collect()
    };
    Layout { tabs, close, tabs_prev, tabs_next, tab_first, tab_visible, plus,
        back, fwd, up, reload, new, pill, search, view, side, more, cmds }
}

pub(super) fn chip_width(width: i32, measured: i32) -> i32 {
    measured.min((width - sc(120)).max(0))
}

pub(super) unsafe fn bands(dc: HDC, area: RECT) {
    fill_rect_solid(dc, &rc(0, 0, area.right, sc(40)), mix(pal().bg, pal().text, 0.045));
    fill_rect_solid(dc, &rc(0, sc(88), area.right, sc(88) + 1), pal().line);
    fill_rect_solid(dc, &rc(0, sc(88) + 1, area.right, area.bottom), surface());
}

pub(super) unsafe fn tab(dc: HDC, t: RECT, selected: bool, hover: f32, dragged: Option<u32>) {
    let color = dragged.unwrap_or_else(|| {
        if selected { pal().bg } else { mix(mix(pal().bg, pal().text, 0.045), pal().active, hover) }
    });
    fill(dc, t, color, sc(16));
    if selected {
        fill(dc, rc(t.left, t.bottom - sc(8), t.right, sc(40)), color, 0);
    } else if hover <= 0.01 {
        fill(dc, rc(t.right, t.top + sc(8), t.right + 1, t.bottom - sc(8)), pal().line, 0);
    }
}

pub(super) unsafe fn tab_glyph(dc: HDC, t: RECT, text_box: &mut RECT, glyph: HFONT) {
    if text_box.right - text_box.left < sc(48) { return; }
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
    fn win11_controls_keep_distinct_click_targets() {
        for dpi in [96, 120, 144, 192, 240] {
            set_dpi(dpi);
            for width in [560, 679, 680, 903, 904, 1260, 1920] {
                for (create, drives) in [(true, false), (false, true)] {
                    let l = arrange(sc(width), 5, 1, create, drives);
                    assert!(l.pill.right - l.pill.left >= sc(140));
                    assert!(l.search.right - l.search.left >= sc(220));
                    assert!(l.new.bottom <= sc(134));
                    let mut controls = vec![l.back, l.fwd, l.up, l.reload, l.pill, l.search,
                                            l.new, l.view, l.side, l.more];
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
                }
            }
        }
        set_dpi(96);
    }
}
