use std::collections::HashMap;

/// Preserve the raw name as the tie-breaker for names with equal lowercase forms.
pub(super) fn sorted(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut keyed: Vec<_> = names.into_iter().map(|name| (name.to_lowercase(), name)).collect();
    keyed.sort_unstable();
    keyed.into_iter().map(|(_, name)| name).collect()
}

/// Preserve drag order and duplicates already saved by the user. Only additions need a sort.
pub(super) fn refresh(existing: &mut Vec<String>, current: Vec<String>) -> bool {
    let mut unseen: HashMap<_, _> = current.into_iter().map(|name| (name, true)).collect();
    let before = existing.len();
    existing.retain(|name| {
        if let Some(new) = unseen.get_mut(name) {
            *new = false;
            true
        } else {
            false
        }
    });
    let added = sorted(unseen.into_iter().filter_map(|(name, new)| new.then_some(name)));
    let changed = before != existing.len() || !added.is_empty();
    existing.extend(added);
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    fn upstream(existing: &[String], mut current: Vec<String>) -> Vec<String> {
        current.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
        let known: HashSet<_> = current.iter().map(String::as_str).collect();
        let mut order: Vec<_> = existing.iter().filter(|n| known.contains(n.as_str())).cloned().collect();
        for name in &current {
            if !order.contains(name) {
                order.push(name.clone());
            }
        }
        order
    }

    #[test]
    fn refresh_matches_upstream() {
        let names = ["A", "a", "ДОМ", "дом", "İ", "Σ", "A", "file10"];
        let subset = |mask: usize| {
            names.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, n)| n.to_string()).collect::<Vec<_>>()
        };
        for saved in [0, 1, 23, 71, 189, 255] {
            for mask in 0..256 {
                let mut old = subset(saved);
                old.reverse();
                let current = subset(mask);
                let want = upstream(&old, current.clone());
                let changed = old != want;
                assert_eq!(refresh(&mut old, current), changed);
                assert_eq!(old, want);
                assert!(!refresh(&mut old, subset(mask)));
            }
        }
    }

    #[test]
    fn initial_listing_keeps_case_ties_and_repeated_names() {
        let raw = ["дом", "a", "ДОМ", "A", "a"].map(String::from);
        assert_eq!(sorted(raw), ["A", "a", "a", "ДОМ", "дом"]);
    }

    fn elapsed(run: impl FnOnce() -> Vec<String>) -> Duration {
        let start = Instant::now();
        let result = std::hint::black_box(run());
        let time = start.elapsed();
        drop(result);
        time
    }

    #[test]
    #[ignore = "timing only, use release mode"]
    fn bench_mirror_refresh() {
        let current: Vec<_> = (0..5000).map(|i| format!("File{:05}.txt", (i * 193) % 5000)).collect();
        for count in [0, 4900, 5000] {
            let saved = current[..count].to_vec();
            let mut plus = saved.clone();
            refresh(&mut plus, current.clone());
            assert_eq!(plus, upstream(&saved, current.clone()));
            let mut times = [Vec::new(), Vec::new()];
            for i in 0..10 {
                for j in [i % 2, 1 - i % 2] {
                    let mut old = saved.clone();
                    let entries = current.clone();
                    let t = if j == 0 {
                        elapsed(|| upstream(&old, entries))
                    } else {
                        elapsed(|| {
                            refresh(&mut old, entries);
                            old
                        })
                    };
                    if i != 0 {
                        times[j].push(t);
                    }
                }
            }
            for ts in &mut times {
                ts.sort_unstable();
            }
            println!("saved={count} upstream={:?} plus={:?}", times[0][4], times[1][4]);
        }
    }
}
