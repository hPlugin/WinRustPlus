#![allow(unsafe_op_in_unsafe_fn)]
//! The three sections of the left pane — Quick access, Drives and Network: each heading folds its rows on a click.
//! The folded state lasts while the window is open (no file is written).
use super::*;
use super::nav_pins::NAV;
use std::cell::Cell;
use std::path::PathBuf;

mod save;
pub(crate) mod namespace;
pub(crate) use save::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section { Quick, Drives, Network, Linux }

thread_local! { static FOLDED: Cell<u8> = Cell::new(initial_folds(crate::windows11())); }

fn initial_folds(modern: bool) -> u8 {
    if modern { bit(Section::Network) | bit(Section::Linux) } else { 0 }
}

fn bit(s: Section) -> u8 { 1 << s as u8 }

/// Whether this window shows section `s` folded.
pub fn section_folded(s: Section) -> bool { FOLDED.get() & bit(s) != 0 }

/// Folds or unfolds section `s`; the caller lays the pane out again (`nav_refresh`).
pub fn set_section_folded(s: Section, folded: bool) {
    let b = bit(s);
    FOLDED.set(if folded { FOLDED.get() | b } else { FOLDED.get() & !b });
}

fn drives_label() -> &'static str { t!("Диски", "Drives", ar: "محركات الأقراص", ja: "ドライブ", pt: "Unidades", zh: "磁盘分区", cs: "Disky", es: "Unidades", de: "Laufwerke", fr: "Lecteurs", tr: "Sürücüler", tw: "磁碟分區", ko: "드라이브", uk: "Диски", pl: "Dyski") }
pub(crate) fn network_label() -> &'static str { t!("Сеть", "Network", ar: "الشبكة", ja: "ネットワーク", pt: "Rede", zh: "网络", cs: "Síť", es: "Red", de: "Netzwerk", fr: "Réseau", tr: "Ağ", tw: "網路", ko: "네트워크", uk: "Мережа", pl: "Sieć") }

fn head(sec: Section, title: &str) -> NavItem {
    NavItem { title: title.into(), path: PathBuf::new(), glyph: "", cap: None, sec: Some(sec) }
}

fn drive_item(d: &Drive) -> NavItem {
    NavItem {
        title: d.title.clone(), path: PathBuf::from(&d.root), glyph: if d.icon == SIID_DRIVENET { "\u{E8CE}" } else { "\u{EDA2}" },
        cap: if crate::windows11() { None } else { d.cap }, sec: None,
    }
}

/// Paints a section heading: hover/drop tint, the hairline above it (not above the first), its title and fold chevron.
pub(crate) unsafe fn paint_heading(dc: HDC, it: &NavItem, i: usize, y: i32, right: i32, hot: i32, pin_hot: bool, f_head: HFONT, f_glyph: HFONT) {
    let drop = pin_hot && i == 0; // the Quick access heading is the drop target for pinning
    let hud = hot == i as i32;
    if drop || hud { fill(dc, rc(sc(8), y, right, y + sc(compact::cur().nav_head)), pal().hover, sc(8)); }
    if i > 0 { fill(dc, rc(sc(16), y, right - sc(8), y + sc(1).max(1)), pal().line, 0); } // hairline above each section but the first
    let ink = if drop { pal().accent } else if hud { pal().text } else { pal().dim };
    let chevron = if it.sec.is_some_and(section_folded) { "\u{E76C}" } else { "\u{E70D}" };
    if crate::windows11() {
        let end = y + sc(compact::cur().nav_head);
        SelectObject(dc, kept_font(10, 400, winrust_common::style::icon_face()) as HFONT);
        text(dc, chevron, rc(sc(8), y, sc(26), end), ink, DT_CENTER);
        SelectObject(dc, f_head);
        text(dc, &it.title, rc(sc(34), y, right - sc(6), end), if drop { ink } else { pal().text }, DT_LEFT);
        return;
    }
    SelectObject(dc, f_head);
    text(dc, &it.title.to_uppercase(), rc(sc(18), y + sc(6), right - sc(22), y + sc(compact::cur().nav_head)), ink, DT_LEFT);
    // a chevron at the right: a click on the heading folds or unfolds its section
    SelectObject(dc, f_glyph);
    text(dc, chevron, rc(right - sc(22), y + sc(6), right - sc(2), y + sc(compact::cur().nav_head)), ink, DT_CENTER);
}

