//! Service-only reuse under the existing index lock. Keep slot keys, never resolved paths.
use super::*;

fn scope_matches(old: &QueryBlock, drive: char, rules: &[Exclude]) -> bool {
    old.drive == drive && old.rules.len() == rules.len()
        && old.rules.iter().zip(rules).all(|((d, p), rule)| {
            *d == rule.drive && p == &rule.parts
        })
}

fn narrows(old: &QueryBlock, terms: &[String]) -> bool {
    // A longer plain substring cannot add a hit. Suffix wildcards have no such guarantee.
    old.start == 0 && old.hits.len() == old.total
        && terms.len() == 1 && old.terms.len() == 1
        && !old.terms[0].starts_with('*') && !terms[0].starts_with('*')
        && terms[0].starts_with(old.terms[0].as_str())
}

fn refine(idx: &Index, old: &QueryBlock, terms: &[String]) -> (Vec<Hit>, usize) {
    let matcher = matcher::Matcher::new(terms);
    let mut scratch = String::new();
    let hits: Vec<_> = old.hits.iter().filter_map(|hit| {
        let (_, name) = idx.get(hit.rec)?;
        // Every slot passed exactly the current exclusions. Recompute the rank for the new term.
        matcher.key(name, &mut scratch, || false).map(|key| Hit::new(key, hit.rec))
    }).collect();
    let total = hits.len();
    (hits, total)
}

pub(in crate::search) fn cached_page(
    idx: &mut Index,
    drive: char,
    terms: &[String],
    rules: &[Exclude],
    offset: usize,
) -> (Vec<String>, usize) {
    let start = offset / BLOCK * BLOCK;
    let previous = idx.cached.as_deref().filter(|old| scope_matches(old, drive, rules));
    if let Some(old) = previous.filter(|old| old.terms == terms) {
        if offset >= old.total { return (Vec::new(), old.total); }
        if old.start == start {
            return (ranked(idx, drive, &old.hits, offset - start), old.total);
        }
    }

    let (hits, total) = if let Some(old) = previous.filter(|old| narrows(old, terms)) {
        refine(idx, old, terms)
    } else if terms.len() < 2 {
        collect(idx, drive, terms, rules, offset)
    } else {
        collect(idx, drive, &needed(terms), rules, offset)
    };
    if offset >= total && total != 0 { return (Vec::new(), total); }
    let paths = if total > 0 { ranked(idx, drive, &hits, offset - start) } else { Vec::new() };
    idx.cached = Some(Box::new(QueryBlock {
        drive,
        rules: rules.iter().map(|r| (r.drive, r.parts.clone())).collect(),
        terms: terms.to_vec(),
        start,
        hits: hits.into_boxed_slice(),
        total,
    }));
    (paths, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(idx: &mut Index, drive: char, query: &str, rules: &[Exclude]) {
        let terms = split_terms(query);
        let expected = render(idx, drive, &terms, rules);
        assert_eq!(render_cached(idx, drive, &terms, rules), expected, "{query}");
        assert_eq!(render_cached(idx, drive, &terms, rules), expected, "{query}");
        assert!(idx.cached.as_ref().is_none_or(|b| b.hits.len() <= BLOCK));
    }

    #[test]
    fn cached_pages_and_refinements_match_full_rescans() {
        let mut idx = Index::new();
        for i in 1..=2307 {
            idx.insert(i, 0, &format!("Фото-Report-{i}.txt"));
        }
        for query in [
            "ф", "page:2 ф", "page:10 ф", "page:11 ф", "page:13 ф", "page:30 ф",
            "фо", "фото-report-2", "фото-report-23", "фото-report-230",
            "no", "nothing", "*.t", "*.txt", "*.txt report", "page:3 *.txt report",
        ] {
            same(&mut idx, 'C', query, &[]);
        }
    }

    #[test]
    fn changes_to_scope_ancestors_and_links_invalidate_results() {
        let mut idx = Index::new();
        idx.insert(1, 0, "Tmp");
        idx.insert(2, 1, "Report.exe");
        let rules = parse_excludes(r"C:\Tmp");
        same(&mut idx, 'C', "report", &[]);
        same(&mut idx, 'C', "report", &rules);
        same(&mut idx, 'D', "report", &rules);
        same(&mut idx, 'C', "report", &rules);
        idx.insert(1, 0, "Docs");
        same(&mut idx, 'C', "report", &rules);
        idx.add_link(2, 1, "report-other");
        idx.sort_links();
        same(&mut idx, 'C', "report", &rules);
        idx.set_names(vec![(2, vec![(1, "report.txt".into())])]);
        same(&mut idx, 'C', "report", &rules);
        idx.remove(2);
        same(&mut idx, 'C', "report", &rules);
    }
}
