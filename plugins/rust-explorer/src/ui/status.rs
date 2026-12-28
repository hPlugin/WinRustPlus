#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use winrust_common::{backbuf::BackBuffer, tf};

/// Repaints the strip left of the list. The main window draws it, with a piece of the header when the list shows details,
/// so a list that changes its view leaves the old piece there.
pub(crate) unsafe fn margin_dirty(list: HWND) {
    let parent = GetParent(list);
    let mut r: RECT = std::mem::zeroed();
    if parent.is_null() || GetClientRect(list, &mut r) == 0 { return; }
    MapWindowPoints(list, parent, &mut r as *mut RECT as *mut POINT, 2);
    InvalidateRect(parent, &rc(r.left - list_margin(), r.top, r.left, r.bottom), 0);
}

/// Item / selection counts and the sort order, along the bottom edge.
pub unsafe fn paint_status(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(h, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    // off screen first: a running copy repaints this five times a second, and the plain ground was seen before its glow and text
    thread_local!(static FRAME: BackBuffer = const { BackBuffer::new() });
    let dc = FRAME.with(|f| f.get(wdc, cr.right, cr.bottom));
    if dc.is_null() { EndPaint(h, &ps); return; }
    // The window paints the left margin. The list and its header paint the right one, before the scrollbar.
    let (top, bottom) = (chrome_height(cr.right), cr.bottom - status_height());
    let nav = NAVWND.get() as HWND;
    let mut nw = if cr.right > sc(760) { sc(clamp_nav_w(nav_w_vis().round() as i32, cr.right, SCALE.get())) } else { 0 };
    if !nav.is_null() {
        let mut nr: RECT = std::mem::zeroed();
        if GetWindowRect(nav, &mut nr) != 0 {
            let mut p = POINT { x: nr.right, y: 0 };
            ScreenToClient(h, &mut p);
            nw = p.x.max(0);
        }
    }
    if bottom > top && ps.rcPaint.top < bottom {
        let right = nw + list_margin();
        fill(dc, rc(nw, top, right, bottom), listbg(), 0);
        let list = ST.with(|c| c.try_borrow().ok().map_or(ptr::null_mut(), |s| s.list));
        let hdr: HWND = if crate::windows11() || list.is_null() { ptr::null_mut() } else { SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND };
        let mut hr: RECT = std::mem::zeroed();
        if !hdr.is_null() && IsWindowVisible(hdr) != 0 && GetClientRect(hdr, &mut hr) != 0 && hr.bottom > 0 {
            let hg = rc(nw, top, right, (top + hr.bottom).min(bottom));
            fill(dc, hg, pal().bg, 0);
            winrust_common::style::backdrop(dc, hg, sc(100) as f32 / 100.0);
        }
        // the drag box of a margin drag also covers the margin strip between the pane and the list
        if let Some(mr) = marquee_rect_for(list) {
            let mut m = mr;
            MapWindowPoints(list, h, &mut m as *mut RECT as *mut POINT, 2);
            draw_marquee(dc, rc(nw, top, right, bottom), m);
        }
        BitBlt(wdc, nw, top, right - nw, bottom - top, dc, nw, top, SRCCOPY);
    }

    let strip = rc(0, cr.bottom - status_height(), cr.right, cr.bottom);
    if ps.rcPaint.bottom <= strip.top {
        EndPaint(h, &ps);
        return;
    }
    let modern = crate::windows11();
    if modern {
        fill_rect_solid(dc, &strip, listbg());
    } else {
        fill_rect_solid(dc, &strip, pal().bg);
        winrust_common::style::backdrop(dc, strip, sc(100) as f32 / 100.0);
        fill(dc, rc(0, strip.top, cr.right, strip.top + 1), pal().line, 0);
    }
    let progress = crate::jobs::status_text();
    let snap = ST.with(|c| {
        c.try_borrow().ok().map(|s| {
            let drives = this_pc(&s.dir) && !searching();
            if progress.is_some() { return (0, 0, 0, drives); }
            let total = item_count(&s.rows, &s.hidden);
            let selected = SendMessageW(s.list, LVM_GETSELECTEDCOUNT, 0, 0) as usize;
            if selected == 0 { return (total, 0, 0, drives); }
            if selected == s.rows.len() {
                let (count, bytes) = selected_totals(&s.rows);
                return (total, count, bytes, drives);
            }
            // selected count and the total size of the selected files
            let (mut n, mut bytes, mut i) = (0usize, 0u64, -1isize);
            loop {
                i = SendMessageW(s.list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
                let Some(r) = usize::try_from(i).ok().and_then(|i| s.rows.get(i)) else { break };
                if r.hdr { continue; }
                n += 1;
                if r.size != SIZE_UNKNOWN { bytes = bytes.saturating_add(r.size); } // folders count once their size is known
            }
            (total, n, bytes, drives)
        })
    });
    if let Some((n, sel, bytes, drives)) = snap {
        let selected = |s: usize| tf!("выбрано: {}", "{} selected", ar: "تم تحديد {}", ja: "{} 個選択", pt: "{} selecionado(s)", zh: "已选择 {} 项", es: "{} seleccionados", de: "{} ausgewählt", fr: "{} élément(s) sélectionné(s)", tr: "{} seçili", tw: "已選取 {} 個項目", uk: "вибрано: {}", pl: "zaznaczono: {}", s);
        let left = progress.unwrap_or_else(|| {
            let total = if modern && matches!(winrust_common::lang!(), winrust_common::Lang::Ru) {
                format!("Элементов: {n}")
            } else {
                items_text(n)
            };
            let sep = if modern { "   │   " } else { "  \u{00B7}  " };
            match (sel, bytes) {
                (0, _) => total,
                (s, 0) => format!("{total}{sep}{}", selected(s)),
                (s, b) => format!("{total}{sep}{}{sep}{}", selected(s), size_text(b)),
            }
        });
        let by = [
            t!("Имя", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім'я", de: "Name", pl: "Nazwa"),
            t!("Дата", "Date", ar: "التاريخ", ja: "日付", pt: "Data", zh: "日期", es: "Fecha", de: "Datum", tr: "Tarih", tw: "日期", ko: "날짜", uk: "Дата", pl: "Data"),
            t!("Тип", "Type", ar: "النوع", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", tr: "Tür", tw: "類型", ko: "유형", uk: "Тип", pl: "Typ"),
            t!("Размер", "Size", ar: "الحجم", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір", pl: "Rozmiar"),
        ][SORT_COL.load(Relaxed).min(3)];
        let right = if modern || drives { String::new() } else { format!("{by} {}", if SORT_ASC.load(Relaxed) { "\u{2191}" } else { "\u{2193}" }) };
        let f = kept_font(12, 400, if modern { "Segoe UI" } else { ui_face() }) as HFONT;
        let of = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT as i32);
        let edge = strip.right - sc(14);
        let right_start = if modern {
            let thumbs = ST.with_borrow(|st| st.thumbs);
            status_views::paint(dc, strip, thumbs)
        } else if drives {
            edge
        } else {
            (edge - label_width(dc, &right) - sc(14)).max(edge / 2)
        };
        let ink = if modern { pal().text } else { pal().dim };
        text(dc, &left, rc(strip.left + sc(14), strip.top, right_start, strip.bottom), ink, DT_LEFT);
        if modern {
            let at = strip.left + sc(24) + label_width(dc, &left);
            if at < right_start {
                let color = mix(listbg(), pal().text, 0.045);
                fill_rect_solid(dc, &rc(at, strip.top + sc(6), at + 1, strip.bottom - sc(6)), color);
            }
        } else if !drives {
            text(dc, &right, rc(right_start, strip.top, edge, strip.bottom), pal().dim, DT_RIGHT);
        }
        SelectObject(dc, of);
    }
    BitBlt(wdc, 0, strip.top, cr.right, status_height(), dc, 0, strip.top, SRCCOPY);
    EndPaint(h, &ps);
}

// Ctrl+A already tells us every visible row is selected. Avoid a ListView message per item.
fn selected_totals(rows: &[Row]) -> (usize, u64) {
    rows.iter().filter(|r| !r.hdr).fold((0, 0u64), |(n, bytes), r| {
        let known = if r.size == SIZE_UNKNOWN { 0 } else { r.size };
        (n + 1, bytes.saturating_add(known))
    })
}

#[test]
fn full_selection_skips_headings_and_unknown_sizes_and_saturates() {
    let mut row = crate::row("sample".into(), None);
    row.size = 17;
    let mut heading = crate::row("group".into(), None);
    heading.hdr = true;
    heading.size = 42;
    let mut folder = crate::row("folder".into(), None);
    folder.size = SIZE_UNKNOWN;
    assert_eq!(selected_totals(&[row, heading, folder]), (2, 17));
    let mut a = crate::row("a".into(), None);
    a.size = u64::MAX - 1;
    let mut b = crate::row("b".into(), None);
    b.size = 5;
    assert_eq!(selected_totals(&[a, b]), (2, u64::MAX));
}

// insert_headers allocates a bucket per group even when all groups are expanded.
// The common ungrouped case needs no walk over the folder on every selection change.
fn item_count(rows: &[Row], hidden: &[Vec<Row>]) -> usize {
    if hidden.is_empty() { return rows.len(); }
    rows.iter().filter(|r| !r.hdr).count() + hidden.iter().map(Vec::len).sum::<usize>()
}

#[test]
fn totals_exclude_headings_but_include_collapsed_items() {
    let file = || crate::row("item".into(), None);
    assert_eq!(item_count(&[file(), file()], &[]), 2);
    let mut heading = file();
    heading.hdr = true;
    assert_eq!(item_count(&[heading, file()], &[vec![], vec![file(), file()]]), 3);
}

pub unsafe fn status_dirty(h: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    let strip = rc(0, cr.bottom - status_height(), cr.right, cr.bottom);
    InvalidateRect(h, &strip, 0);
    if checks::on() { // the box over the list tells whether all are selected
        let hdr = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |st| put(st.list, LVM_GETHEADER, 0, 0) as HWND));
        if !hdr.is_null() { InvalidateRect(hdr, ptr::null(), 0); }
    }
}
