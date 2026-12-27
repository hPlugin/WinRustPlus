use super::*;
use std::fmt::Write as _;

const INLINE: usize = 16;
const MAX_DEPTH: usize = 256;

/// Pass the path root first, without a heap allocation for typical paths.
/// Keep the 257th component for the original truncated display and exclusion semantics.
fn with_path<T>(idx: &Index, mut rec: u32, visit: impl FnOnce(&[&str]) -> T) -> T {
    let mut stack = [""; INLINE];
    let mut start = INLINE;
    while let Some((parent, name)) = idx.get(rec) {
        if start == 0 {
            let mut deep = Vec::with_capacity(INLINE * 2);
            deep.extend(stack.iter().rev().copied());
            deep.push(name);
            rec = parent;
            while let Some((parent, name)) = idx.get(rec) {
                deep.push(name);
                if deep.len() > MAX_DEPTH {
                    break;
                }
                rec = parent;
            }
            deep.reverse();
            return visit(&deep);
        }
        start -= 1;
        stack[start] = name;
        rec = parent;
    }
    visit(&stack[start..])
}

fn append(out: &mut String, drive: char, parts: &[&str]) {
    out.push(drive);
    out.push_str(":\\");
    for (i, part) in parts.iter().enumerate() {
        if i != 0 {
            out.push('\\');
        }
        out.push_str(part);
    }
}

pub(crate) fn full_path(idx: &Index, drive: char, rec: u32) -> String {
    with_path(idx, rec, |parts| {
        let len = parts.iter().map(|p| p.len() + 1).sum::<usize>();
        let mut path = String::with_capacity(len + 3);
        append(&mut path, drive, parts);
        path
    })
}

pub(crate) fn excluded(idx: &Index, drive: char, rec: u32, rules: &[Exclude]) -> bool {
    !rules.is_empty() && with_path(idx, rec, |parts| rules.iter().any(|r| r.hides(drive, parts)))
}

fn below(parts: &[&str], folder: &[&str]) -> bool {
    parts.len() <= MAX_DEPTH && parts.len() > folder.len() && folder.iter().zip(parts).all(|(f, n)| {
        if n.is_ascii() { n.eq_ignore_ascii_case(f) } else { n.to_lowercase() == *f }
    })
}

/// The folder prefix and exclusions share the same walk up the index.
pub(crate) fn list_named(idx: &Index, drive: char, folder: &str, text: &str, rules: &[Exclude]) -> String {
    let folder = folder.replace('/', "\\").to_lowercase();
    let within: Vec<&str> = folder.split('\\').skip(1).filter(|c| !c.is_empty()).collect();
    let recs = idx.par_filter_map(|rec, name| {
        if !contains_ci(name, text) {
            return None;
        }
        with_path(idx, rec, |parts| {
            (below(parts, &within) && !rules.iter().any(|r| r.hides(drive, parts))).then_some(rec)
        })
    });
    if recs.len() > NAMED_MAX {
        return String::new();
    }
    // par_filter_map already returns slot order, including hard links.
    let mut out = String::with_capacity(16 + recs.len() * 64);
    let marker = if idx.complete() { NAMED_ALL } else { NAMED };
    writeln!(out, "{marker}").unwrap();
    for (i, rec) in recs.into_iter().enumerate() {
        if i != 0 {
            out.push('\n');
        }
        with_path(idx, rec, |parts| append(&mut out, drive, parts));
    }
    out
}

#[cfg(test)]
mod tests;
