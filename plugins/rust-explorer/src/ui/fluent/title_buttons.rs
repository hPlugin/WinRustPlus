//! Windows caption hit codes also expose the maximize target to Snap Layouts.
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};

thread_local! {
    static POINTER: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

fn rects(width: i32) -> [(u32, RECT); 3] {
    [(HTMINBUTTON, 3), (HTMAXBUTTON, 2), (HTCLOSE, 1)].map(|(key, n)| {
        (key, rc(width - sc(46 * n), 0, width - sc(46 * (n - 1)), sc(32)))
    })
}

pub(crate) fn strip_limit(width: i32) -> i32 {
    // A blank drag target remains even when tabs overflow.
    (rects(width)[0].1.left - sc(32)).max(0)
}

pub(super) fn at(width: i32, p: POINT) -> u32 {
    rects(width).into_iter().find(|(_, r)| inside(r, p.x, p.y)).map_or(0, |(key, _)| key)
}

unsafe fn dirty() {
    let tab = ST.with(|s| s.try_borrow().map_or(ptr::null_mut(), |s| s.tab));
    if tab.is_null() { return; }
    let mut r = RECT::default();
    GetClientRect(tab, &mut r);
    r.left = rects(r.right)[0].1.left;
    r.bottom = sc(32);
    InvalidateRect(tab, &r, 0);
}

unsafe fn update(hot: u32, held: u32) {
    if POINTER.replace((hot, held)) != (hot, held) { dirty(); }
}

pub(super) unsafe fn clear() {
    update(0, 0);
}

fn command(held: u32, released: u32, zoomed: bool) -> Option<u32> {
    if held != released { return None; }
    match held {
        HTMINBUTTON => Some(SC_MINIMIZE),
        HTMAXBUTTON if zoomed => Some(SC_RESTORE),
        HTMAXBUTTON => Some(SC_MAXIMIZE),
        HTCLOSE => Some(SC_CLOSE),
        _ => None,
    }
}

pub(super) unsafe fn message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let code = wp as u32;
    let button = matches!(code, HTMINBUTTON | HTMAXBUTTON | HTCLOSE);
    let held = POINTER.get().1;
    match msg {
        WM_NCACTIVATE => dirty(),
        WM_NCMOUSEMOVE => {
            update(if button { code } else { 0 }, held);
            if button {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                return Some(0);
            }
        }
        WM_NCMOUSELEAVE => update(0, held),
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button => {
            SetCapture(h);
            update(code, code);
            return Some(0);
        }
        WM_MOUSEMOVE | WM_LBUTTONUP | WM_NCLBUTTONUP if held != 0 => {
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            let mut p = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
            if msg == WM_NCLBUTTONUP { ScreenToClient(h, &mut p); }
            let over = at(r.right, p);
            if msg == WM_MOUSEMOVE {
                update(if held == over { over } else { 0 }, held);
            } else {
                clear();
                if GetCapture() == h { ReleaseCapture(); }
                if let Some(cmd) = command(held, over, IsZoomed(h) != 0) {
                    PostMessageW(h, WM_SYSCOMMAND, cmd as usize, 0);
                }
            }
            return Some(0);
        }
        WM_CAPTURECHANGED | WM_CANCELMODE if held != 0 => clear(),
        _ => {}
    }
    None
}

pub(super) unsafe fn paint(dc: HDC, h: HWND, width: i32) {
    let (hot, held) = POINTER.get();
    let fg = if GetForegroundWindow() == h { pal().text } else { pal().dim };
    let old = SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
    for (code, rect) in rects(width) {
        let glyph = match code {
            HTMINBUTTON => "\u{E921}",
            HTMAXBUTTON if IsZoomed(h) != 0 => "\u{E923}",
            HTMAXBUTTON => "\u{E922}",
            _ => "\u{E8BB}",
        };
        let mut ink = fg;
        if hot == code {
            let color = if code == HTCLOSE {
                ink = winrust_common::style::rgb(255, 255, 255);
                let red = winrust_common::style::rgb(196, 43, 28);
                if held == code { mix(red, pal().bg, 0.18) } else { red }
            } else {
                mix(pal().bg, pal().text, if held == code { 0.18 } else { 0.12 })
            };
            fill_rect_solid(dc, &rect, color);
        }
        text(dc, glyph, rect, ink, DT_CENTER);
    }
    SelectObject(dc, old);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_must_match_the_button_that_took_capture() {
        assert_eq!(command(HTCLOSE, HTMAXBUTTON, false), None);
        assert_eq!(command(HTCLOSE, 0, false), None);
        assert_eq!(command(HTCLOSE, HTCLOSE, false), Some(SC_CLOSE));
        assert_eq!(command(HTMINBUTTON, HTMINBUTTON, false), Some(SC_MINIMIZE));
        assert_eq!(command(HTMAXBUTTON, HTMAXBUTTON, false), Some(SC_MAXIMIZE));
        assert_eq!(command(HTMAXBUTTON, HTMAXBUTTON, true), Some(SC_RESTORE));
    }
}
