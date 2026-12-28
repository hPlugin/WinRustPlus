//! Split the ordered sequence of live MFT entries and extra names across at most eight workers.
use super::*;

const GRAIN: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct QueryHit {
    pub(crate) order: u32,
    pub(crate) rec: u32,
}

/// Only the last candidate block survives between service requests. Never written to disk.
pub(crate) struct QueryBlock {
    pub(crate) drive: char,
    pub(crate) rules: Vec<(Option<char>, Vec<String>)>,
    pub(crate) terms: Vec<String>,
    pub(crate) start: usize,
    pub(crate) hits: Box<[QueryHit]>,
    pub(crate) total: usize,
}

impl Index {
    /// Each worker owns its result and can discard irrelevant candidates during the scan.
    pub(crate) fn par_fold<T: Default + Send>(&self, visit: impl Fn(&mut T, u32, &str) + Sync) -> Vec<T> {
        self.par_fold_until(|out, rec, name| {
            visit(out, rec, name);
            false
        })
    }

    /// The callback returns true once no further records from that worker are required.
    pub(crate) fn par_fold_until<T: Default + Send>(&self, visit: impl Fn(&mut T, u32, &str) -> bool + Sync) -> Vec<T> {
        let regular = self.ents.len();
        let size = regular + self.links.len();
        let threads = if size < 2 * GRAIN {
            1
        } else {
            std::thread::available_parallelism().map_or(1, usize::from).min(8).min(size / GRAIN)
        };
        let chunk = size.div_ceil(threads);
        let run = |part: usize| {
            let begin = part * chunk;
            let end = (begin + chunk).min(size);
            let mut out = T::default();
            for (i, e) in self.ents[begin.min(regular)..end.min(regular)].iter().enumerate() {
                if e.len > 0 && visit(&mut out, (begin + i) as u32, self.name(e)) {
                    return out;
                }
            }
            let start = begin.saturating_sub(regular);
            for (i, l) in self.links[start..end.saturating_sub(regular)].iter().enumerate() {
                if visit(&mut out, LINKS + (start + i) as u32, self.name(&{ l.name })) {
                    return out;
                }
            }
            out
        };
        if threads == 1 { return vec![run(0)]; }
        std::thread::scope(|s| {
            let run = &run;
            let jobs: Vec<_> = (1..threads).map(|part| s.spawn(move || run(part))).collect();
            let mut results = Vec::with_capacity(threads);
            results.push(run(0));
            results.extend(jobs.into_iter().map(|job| job.join().unwrap()));
            results
        })
    }

    /// Keep slot order, starting with the first worker's allocation instead of growing a fresh vector.
    #[cfg(test)]
    pub(crate) fn par_filter_map<T: Send>(&self, f: impl Fn(u32, &str) -> Option<T> + Sync) -> Vec<T> {
        let mut chunks = self.par_fold(|out: &mut Vec<T>, rec, name| {
            if let Some(value) = f(rec, name) { out.push(value); }
        }).into_iter();
        let mut merged = chunks.next().unwrap();
        merged.reserve_exact(chunks.as_slice().iter().map(Vec::len).sum());
        for chunk in chunks { merged.extend(chunk); }
        merged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_slots_and_links_are_visited_once_in_original_order() {
        let mut idx = Index::new();
        assert_eq!(idx.par_filter_map(|rec, _| Some(rec)), Vec::<u32>::new());
        idx.insert(3, 0, "primary");
        idx.insert(9077, 0, "last");
        for i in 0..21_500 {
            idx.add_link(3, 0, &format!("secondary-{i}"));
        }
        idx.sort_links();
        let recs = idx.par_filter_map(|rec, name| {
            assert_eq!(idx.get(rec).unwrap().1, name);
            Some(rec)
        });
        assert_eq!(recs.len(), idx.len());
        assert_eq!(&recs[..2], &[3, 9077]);
        assert!(recs[2..].iter().copied().eq(LINKS..LINKS + 21_500));
        let stopped = idx.par_fold_until(|n: &mut usize, _, _| {
            *n += 1;
            *n == 3
        });
        assert!(stopped.iter().all(|n| *n <= 3));
    }
}
