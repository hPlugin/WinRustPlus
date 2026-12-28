//! Share the first row with the frame. The HWND keeps WS_OVERLAPPEDWINDOW and its
//! system menu. Only the caption is reclaimed, so Windows still owns the other edges.
use super::*;
use super::title_buttons as buttons;

thread_local! {
    static FULL_SCREEN: Cell<bool> = const { Cell::new(false) };
}

fn enabled() -> bool {
    crate::windows11() && !FULL_SCREEN.get()
}

pub(crate) use super::title_buttons::strip_limit as reserved_width;

pub(crate) fn strip_width(width: i32) -> i32 {
    if enabled() { reserved_width(width) } else { width }
}

unsafe fn calc_size(h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // RECT for FALSE, the first RECT of NCCALCSIZE_PARAMS for TRUE. Do not retain
    // a mutable Rust reference across the call that writes the native borders.
    let rect = lp as *mut RECT;
    let original = *rect;
    DefWindowProcW(h, WM_NCCALCSIZE, wp, lp);
    // When maximized, Windows moves the invisible resize frame off the monitor.
    let inset = if IsZoomed(h) != 0 { ((*rect).left - original.left).max(0) } else { 0 };
    (*rect).top = (original.top + inset).min((*rect).bottom);
    0
}

fn classify(width: i32, p: POINT, zoomed: bool, over_control: impl FnOnce() -> bool) -> u32 {
    if !zoomed && p.y < sc(5) {
        if p.x < sc(9) { return HTTOPLEFT; }
        if p.x >= width - sc(9) { return HTTOPRIGHT; }
        return HTTOP;
    }
    let button = buttons::at(width, p);
    if button != 0 { return button; }
    if over_control() { HTCLIENT } else { HTCAPTION }
}

fn from_screen(lp: LPARAM) -> POINT {
    POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 }
}

unsafe fn hit(h: HWND, lp: LPARAM) -> Option<u32> {
    let mut p = from_screen(lp);
    if ScreenToClient(h, &mut p) == 0 || p.y < 0 || p.y >= sc(40) { return None; }
    let mut client = RECT::default();
    GetClientRect(h, &mut client);
    if !inside(&client, p.x, p.y) { return None; }
    Some(classify(client.right, p, IsZoomed(h) != 0, || {
        let n = ST.with(|s| s.try_borrow().map_or(1, |s| s.tabs.len()));
        tab_bar::over_controls(client.right, n, p)
    }))
}

/// The tab row is a child HWND covering the entire top of the client area.
/// Forward only the frame to its parent, keeping tab drag and scroll on the child.
pub(crate) unsafe fn pass_to_frame(chrome: HWND, lp: LPARAM) -> bool {
    enabled() && hit(GetParent(chrome), lp).is_some_and(|code| code != HTCLIENT)
}

pub(crate) unsafe fn message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if matches!(msg, WM_SETTINGCHANGE | WM_THEMECHANGED) {
        CONTRAST.set(winrust_common::style::high_contrast());
    }
    if msg == crate::wm::WM_CLIPCUE || (msg == WM_ACTIVATE && wp & 0xffff != WA_INACTIVE as usize) {
        commands::clipboard_changed();
    }
    if msg == WM_STYLECHANGED && wp as i32 == GWL_STYLE {
        // F11 removes the caption. Keep the tabs but detach the frame until F11 again.
        FULL_SCREEN.set(GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == 0);
        buttons::clear();
    }
    if !enabled() { return None; }
    match msg {
        WM_NCCALCSIZE if lp != 0 => Some(calc_size(h, wp, lp)),
        WM_NCHITTEST => hit(h, lp).map(|code| code as LRESULT),
        WM_GETMINMAXINFO if lp != 0 => {
            let min = &mut (*(lp as *mut MINMAXINFO)).ptMinTrackSize;
            min.x = min.x.max(sc(344));
            min.y = min.y.max(sc(240));
            Some(0)
        }
        // HTCAPTION leaves move, double-click, right-click and keyboard commands to Windows.
        _ => buttons::message(h, msg, wp, lp),
    }
}

pub(crate) fn background() -> u32 {
    light_surface(232, mix(pal().bg, pal().text, 0.046))
}

/// Only the stock icon is needed. Never open a tab path on the paint thread.
pub(crate) unsafe fn folder_icon(dc: HDC, tab: RECT) -> bool {
    thread_local! {
        static FOLDER: i32 = stock_icon(SIID_FOLDER);
        static SIZE_CACHE: Cell<(isize, u32, i32, i32)> = const { Cell::new((0, 0, 0, 0)) };
    }
    let index = FOLDER.with(|icon| *icon);
    let icons = small_icons();
    if index < 0 || icons == 0 { return false; }
    let (list, dpi, mut width, mut height) = SIZE_CACHE.get();
    if list != icons || dpi != DPI_GEN.get() {
        if ImageList_GetIconSize(icons as _, &mut width, &mut height) == 0 { return false; }
        SIZE_CACHE.set((icons, DPI_GEN.get(), width, height));
    }
    if width > sc(24) || height > tab.bottom - tab.top { return false; }
    let x = tab.left + sc(16) - width / 2;
    let y = (tab.top + tab.bottom - height) / 2;
    ImageList_Draw(icons as _, index, dc, x, y, ILD_TRANSPARENT) != 0
}

pub(crate) unsafe fn paint(dc: HDC, chrome: HWND, width: i32) {
    if enabled() { buttons::paint(dc, GetParent(chrome), width); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_edges_and_buttons_follow_dpi() {
        for dpi in [96, 120, 144, 192, 240] {
            set_dpi(dpi);
            let width = sc(480);
            let at = |x, y, zoomed| classify(width, POINT { x: sc(x), y: sc(y) }, zoomed, || false);
            assert_eq!(at(1, 1, false), HTTOPLEFT);
            assert_eq!(at(200, 1, false), HTTOP);
            assert_eq!(at(479, 1, false), HTTOPRIGHT);
            assert_eq!(at(479, 1, true), HTCLOSE);
            assert_eq!(at(410, 15, false), HTMAXBUTTON);
            assert_eq!(at(365, 15, false), HTMINBUTTON);
            assert_eq!(at(300, 18, false), HTCAPTION);
            assert_eq!(classify(width, POINT { x: sc(30), y: sc(18) }, false, || true), HTCLIENT);
        }
        set_dpi(96);
    }

    #[test]
    fn negative_screen_coordinates_are_signed() {
        let point = from_screen(0xffe6_ff9cu32 as LPARAM);
        assert_eq!((point.x, point.y), (-100, -26));
    }
}
