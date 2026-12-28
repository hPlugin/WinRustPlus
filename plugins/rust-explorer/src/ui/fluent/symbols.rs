//! Small two-tone symbols at the current window DPI. Pens and fonts are reused.
use super::*;

pub(super) unsafe fn monitor(dc: HDC, area: RECT, focused: bool) {
    let cx = area.left + sc(22);
    let cy = (area.top + area.bottom) / 2;
    let ink = if focused { pal().text } else { light_surface(99, pal().dim) };
    let frame = rc(cx - sc(7), cy - sc(8), cx + sc(7), cy + sc(4));
    let line = sc(1).max(1);
    let pen = SelectObject(dc, GetStockObject(DC_PEN));
    let brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
    let prev = SetDCPenColor(dc, ink);
    for d in 0..line {
        RoundRect(dc, frame.left + d, frame.top + d, frame.right - d, frame.bottom - d, sc(4), sc(4));
    }
    SetDCPenColor(dc, prev);
    SelectObject(dc, brush);
    SelectObject(dc, pen);
    let foot = cy + sc(6);
    for x in [cx - sc(2), cx + sc(2)] {
        fill_rect_solid(dc, &rc(x, frame.bottom, x + line, foot), ink);
    }
    fill_rect_solid(dc, &rc(cx - sc(5), foot, cx + sc(5), foot + line), ink);
}

unsafe fn details(dc: HDC, cx: i32, cy: i32, ink: u32, accent: u32) {
    let r = rc(cx - sc(8), cy - sc(6), cx + sc(8), cy + sc(6));
    let pen = SelectObject(dc, GetStockObject(DC_PEN));
    let brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
    let prev = SetDCPenColor(dc, ink);
    RoundRect(dc, r.left, r.top, r.right, r.bottom, sc(4), sc(4));
    SetDCPenColor(dc, prev);
    SelectObject(dc, brush);
    SelectObject(dc, pen);
    fill_rect_solid(dc, &rc(cx, r.top + 1, cx + sc(1), r.bottom - 1), accent);
    for offset in [-3, 0, 3] {
        let y = cy + sc(offset);
        fill_rect_solid(dc, &rc(cx + sc(2), y, cx + sc(6), y + sc(1)), accent);
    }
}

/// Clip the accent to the handles, paper or arrow of the system glyph.
fn accent_part(key: i32, x: i32, y: i32) -> Option<RECT> {
    let part = |l, t, r, b| rc(x + sc(l), y + sc(t), x + sc(r), y + sc(b));
    match key {
        SORT_FILES => Some(part(0, -9, 9, 9)),
        SHARE_FILES => Some(part(-4, -9, 9, 1)),
        _ => match key - CMD {
            0 => Some(part(-9, 2, 9, 9)),
            1 => Some(part(-2, -9, 9, 4)),
            2 => Some(part(-1, -3, 9, 9)),
            3 => Some(part(-7, -4, 0, 4)),
            _ => None,
        },
    }
}

pub(super) unsafe fn paint(dc: HDC, area: RECT, key: i32, glyph: &str, ink: u32, enabled: bool) {
    let cx = (area.left + area.right) / 2;
    let cy = (area.top + area.bottom) / 2;
    let accent = if CONTRAST.get() {
        ink
    } else if winrust_common::style::style().light() {
        if enabled { winrust_common::style::rgb(0, 120, 212) }
        else { winrust_common::style::rgb(163, 206, 239) }
    } else if enabled {
        pal().accent
    } else {
        mix(surface(), pal().accent, 0.48)
    };
    match key {
        NEW => {
            text(dc, "\u{EA3A}", area, ink, DT_CENTER);
            let old = SelectObject(dc, kept_font(9, 400, winrust_common::style::icon_face()) as HFONT);
            text(dc, "\u{E710}", area, accent, DT_CENTER);
            SelectObject(dc, old);
        }
        SIDE => details(dc, cx, cy, ink, accent),
        VIEW if glyph == "\u{E8FD}" => {
            for i in 0..4 {
                let y = cy - sc(5) + sc(i * 3);
                fill_rect_solid(dc, &rc(cx - sc(8), y, cx + sc(8), y + sc(1)), ink);
            }
        }
        _ => {
            text(dc, glyph, area, ink, DT_CENTER);
            let Some(r) = accent_part(key, cx, cy) else { return };
            let saved = SaveDC(dc);
            if saved != 0 {
                IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
                text(dc, glyph, area, accent, DT_CENTER);
                RestoreDC(dc, saved);
            }
        }
    }
}
