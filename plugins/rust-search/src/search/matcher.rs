//! Parse wildcard and ASCII decisions once per request. Preserve the full-string Unicode
//! lowercase operation, including contextual characters such as Greek final sigma.
use super::*;

pub(super) struct Matcher<'a> {
    first: &'a str,
    ascii_suffixes: Vec<&'a [u8]>,
    words: Vec<&'a str>,
    unicode_suffixes: Vec<&'a str>,
    ascii_possible: bool,
}

impl<'a> Matcher<'a> {
    pub(super) fn new(terms: &'a [String]) -> Self {
        let mut matcher = Self {
            first: &terms[0],
            ascii_suffixes: Vec::new(),
            words: Vec::new(),
            unicode_suffixes: Vec::new(),
            ascii_possible: true,
        };
        for term in terms {
            matcher.ascii_possible &= term.is_ascii();
            match term.strip_prefix('*').filter(|s| !s.is_empty()) {
                Some(s) if s.is_ascii() => matcher.ascii_suffixes.push(s.as_bytes()),
                Some(s) => matcher.unicode_suffixes.push(s),
                None => matcher.words.push(term),
            }
        }
        matcher
    }

    pub(super) fn key(&self, name: &str, hidden: impl FnOnce() -> bool) -> Option<(u8, u8, usize)> {
        let bytes = name.as_bytes();
        for suffix in &self.ascii_suffixes {
            let at = bytes.len().checked_sub(suffix.len())?;
            if !bytes[at..].eq_ignore_ascii_case(suffix) { return None; }
        }
        if name.is_ascii() {
            if !self.ascii_possible || !self.words.iter().all(|word| ascii::contains(bytes, word.as_bytes())) || hidden() {
                return None;
            }
            return Some(ascii_key(name, self.first));
        }
        let lower = name.to_lowercase();
        if !self.unicode_suffixes.iter().all(|s| lower.ends_with(*s))
            || !self.words.iter().all(|s| lower.contains(*s)) || hidden() {
            return None;
        }
        Some(lowered_key(&lower, self.first))
    }
}

fn lowered_key(lower: &str, first: &str) -> (u8, u8, usize) {
    let stem = strip_app_ext(lower);
    let rank = if stem == first || lower == first { 0 } else if lower.starts_with(first) { 1 } else { 2 };
    (!is_launchable_ext(lower) as u8, rank, stem.len())
}

fn ascii_key(name: &str, first: &str) -> (u8, u8, usize) {
    let n = name.as_bytes();
    let t = first.as_bytes();
    let stem = strip_app_ext(name).len();
    let prefix = n.len() >= t.len() && n.iter().zip(t).all(|(a, b)| a.to_ascii_lowercase() == *b);
    let rank = if !prefix { 2 } else if stem == t.len() || n.len() == t.len() { 0 } else { 1 };
    (!is_launchable_ext(name) as u8, rank, stem)
}

#[cfg(test)]
pub(super) fn hit_key(name: &str, first: &str) -> (u8, u8, usize) {
    if name.is_ascii() { ascii_key(name, first) } else { lowered_key(&name.to_lowercase(), first) }
}
