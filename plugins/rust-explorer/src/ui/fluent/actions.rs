use super::*;

pub(crate) unsafe fn sort_menu(h: HWND) {
    if showing_drives() { return; }
    let col = SORT_COL.load(Relaxed);
    let asc = SORT_ASC.load(Relaxed);
    let labels = [
        t!("Имя", "Name", tw: "名稱"),
        t!("Дата изменения", "Date modified", tw: "修改日期"),
        t!("Тип", "Type", tw: "類型"),
        t!("Размер", "Size", tw: "大小"),
    ];
    let m = CreatePopupMenu();
    if m.is_null() { return; }
    for (i, label) in labels.iter().enumerate() {
        menu::item(m, i + 1, "", label, i == col);
    }
    menu::sep(m);
    menu::item(m, 5, "\u{E74A}", t!("По возрастанию", "Ascending", tw: "遞增"), asc);
    menu::item(m, 6, "\u{E74B}", t!("По убыванию", "Descending", tw: "遞減"), !asc);
    let id = menu::track_at(h, m, super::super::layout::sort_menu_anchor());
    let (to, direction) = match id {
        1..=4 => ((id - 1) as usize, asc),
        5 | 6 => (col, id == 5),
        _ => return,
    };
    if (col, asc) != (to, direction) {
        sort_column(h, ST.with_borrow(|st| st.list), to, direction);
    }
}

pub(crate) unsafe fn share_menu(h: HWND) {
    let (_, _, paths) = selected();
    if paths.is_empty() { return; }
    let paths = match real_paths(&paths) {
        Ok(p) => p,
        Err(e) => { warn(h, &e); return; }
    };
    let entries = share::build_entries(&paths);
    let m = CreatePopupMenu();
    if m.is_null() { return; }
    for entry in &entries {
        if entry.sep_before { menu::sep(m); }
        menu::item(m, entry.id as usize, entry.glyph, &entry.label, false);
    }
    let id = menu::track(h, m);
    if id > 0 { share::execute(h, id as u32, &entries, &paths); }
}
