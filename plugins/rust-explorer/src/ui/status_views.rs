use super::*;

const LARGE: i32 = 96;

fn slots(strip: RECT) -> [RECT; 2] {
    let edge = strip.right - sc(4);
    let at = |i| rc(edge - sc(25 * i), strip.top, edge - sc(25 * (i - 1)), strip.bottom);
    [at(2), at(1)]
}

pub(super) unsafe fn paint(dc: HDC, strip: RECT, thumbs: bool) -> i32 {
    let buttons = slots(strip);
    for (r, selected, grid) in [
        (buttons[0], !thumbs, false),
        (buttons[1], thumbs && !viewmode::list(), true),
    ] {
        if selected {
            fill_rect_solid(dc, &r, pal().accent);
            let inner = rc(r.left + 1, r.top + 1, r.right - 1, r.bottom - 1);
            fill_rect_solid(dc, &inner, mix(listbg(), pal().accent, 0.11));
        }
        let ink = if winrust_common::style::style().light() { winrust_common::style::rgb(80, 80, 80) } else { pal().text };
        let x = (r.left + r.right - sc(11)) / 2;
        let y = (r.top + r.bottom - sc(10)) / 2;
        let line = |top| fill_rect_solid(dc, &rc(x, top, x + sc(11), top + 1), ink);
        if grid {
            line(y);
            line(y + sc(8));
            fill_rect_solid(dc, &rc(x, y, x + 1, y + sc(8)), ink);
            fill_rect_solid(dc, &rc(x + sc(11) - 1, y, x + sc(11), y + sc(8)), ink);
            line(y + sc(10));
        } else {
            for k in 0..4 { line(y + sc(k * 3)); }
        }
    }
    buttons[0].left - sc(6)
}

pub(crate) unsafe fn press(h: HWND, lp: LPARAM) -> bool {
    if !crate::windows11() { return false; }
    let mut area = RECT::default();
    GetClientRect(h, &mut area);
    area.top = area.bottom - status_height();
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
        let [a, b] = slots(rc(0, 0, sc(344), status_height()));
        assert_eq!(a.right, b.left);
        assert!(a.left > sc(270) && b.right < sc(344));
        assert!(a.bottom > a.top && b.right > b.left);
    }
    set_dpi(96);
}
