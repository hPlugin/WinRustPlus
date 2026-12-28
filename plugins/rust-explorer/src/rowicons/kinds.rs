//! Resolve type labels on the same worker and in the same shell call as type icons.
use super::*;

thread_local! {
    static LABELS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

pub(super) fn lookup(key: &str) -> (i32, String) {
    let name = format!("x{key}");
    if !crate::windows11() { return (general_icon(&name, false), String::new()); }
    let mut info: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let flags = SHGFI_SYSICONINDEX | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES | SHGFI_TYPENAME;
    unsafe {
        SHGetFileInfoW(w(&name).as_ptr(), 0x80, &mut info, size_of::<SHFILEINFOW>() as u32, flags);
    }
    let raw = info.szTypeName;
    let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    (info.iIcon, String::from_utf16_lossy(&raw[..end]))
}

pub(super) fn remember(key: &str, value: String) -> bool {
    if value.is_empty() { return false; }
    LABELS.with_borrow_mut(|map| {
        if map.len() >= 4096 { return false; }
        map.insert(key.into(), value);
        true
    })
}

pub(super) fn reset() { LABELS.with_borrow_mut(HashMap::clear); }

pub(crate) fn draw_type(name: &str, folder: bool, draw: impl FnOnce(&str)) {
    if !folder && crate::windows11() {
        let file = name.rsplit('\\').next().unwrap_or(name);
        if let Some(i) = file.rfind('.').filter(|&i| i > 0) {
            let suffix = &file[i..];
            let cached = LABELS.with_borrow(|labels| {
                if let Some(label) = labels.get(suffix) {
                    draw(label);
                } else if let Some(label) = labels.get(&suffix.to_lowercase()) {
                    draw(label);
                } else {
                    return Some(draw);
                }
                None
            });
            if let Some(fallback) = cached { fallback(&type_text(name, false)); }
            return;
        }
    }
    draw(&type_text(name, folder));
}

#[test]
fn label_cache_skips_failed_resolutions_and_clears_on_association_change() {
    reset();
    assert!(!remember(".test", String::new()));
    assert!(remember(".test", "Example".into()));
    LABELS.with_borrow(|m| assert_eq!(m[".test"], "Example"));
    reset();
    LABELS.with_borrow(|m| assert!(m.is_empty()));
}
