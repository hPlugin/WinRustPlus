use super::*;

const LARGE: i32 = 96;

fn slots(strip: RECT) -> [RECT; 2] {
    let edge = strip.right - sc(3);
    let at = |i| rc(edge - sc(24 * i), strip.top + 1, edge - sc(24 * (i - 1)), strip.bottom - 1);
    [at(2), at(1)]
}

pub(super) unsafe fn paint(dc: HDC, strip: RECT, thumbs: bool) -> i32 {
    let buttons = slots(strip);
    let old = SelectObject(dc, kept_font(13, 400, winrust_common::style::icon_face()) as HFONT);
    for (r, selected, glyph) in [
        (buttons[0], !thumbs, "\u{E8FD}"),
        (buttons[1], thumbs && !viewmode::list(), "\u{E91B}"),
    ] {
        if selected {
            fill_rect_solid(dc, &r, pal().accent);
            let inner = rc(r.left + 1, r.top + 1, r.right - 1, r.bottom - 1);
            fill_rect_solid(dc, &inner, mix(listbg(), pal().accent, 0.11));
        }
        text(dc, glyph, r, pal().text, DT_CENTER);
    }
    SelectObject(dc, old);
    buttons[0].left - sc(6)
}

pub(crate) unsafe fn press(h: HWND, lp: LPARAM) -> bool {
    if !crate::windows11() { return false; }
    let mut area = RECT::default();
    GetClientRect(h, &mut area);
    area.top = area.bottom - sc(STATUS_H);
    let x = lp as i16 as i32;
    let y = (lp >> 16) as i16 as i32;
    let Some(i) = slots(area).iter().position(|r| inside(r, x, y)) else { return false };
    let thumbs = ST.with_borrow(|st| st.thumbs);
    if i == 0 && thumbs {
        set_thumbs(h, false);
    } else if i == 1 && (!thumbs || viewmode::list() || view_size() != LARGE) {
        set_thumb_size(h, LARGE);
    }
    status_dirty(h);
    true
}

#[test]
fn view_buttons_share_one_edge_and_clear_the_resize_corner() {
    for dpi in [96, 120, 144, 192, 240] {
        set_dpi(dpi);
        let [a, b] = slots(rc(0, 0, sc(344), sc(STATUS_H)));
        assert_eq!(a.right, b.left);
        assert!(a.left > sc(270) && b.right < sc(344));
        assert!(a.bottom > a.top && b.right > b.left);
    }
    set_dpi(96);
}
