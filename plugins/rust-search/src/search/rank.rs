//! Count every match but keep only the prefix that can affect the requested block.
use super::*;

const BLOCK: usize = 10 * SHOW;

// The lowercased stem is at most 12 bytes per input character (three UTF-8 code points).
// A stored name spans at most u16::MAX bytes, leaving the high bits free for the tie-breakers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Hit {
    order: u32,
    rec: u32,
}

impl Hit {
    fn new((launch, rank, len): (u8, u8, usize), rec: u32) -> Self {
        debug_assert!(len < 1 << 29 && rank <= 2 && launch <= 1);
        let order = (u32::from(launch) << 31) | (u32::from(rank) << 29) | len as u32;
        Self { order, rec }
    }

    fn rank(self) -> u8 { ((self.order >> 29) & 3) as u8 }
}

#[derive(Default)]
struct Candidates {
    total: usize,
    cutoff: Option<Hit>,
    hits: Vec<Hit>,
}

impl Candidates {
    fn offer(&mut self, hit: Hit, limit: usize) {
        self.total += 1;
        if self.cutoff.is_some_and(|last| hit >= last) { return; }
        self.hits.push(hit);
        if self.hits.len() == 2 * limit {
            // Records are unique. A local loser cannot belong to the global top 'limit'.
            self.cutoff = Some(*self.hits.select_nth_unstable(limit - 1).1);
            self.hits.truncate(limit);
        }
    }
}

fn ranked(idx: &Index, drive: char, hits: &[Hit], skip: usize) -> Vec<String> {
    let mut scratch = String::new();
    let mut paths: Vec<_> = hits.iter().map(|&hit| {
        let p = full_path(idx, drive, hit.rec);
        if p.is_ascii() {
            scratch.clear();
            scratch.push_str(&p);
            scratch.make_ascii_lowercase();
        } else {
            scratch = p.to_lowercase();
        }
        let tier = path_tier(&scratch);
        let junk = JUNK.iter().any(|j| scratch.contains(j)) as u8;
        (tier, hit.rank(), junk, p.len(), p)
    }).collect();
    if skip > 0 { paths.select_nth_unstable(skip); }
    let take = SHOW.min(paths.len() - skip);
    let page = &mut paths[skip..];
    if page.len() > take { page.select_nth_unstable(take); }
    page[..take].sort_unstable();
    paths.into_iter().skip(skip).take(take).map(|t| t.4).collect()
}

pub(super) fn page(idx: &Index, drive: char, terms: &[String], rules: &[Exclude], offset: usize) -> (Vec<String>, usize) {
    if terms.is_empty() { return (Vec::new(), 0); }
    let start = offset / BLOCK * BLOCK;
    // Enormous page numbers must not reserve memory or overflow before the real count is known.
    let limit = start.saturating_add(BLOCK).min(idx.len().max(1));
    let matcher = matcher::Matcher::new(terms);
    let chunks = idx.par_fold(|out: &mut Candidates, rec, name| {
        if let Some(key) = matcher.key(name, || !rules.is_empty() && excluded(idx, drive, rec, rules)) {
            out.offer(Hit::new(key, rec), limit);
        }
    });
    let total = chunks.iter().map(|c| c.total).sum();
    if offset >= total { return (Vec::new(), total); }
    let mut hits = Vec::with_capacity(chunks.iter().map(|c| c.hits.len()).sum());
    for c in chunks { hits.extend(c.hits); }
    if start > 0 { hits.select_nth_unstable(start); }
    let block = &mut hits[start..];
    if block.len() > BLOCK { block.select_nth_unstable(BLOCK); }
    (ranked(idx, drive, &block[..BLOCK.min(block.len())], offset - start), total)
}

#[cfg(test)]
mod tests;
