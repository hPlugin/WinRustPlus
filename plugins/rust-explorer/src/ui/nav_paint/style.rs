#![allow(unsafe_op_in_unsafe_fn)]
use super::*;

pub(super) unsafe fn background(dc: HDC, area: RECT) {
    if crate::windows11() {
        fill_rect_solid(dc, &area, listbg());
    } else {
        fill_rect_solid(dc, &area, pal().bg);
        winrust_common::style::backdrop(dc, area, sc(100) as f32 / 100.0);
    }
}

pub(super) unsafe fn highlight(dc: HDC, r: RECT, hover: f32, active: f32, pressed: f32) {
    if hover.max(active) <= 0.01 && pressed <= 0.0 { return; }
    if crate::windows11() {
        let opacity = (0.055 * hover + 0.17 * active + 0.06 * pressed).min(0.23);
        let shade = mix(listbg(), pal().text, opacity);
        fill_rect_solid(dc, &r, shade);
        if active > 0.9 {
            let frame = mix(shade, pal().text, 0.31);
            fill_rect_solid(dc, &rc(r.left, r.top, r.right, r.top + 1), frame);
            fill_rect_solid(dc, &rc(r.left, r.bottom - 1, r.right, r.bottom), frame);
            fill_rect_solid(dc, &rc(r.left, r.top, r.left + 1, r.bottom), frame);
            fill_rect_solid(dc, &rc(r.right - 1, r.top, r.right, r.bottom), frame);
        }
        return;
    }
    let base = mix(mix(pal().bg, pal().hover, hover), pal().active, active);
    fill(dc, r, mix(base, pal().accent, 0.3 * pressed), sc(10));
    if active > 0.01 {
        let line = rc(r.left, r.top + sc(10), r.left + sc(3), r.bottom - sc(10));
        fill(dc, line, mix(pal().active, pal().accent, active), sc(3));
    }
}

pub(super) fn fonts() -> (HFONT, HFONT, HFONT, HFONT) {
    let modern = crate::windows11();
    let face = if modern { "Segoe UI" } else { ui_face() };
    (
        kept_font(13, 400, face) as HFONT,
        kept_font(if modern { 13 } else { 12 }, 600, face) as HFONT,
        kept_font(16, 400, winrust_common::style::icon_face()) as HFONT,
        kept_font(11, 400, face) as HFONT,
    )
}

pub(super) fn icon_metrics() -> (isize, i32, i32) {
    let list = small_icons();
    let (mut width, mut height) = (0, 0);
    if list != 0 { unsafe { ImageList_GetIconSize(list as _, &mut width, &mut height); } }
    (list, width, height)
}

/// Only the disclosure arrow folds a branch. Its label still opens the folder.
pub(super) fn toggle_at(row: &NavItem, x: i32) -> Option<Section> {
    row.sec.filter(|_| row.path.as_os_str().is_empty() || x < sc(31))
}

pub(super) unsafe fn branch(dc: HDC, area: RECT, folded: bool, glyph: HFONT, drive: bool) {
    SelectObject(dc, glyph);
    let icon = if folded { "\u{E76C}" } else { "\u{E70D}" };
    let center = sc(if drive { 26 } else { 17 });
    let ink = if folded { pal().dim } else { pal().text };
    text(dc, icon, rc(center - sc(9), area.top, center + sc(9), area.bottom), ink, DT_CENTER);
}

pub(super) unsafe fn pin(dc: HDC, x: i32, y: i32) {
    let points = [(-5,5), (-2,1), (-4,-1), (-1,-2), (0,-4), (1,-5), (5,-1),
        (4,0), (2,1), (1,4), (-1,2)].map(|(dx,dy)| POINT { x: x + sc(dx), y: y + sc(dy) });
    let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    let ink = if winrust_common::style::style().light() {
        winrust_common::style::rgb(148, 159, 165)
    } else {
        mix(listbg(), pal().dim, 0.72)
    };
    let color = SetDCBrushColor(dc, ink);
    Polygon(dc, points.as_ptr(), points.len() as i32);
    SetDCBrushColor(dc, color);
    SelectObject(dc, pen);
    SelectObject(dc, brush);
}

pub(super) fn depth(row: &NavItem, drive: bool) -> i32 {
    if !crate::windows11() { return 0; }
    if folders::child(row) { return sc(16); }
    if drive || (row.sec.is_none() && (crate::is_network(&row.path) || row.path.starts_with(r"\\wsl.localhost\"))) { return sc(8); }
    0
}

pub(super) unsafe fn pin_at(dc: HDC, line: RECT, end: i32, f_pin: HFONT, f_txt: HFONT) {
    if crate::windows11() {
        pin(dc, end - sc(8), (line.top + line.bottom) / 2);
    } else {
        SelectObject(dc, f_pin);
        text(dc, "\u{E840}", rc(end - sc(16), line.top, end, line.bottom), pal().dim, DT_CENTER);
        SelectObject(dc, f_txt);
    }
}

#[test]
fn disclosure_arrow_and_folder_label_have_distinct_actions() {
    let mut row = NavItem {
        path: THIS_PC.into(), title: String::new(), glyph: "", cap: None, sec: Some(Section::Drives),
    };
    assert!(matches!(toggle_at(&row, sc(17)), Some(Section::Drives)));
    assert!(toggle_at(&row, sc(32)).is_none());
    row.path.clear();
    assert!(matches!(toggle_at(&row, sc(80)), Some(Section::Drives)));
}
