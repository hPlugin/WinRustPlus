// Reference implementation from HuhDept/WinRust 222860d4, retained for differential tests only.
use super::*;

pub(crate) fn full_path(idx: &Index, drive: char, mut rec: u32) -> String {
    let mut parts = Vec::new();
    // depth cap guards against cycles in a corrupt index
    while let Some((parent, name)) = idx.get(rec) {
        parts.push(name);
        rec = parent;
        if parts.len() > 256 {
            break;
        }
    }
    parts.reverse();
    format!("{drive}:\\{}", parts.join("\\"))
}

pub(crate) fn excluded(idx: &Index, drive: char, mut rec: u32, rules: &[Exclude]) -> bool {
    let mut names = Vec::with_capacity(16);
    while let Some((parent, name)) = idx.get(rec) {
        names.push(name);
        rec = parent;
        if names.len() > 256 {
            break;
        }
    }
    names.reverse();
    rules.iter().any(|r| r.hides(drive, &names))
}

pub(crate) fn list_named(idx: &Index, drive: char, folder: &str, text: &str, rules: &[Exclude]) -> String {
    let folder = folder.replace('/', "\\").to_lowercase();
    // without the drive: `C:\Users\Docs` -> ["users", "docs"]
    let within: Vec<&str> = folder.split('\\').skip(1).filter(|c| !c.is_empty()).collect();
    let mut recs = idx.par_filter_map(|rec, n| (contains_ci(n, text) && below(idx, rec, &within) && !excluded(idx, drive, rec, rules)).then_some(rec));
    if recs.len() > NAMED_MAX { return String::new(); }
    recs.sort_unstable();
    let paths: Vec<String> = recs.into_iter().map(|rec| full_path(idx, drive, rec)).collect();
    format!("{}\n{}", if idx.complete() { NAMED_ALL } else { NAMED }, paths.join("\n"))
}

/// Whether record `rec` lies below the folder with these lowercase names; no path is built.
fn below(idx: &Index, rec: u32, folder: &[&str]) -> bool {
    let (mut names, mut at) = (Vec::with_capacity(16), rec);
    while let Some((parent, name)) = idx.get(at) {
        names.push(name);
        at = parent;
        if names.len() > 256 { return false; }
    }
    names.len() > folder.len() && folder.iter().zip(names.iter().rev()).all(|(f, n)| if n.is_ascii() { n.eq_ignore_ascii_case(f) } else { n.to_lowercase() == *f })
}
