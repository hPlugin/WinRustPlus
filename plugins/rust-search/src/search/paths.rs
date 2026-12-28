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

/// Append a resolved path directly into an arena for ranking, preserving the same
/// cycle/depth limit and spelling as the individual path returned by full_path().
pub(super) fn append_slot(out: &mut String, idx: &Index, drive: char, rec: u32) {
    with_path(idx, rec, |parts| append(out, drive, parts));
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
    use std::sync::atomic::{AtomicUsize, Ordering};
    // Only completed batches contribute to this lower bound. If it exceeds the protocol cap,
    // every worker may stop without risking a false negative at exactly NAMED_MAX matches.
    const BATCH: usize = 128;
    let completed = AtomicUsize::new(0);
    let chunks = idx.par_fold_until(|out: &mut Vec<u32>, rec, name| {
        if !contains_ci(name, text) { return false; }
        let accept = with_path(idx, rec, |parts| {
            below(parts, &within) && !rules.iter().any(|r| r.hides(drive, parts))
        });
        if !accept { return false; }
        out.push(rec);
        out.len().is_multiple_of(BATCH)
            && completed.fetch_add(BATCH, Ordering::Relaxed) + BATCH > NAMED_MAX
    });
    let count = chunks.iter().map(Vec::len).sum::<usize>();
    if count > NAMED_MAX { return String::new(); }
    let mut out = String::with_capacity(16 + count * 64);
    let marker = if idx.complete() { NAMED_ALL } else { NAMED };
    writeln!(out, "{marker}").unwrap();
    for (i, rec) in chunks.into_iter().flatten().enumerate() {
        if i != 0 {
            out.push('\n');
        }
        with_path(idx, rec, |parts| append(&mut out, drive, parts));
    }
    out
}

/// Stream accepted paths into one buffer per ordered chunk. No per-hit path strings are
/// retained and a rejected prefix only rewinds that worker's own scratch space.
pub(super) fn by_extension(idx: &Index, drive: char, folder: &str, exts: &[&str], rules: &[Exclude]) -> String {
    let parts = idx.par_fold(|out: &mut String, rec, name| {
        let Some((_, ext)) = name.rsplit_once('.') else { return };
        if !exts.iter().any(|e| ext.eq_ignore_ascii_case(e)) { return; }
        with_path(idx, rec, |parts| {
            if rules.iter().any(|r| r.hides(drive, parts)) { return; }
            let start = out.len();
            append(out, drive, parts);
            let path = &out[start..];
            let matches = if path.is_ascii() {
                path.as_bytes().get(..folder.len()).is_some_and(|p| p.eq_ignore_ascii_case(folder.as_bytes()))
            } else {
                path.to_lowercase().starts_with(folder)
            };
            if matches { out.push('\n'); } else { out.truncate(start); }
        });
    });
    let bytes = parts.iter().map(String::len).sum::<usize>();
    let mut reply = String::with_capacity(bytes + 8);
    writeln!(reply, "{LIST}ok").unwrap();
    for piece in parts { reply.push_str(&piece); }
    if bytes != 0 { reply.pop(); }
    reply
}

#[cfg(test)]
mod tests;