pub fn nav_init(h: HWND) {
    NAVWND.set(h as isize);
    let modern = crate::windows11();
    super::nav_pins::initial::begin(h);
    NAVPINHOT.set(false);
    let mut v = vec![head(Section::Quick, pins::heading())];
    let mut pin_count = 0;
    QUICK_ROWS.set(0);
    if modern || !section_folded(Section::Quick) {
        v.push(NavItem { title: crate::home_label().into(), path: PathBuf::from(crate::HOME), glyph: "\u{E80F}", cap: None, sec: None });
        if modern {
            v.push(namespace::gallery());
            v.push(namespace::separator());
        }
    }
    if !section_folded(Section::Quick) {
        let (rows, count) = quick_rows();
        pin_count = count;
        QUICK_ROWS.set(rows.len());
        v.extend(rows);
        if let Some(p) = onedrive().filter(|_| !onedrive_hidden()) {
            v.push(NavItem { title: "OneDrive".into(), path: p, glyph: ONEDRIVE_GLYPH, cap: None, sec: None });
        }
        if !modern && recent_allowed() { v.push(NavItem { title: recent_label().into(), path: RECENT.into(), glyph: "\u{E823}", cap: None, sec: None }); }
        let favorites = labels::folders();
        if !favorites.is_empty() {
            let folded = labels::folded();
            v.push(NavItem { title: labels::favorites_label().into(), path: FAVORITES.into(), glyph: if folded { "\u{E76C}" } else { "\u{E70D}" }, cap: None, sec: None });
            if !folded { v.extend(favorites.into_iter().map(|p| NavItem { title: label(&p), path: p, glyph: FAVORITE_GLYPH, cap: None, sec: None })); }
        }
        if !modern { v.push(NavItem { title: t!("Корзина", "Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик", pl: "Kosz").into(), path: PathBuf::from(crate::BIN), glyph: "\u{E74D}", cap: None, sec: None }); }
    }
    if modern || !section_folded(Section::Quick) {
        if modern { v.push(namespace::separator()); }
        v.push(NavItem { title: pc_label().into(), path: THIS_PC.into(), glyph: "\u{E7F4}", cap: None, sec: modern.then_some(Section::Drives) });
    }
    let drives = drive_inventory();
    if !modern { v.push(head(Section::Drives, drives_label())); }
    if !section_folded(Section::Drives) {
        v.extend(drives.iter().filter(|d| d.icon != SIID_DRIVENET).map(drive_item));
    }
    if modern {
        v.push(NavItem { title: network_label().into(), path: crate::NETWORK.into(), glyph: "\u{E968}", cap: None, sec: Some(Section::Network) });
    } else {
        v.push(head(Section::Network, network_label()));
    }
    if !section_folded(Section::Network) {
        v.push(NavItem { title: t!("Компьютеры в сети", "Network computers", ar: "أجهزة الشبكة", ja: "ネットワークのコンピューター", pt: "Computadores da rede", zh: "网络计算机", cs: "Počítače v síti", es: "Equipos de la red", de: "Netzwerkcomputer", fr: "Ordinateurs du réseau", tr: "Ağdaki bilgisayarlar", tw: "網路電腦", ko: "네트워크 컴퓨터", uk: "Комп'ютери в мережі", pl: "Komputery w sieci").into(), path: crate::NETWORK.into(), glyph: "\u{E968}", cap: None, sec: None });
        v.extend(drives.iter().filter(|d| d.icon == SIID_DRIVENET).map(drive_item));
        if !modern { v.extend(wsl_distros().into_iter().map(namespace::distro)); }
        if !crate::sh::portable_devices().is_empty() {
            v.push(NavItem { title: crate::sh::PORTABLE.into(), path: PathBuf::from(crate::sh::PORTABLE), glyph: "\u{E8EA}", cap: None, sec: None }); // cell phone glyph
        }
        if !modern { v.push(NavItem { title: t!("Подключить сетевой диск…", "Map network drive…", ar: "تعيين محرك أقراص الشبكة…", ja: "ネットワーク ドライブの割り当て…", pt: "Mapear unidade de rede…", zh: "映射网络驱动器…", es: "Conectar a unidad de red…", fr: "Connecter un lecteur réseau…", ko: "네트워크 드라이브 연결…", tw: "連線網路磁碟機…", uk: "Підключити мережевий диск…", de: "Netzlaufwerk verbinden…", pl: "Mapuj dysk sieciowy…").into(), path: PathBuf::from(MAPDRIVE), glyph: "\u{E710}", cap: None, sec: None }); }
    }
    if modern { namespace::linux(&mut v); }
    set_save_row(&mut v, place_to_save().is_some());
    DRIVES.set(drives);
    nav_icons::ask_again();
    PIN_COUNT.set(pin_count);
    NAV.with_borrow_mut(|n| *n = v);
    super::nav_paint::selection::reset();
}

#[cfg(test)]
mod tests {
    use super::{Section, section_folded, set_section_folded};

    #[test]
    fn network_and_linux_start_folded_only_in_windows_11() {
        assert_eq!(super::initial_folds(false), 0);
        assert_eq!(super::initial_folds(true), super::bit(Section::Network) | super::bit(Section::Linux));
    }

    #[test]
    fn sections_fold_independently() {
        set_section_folded(Section::Drives, true);
        assert!(section_folded(Section::Drives));
        assert!(!section_folded(Section::Quick) && !section_folded(Section::Network));
        set_section_folded(Section::Quick, true);
        set_section_folded(Section::Drives, false);
        assert!(section_folded(Section::Quick) && !section_folded(Section::Drives) && !section_folded(Section::Network));
        set_section_folded(Section::Network, true);
        assert!(section_folded(Section::Quick) && section_folded(Section::Network));
        set_section_folded(Section::Quick, false);
        set_section_folded(Section::Network, false);
        assert!(!section_folded(Section::Quick) && !section_folded(Section::Drives) && !section_folded(Section::Network));
    }
}
