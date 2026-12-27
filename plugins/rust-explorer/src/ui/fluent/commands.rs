use super::*;

unsafe fn separator(dc: HDC, x: i32) {
    fill_rect_solid(dc, &rc(x, sc(101), x + 1, sc(121)), pal().line);
}

unsafe fn action(dc: HDC, key: i32, rect: RECT, glyph: &str, enabled: bool, toggled: bool) {
    if rect.right <= rect.left { return; }
    let bg = if key < SEARCH { pal().bg } else { surface() };
    let base = if toggled { mix(bg, pal().accent, 0.13) } else { bg };
    if toggled { fill(dc, rect, base, sc(8)); }
    if enabled { glow(dc, key, rect, base, mix(bg, pal().text, 0.075), sc(8), HOT.get() == key); }
    let ink = if !enabled { off() } else if toggled { pal().accent } else { pal().text };
    let labeled = rect.right - rect.left > sc(50);
    let symbol = if labeled { rc(rect.left + sc(8), rect.top, rect.left + sc(30), rect.bottom) } else { rect };
    let old = SelectObject(dc, kept_font(16, 400, winrust_common::style::icon_face()) as HFONT);
    text(dc, glyph, symbol, ink, DT_CENTER);
    if labeled {
        let menu = key == NEW || key == VIEW;
        let end = rect.right - if menu { sc(21) } else { sc(8) };
        SelectObject(dc, kept_font(13, 400, ui_face()) as HFONT);
        text(dc, tip_text(key), rc(rect.left + sc(34), rect.top, end, rect.bottom), ink, DT_LEFT);
        if menu {
            SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
            text(dc, "\u{E70D}", rc(end, rect.top, rect.right - sc(4), rect.bottom), pal().dim, DT_CENTER);
        }
    }
    SelectObject(dc, old);
}

pub(crate) unsafe fn paint_commands(dc: HDC, l: &Layout, back: bool, forward: bool, thumbs: bool) {
    action(dc, BACK, l.back, "\u{E72B}", back, false);
    action(dc, FWD, l.fwd, "\u{E72A}", forward, false);
    action(dc, UP, l.up, "\u{E74A}", true, false);
    action(dc, RELOAD, l.reload, "\u{E72C}", true, false);
    action(dc, NEW, l.new, "\u{E710}", true, false);
    if l.new.right > 0 && !l.cmds.is_empty() { separator(dc, l.new.right + sc(9)); }
    for (i, &rect) in l.cmds.iter().enumerate() {
        if i == 5 { separator(dc, rect.left - sc(8)); }
        action(dc, CMD + i as i32, rect, CMD_GLYPHS[i], true, false);
    }
    separator(dc, l.view.left - sc(8));
    action(dc, VIEW, l.view, if thumbs { "\u{E80A}" } else { "\u{E8FD}" }, true, false);
    action(dc, SIDE, l.side, "\u{E946}", true, crate::details::enabled());
    action(dc, MORE, l.more, "\u{E712}", true, false);
}
