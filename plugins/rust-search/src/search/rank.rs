//! Count every match but keep only the prefix that can affect the requested block.
use super::*;
use crate::index::QueryHit as Hit;
mod cache;
pub(super) use cache::cached_page;

const BLOCK: usize = 10 * SHOW;

// The lowercased stem is at most 12 bytes per input character (three UTF-8 code points).
// A stored name spans at most u16::MAX bytes, leaving the high bits free for the tie-breakers.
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
    scratch: String,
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
    if let [only] = hits {
        return vec![full_path(idx, drive, only.rec)];
    }
    let mut scratch = String::new();
    let mut arena = String::with_capacity(hits.len() * 64);
    let mut rows = Vec::with_capacity(hits.len());
    for &hit in hits {
        let start = arena.len();
        paths::append_slot(&mut arena, idx, drive, hit.rec);
        let path = &arena[start..];
        if path.is_ascii() {
            scratch.clear();
            scratch.push_str(path);
            scratch.make_ascii_lowercase();
        } else {
            matcher::fold_name(path, &mut scratch);
        }
        let tier = path_tier(&scratch);
        let junk = JUNK.iter().any(|j| scratch.contains(j)) as u8;
        rows.push(((tier, hit.rank(), junk, path.len()), start));
    }
    // Delay allocating owned paths until the exact page is known. Compare the path text,
    // never its offset in the unsorted arena, to preserve the original lexical tie-break.
    let path = |start: usize, len: usize| &arena[start..start + len];
    type Row = ((u8, u8, u8, usize), usize);
    let cmp = |&(a, i): &Row, &(b, j): &Row| {
        a.cmp(&b).then_with(|| path(i, a.3).cmp(path(j, b.3)))
    };
    if skip > 0 { rows.select_nth_unstable_by(skip, cmp); }
    let take = SHOW.min(rows.len() - skip);
    let page = &mut rows[skip..];
    if page.len() > take { page.select_nth_unstable_by(take, cmp); }
    page[..take].sort_unstable_by(cmp);
    page[..take].iter().map(|&(key, start)| path(start, key.3).to_owned()).collect()
}

pub(super) fn page(idx: &Index, drive: char, terms: &[String], rules: &[Exclude], offset: usize) -> (Vec<String>, usize) {
    let (hits, total) = collect(idx, drive, terms, rules, offset);
    let paths = if offset < total { ranked(idx, drive, &hits, offset % BLOCK) } else { Vec::new() };
    (paths, total)
}

fn collect(idx: &Index, drive: char, terms: &[String], rules: &[Exclude], offset: usize) -> (Vec<Hit>, usize) {
    if terms.is_empty() || rules.iter().any(|r| r.hides_drive(drive)) {
        return (Vec::new(), 0);
    }
    let start = offset / BLOCK * BLOCK;
    // Enormous page numbers must not reserve memory or overflow before the real count is known.
    let limit = start.saturating_add(BLOCK).min(idx.len().max(1));
    let matcher = matcher::Matcher::new(terms);
    let count_only = offset >= idx.len();
    let chunks = idx.par_fold(|out: &mut Candidates, rec, name| {
        let hidden = || !rules.is_empty() && excluded(idx, drive, rec, rules);
        if let Some(key) = matcher.key(name, &mut out.scratch, hidden) {
            if count_only { out.total += 1; } else { out.offer(Hit::new(key, rec), limit); }
        }
    });
    let total = chunks.iter().map(|c| c.total).sum();
    if offset >= total { return (Vec::new(), total); }
    let mut chunks = chunks.into_iter();
    let mut hits = chunks.next().unwrap().hits;
    hits.reserve_exact(chunks.as_slice().iter().map(|c| c.hits.len()).sum());
    for c in chunks { hits.extend(c.hits); }
    if start > 0 { hits.select_nth_unstable(start); }
    let block = &mut hits[start..];
    if block.len() > BLOCK { block.select_nth_unstable(BLOCK); }
    let n = BLOCK.min(block.len());
    if start > 0 { hits.copy_within(start..start + n, 0); }
    hits.truncate(n);
    (hits, total)
}

#[cfg(test)]
mod tests;
