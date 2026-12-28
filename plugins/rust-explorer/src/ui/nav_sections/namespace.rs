use super::*;
use winrust_common::reg::get_dword;

pub(crate) const GALLERY: &str = "::{E88865EA-0E1C-4E20-9AA6-EDCD0212C87C}";
pub(crate) const LINUX: &str = "::{B2B4A4D1-2754-4140-A2EB-9A76D9D7CDC6}";

fn pane_namespace(id: &str) -> bool {
    let path = format!(r"Software\Classes\CLSID\{}", &id[2..]);
    get_dword(&format!(r"HKCU\{path}"), "System.IsPinnedToNameSpaceTree")
        .or_else(|| get_dword(&format!(r"HKLM\{path}"), "System.IsPinnedToNameSpaceTree")) == Some(1)
}

pub(crate) fn separator() -> NavItem {
    NavItem { title: String::new(), path: PathBuf::new(), glyph: "", cap: None, sec: None }
}

pub(crate) fn divider(row: &NavItem) -> bool {
    row.path.as_os_str().is_empty() && row.sec.is_none() && row.glyph.is_empty()
}

pub(crate) fn gallery() -> NavItem {
    let title = t!("Галерея", "Gallery", de: "Galerie", fr: "Galerie", es: "Galería", pt: "Galeria", ja: "ギャラリー", zh: "图库", tw: "圖庫", uk: "Галерея", pl: "Galeria");
    NavItem { title: title.into(), path: PathBuf::new(), glyph: "\u{E91B}", cap: None, sec: None }
}

pub(crate) fn linux(rows: &mut Vec<NavItem>) {
    let distros = wsl_distros();
    if distros.is_empty() && !pane_namespace(LINUX) { return; }
    rows.push(NavItem {
        title: "Linux".into(), path: PathBuf::new(), glyph: "\u{E756}", cap: None,
        sec: (!distros.is_empty()).then_some(Section::Linux),
    });
    if !section_folded(Section::Linux) { rows.extend(distros.into_iter().map(distro)); }
}

pub(crate) fn distro(name: String) -> NavItem {
    NavItem {
        path: PathBuf::from(format!(r"\\wsl.localhost\{name}\")), title: name,
        glyph: "\u{E756}", cap: None, sec: None,
    }
}

/// Empty paths cannot be mistaken for real drop, rename or pin targets.
pub(crate) fn shell_target(row: &NavItem) -> Option<&'static str> {
    if !row.path.as_os_str().is_empty() { return None; }
    match row.glyph {
        "\u{E91B}" => Some(GALLERY),
        "\u{E756}" => Some(LINUX),
        _ => None,
    }
}

pub(crate) fn open(h: HWND, target: &str) {
    let address = w(&format!("shell:{target}"));
    if pane_namespace(target) {
        let result = unsafe {
            ShellExecuteW(h, w("open").as_ptr(), address.as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL)
        };
        if result as isize > 32 { return; }
    }
    if target == GALLERY {
        let pictures = KNOWN_FOLDERS.with(|known| {
            known.get()?.iter().find(|f| f.glyph == "\u{E91B}").map(|f| f.path.clone())
        });
        if let Some(path) = pictures { crate::open_path(h, path); }
    }
}

#[test]
fn shell_rows_do_not_take_files_as_drop_targets() {
    let photos = gallery();
    assert_eq!(shell_target(&photos), Some(GALLERY));
    assert!(!divider(&photos));
    assert!(divider(&separator()));
    assert_eq!(shell_target(&distro("Ubuntu".into())), None);
}
