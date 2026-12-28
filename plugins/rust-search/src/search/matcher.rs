//! Parse wildcard and ASCII decisions once per request. Preserve the full-string Unicode
//! lowercase operation, including contextual characters such as Greek final sigma.
use super::*;

pub(super) struct Matcher<'a> {
    first: &'a str,
    ascii_suffixes: Vec<&'a [u8]>,
    first_word: Option<&'a str>,
    rest: Vec<&'a str>,
    unicode_suffixes: Vec<&'a str>,
    ascii_possible: bool,
}

impl<'a> Matcher<'a> {
    pub(super) fn new(terms: &'a [String]) -> Self {
        let mut matcher = Self {
            first: &terms[0],
            ascii_suffixes: Vec::new(),
            first_word: None,
            rest: Vec::new(),
            unicode_suffixes: Vec::new(),
            ascii_possible: true,
        };
        for (i, term) in terms.iter().enumerate() {
            matcher.ascii_possible &= term.is_ascii();
            match term.strip_prefix('*').filter(|s| !s.is_empty()) {
                Some(s) if s.is_ascii() => matcher.ascii_suffixes.push(s.as_bytes()),
                Some(s) => matcher.unicode_suffixes.push(s),
                None if i == 0 => matcher.first_word = Some(term),
                None => matcher.rest.push(term),
            }
        }
        // Test the longest substring first among the remaining conjuncts.
        matcher.rest.sort_unstable_by_key(|s| std::cmp::Reverse(s.len()));
        matcher
    }

    pub(super) fn key(
        &self,
        name: &str,
        scratch: &mut String,
        hidden: impl FnOnce() -> bool,
    ) -> Option<(u8, u8, usize)> {
        let bytes = name.as_bytes();
        for suffix in &self.ascii_suffixes {
            let at = bytes.len().checked_sub(suffix.len())?;
            if !bytes[at..].eq_ignore_ascii_case(suffix) { return None; }
        }
        if name.is_ascii() {
            if !self.ascii_possible { return None; }
            let t = self.first.as_bytes();
            let prefix = ascii_prefix(bytes, t);
            // The first comparison supplies the ranking and, for prefixes, the entire
            // first-word match. On a miss only suffix positions remain to be checked.
            if let Some(word) = self.first_word {
                if !prefix && !ascii::contains(bytes.get(1..)?, word.as_bytes()) { return None; }
            }
            if !self.rest.iter().all(|word| ascii::contains(bytes, word.as_bytes())) || hidden() {
                return None;
            }
            return Some(ascii_key(name, t.len(), prefix));
        }
        let lower = fold_name(name, scratch);
        if !self.unicode_suffixes.iter().all(|s| lower.ends_with(*s))
            || self.first_word.is_some_and(|s| !lower.contains(s))
            || !self.rest.iter().all(|s| lower.contains(*s)) || hidden() {
            return None;
        }
        Some(lowered_key(lower, self.first))
    }
}

/// Reuse each worker's UTF-8 output. Capital sigma is the contextual mapping in
/// Unicode default lowercasing and must see its neighbours in the original string.
pub(super) fn fold_name<'a>(name: &str, scratch: &'a mut String) -> &'a str {
    if name.contains('Σ') {
        *scratch = name.to_lowercase();
    } else {
        scratch.clear();
        scratch.reserve(name.len());
        for c in name.chars() {
            if c.is_ascii() {
                scratch.push(c.to_ascii_lowercase());
            } else {
                scratch.extend(c.to_lowercase());
            }
        }
    }
    scratch
}

fn stem_info(name: &str) -> (u8, usize) {
    let len = strip_app_ext(name).len();
    // A name equal to ".exe" is launchable even though it has no removable stem.
    let launchable = len < name.len() || (name.len() == 4 && is_launchable_ext(name));
    (!launchable as u8, len)
}

fn lowered_key(lower: &str, first: &str) -> (u8, u8, usize) {
    let (launch, len) = stem_info(lower);
    let prefix = lower.starts_with(first);
    (launch, match_rank(prefix, lower.len(), len, first.len()), len)
}

fn ascii_prefix(n: &[u8], t: &[u8]) -> bool {
    n.len() >= t.len() && n.iter().zip(t).all(|(a, b)| a.to_ascii_lowercase() == *b)
}

fn match_rank(prefix: bool, full: usize, stem: usize, term: usize) -> u8 {
    if !prefix { 2 } else if stem == term || full == term { 0 } else { 1 }
}

fn ascii_key(name: &str, term_len: usize, prefix: bool) -> (u8, u8, usize) {
    let (launch, len) = stem_info(name);
    (launch, match_rank(prefix, name.len(), len, term_len), len)
}

#[cfg(test)]
pub(super) fn hit_key(name: &str, first: &str) -> (u8, u8, usize) {
    if name.is_ascii() {
        ascii_key(name, first.len(), ascii_prefix(name.as_bytes(), first.as_bytes()))
    } else {
        lowered_key(&name.to_lowercase(), first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scratch_and_prefix_preserve_original_matches() {
        let mut scratch = String::new();
        for name in [
            "", "a", "AAA", "*.txt", ".exe", "STEAM.exe.lnk", "Новый документ.doc", "aİß", "İSTANBUL",
            "AΣ", "AΣBC", "Æ.ΣΣ", "Kernel.TXT", "ǅazz.İ", "工具-a", "♫Σ\u{301}", "多字节.exe",
        ] {
            assert_eq!(fold_name(name, &mut scratch), name.to_lowercase());
            for raw in ["", "a", "aa", "steam", "*.TXT", "*", "ς", "σ", "i\u{307}", "k", "a *.txt", "*.exe 多字节", "t t"] {
                let terms: Vec<_> = raw.split(' ').map(str::to_owned).collect();
                let expected = terms.iter().all(|t| term_matches(name, t))
                    .then(|| crate::search::hit_key(name, &terms[0]));
                let matcher = Matcher::new(&terms);
                assert_eq!(matcher.key(name, &mut scratch, || false), expected, "{name} {raw}");
                assert!(matcher.key(name, &mut scratch, || true).is_none());
            }
        }
    }
}
