use super::*;
use std::hint::black_box;
use std::time::Instant;

fn sample(count: u64) -> Index {
    let mut idx = Index::new();
    for (i, name) in ["Users", "WindowsApps", "WinSxS", "Папка", "Start Menu"].iter().enumerate() {
        idx.insert(i as u64 + 1, 0, name);
    }
    for i in 0..count {
        let name = match i % 11 {
            0 => format!("Отчёт-Report-{i}.txt"),
            1 => format!("Report-İstanbul-ΟΣ-{i}.lnk"),
            2 => format!("Report-{i}.exe.LNK"),
            3 => format!("Report-{i}.cmd"),
            4 => format!("Report-工具-{i}.txt"),
            _ => format!("Report-{i}.TXT"),
        };
        idx.insert(i + 10, (i % 5) + 1, &name);
        if i % 47 == 0 { idx.add_link(i + 10, 4, &format!("Other-report-{i}.txt")); }
    }
    idx.sort_links();
    idx
}

/// Reference ordering with the complete candidate list and full-path sort from 1.0.
fn baseline(idx: &Index, terms: &[String], rules: &[Exclude], offset: usize) -> (Vec<String>, usize) {
    let mut hits = idx.par_filter_map(|rec, name| {
        if !terms.iter().all(|t| term_matches(name, t)) || excluded(idx, 'C', rec, rules) { return None; }
        let (launch, rank, stem) = hit_key(name, &terms[0]);
        Some((launch, rank, stem, rec))
    });
    let total = hits.len();
    if offset >= total { return (Vec::new(), total); }
    let start = offset / BLOCK * BLOCK;
    if start > 0 { hits.select_nth_unstable(start); }
    let block = &mut hits[start..];
    if block.len() > BLOCK { block.select_nth_unstable(BLOCK - 1); }
    let mut paths: Vec<_> = block.iter().take(BLOCK).map(|&(_, rank, _, f)| {
        let p = full_path(idx, 'C', f);
        let lower = p.to_lowercase();
        let junk = JUNK.iter().any(|j| lower.contains(j)) as u8;
        (path_tier(&lower), rank, junk, p.len(), p)
    }).collect();
    paths.sort_unstable();
    (paths.into_iter().skip(offset - start).take(SHOW).map(|t| t.4).collect(), total)
}

#[test]
fn same_ranking_across_partitions_and_pages() {
    let idx = sample(23_107);
    for (text, excluded) in [
        ("report", ""), ("report *.txt", "C:/WindowsApps"), ("отчёт report", ""),
        ("report i̇stanbul", "Папка"), ("ος-", ""), ("*.lnk", "C:/Users"), ("*", ""),
        ("report *.TXT", ""), ("工具", ""), ("report *ёт", ""), ("*工具-4.txt", ""),
    ] {
        let terms: Vec<_> = text.split(' ').map(str::to_owned).collect();
        let rules = parse_excludes(excluded);
        for offset in [0, 100, 999, 1000, 11_300, 23_500, usize::MAX] {
            let got = query_page(&idx, 'C', &terms, &rules, offset);
            assert_eq!(got, baseline(&idx, &terms, &rules, offset), "{text} {offset}");
        }
    }
}

#[test]
fn page_text_preserves_order_for_equal_lengths_and_unicode_parents() {
    let mut idx = Index::new();
    for (i, folder) in ["aΣ", "ÉÉ", "bb", "Папка", "文書"].iter().enumerate() {
        idx.insert(i as u64 + 1, 0, folder);
    }
    for i in 0..1_350 {
        idx.insert(i + 10, i % 5 + 1, &format!("same-{:04}.txt", 1350 - i));
    }
    for raw in ["same-", "same-0038", "1350", "zzz"] {
        let terms = [raw.to_string()];
        for page in [1, 2, 10, 11, 14, 15, 99] {
            let offset = (page - 1) * SHOW;
            let (rows, total) = baseline(&idx, &terms, &[], offset);
            let mut expected = rows.join("\n");
            if !expected.is_empty() { expected.push('\n'); }
            let remaining = total.saturating_sub(offset + rows.len());
            if remaining > 0 {
                expected.push_str(&format!("... {remaining} more (page:{})\n", page + 1));
            }
            let request = [format!("page:{page}"), raw.to_string()];
            assert_eq!(render(&idx, 'C', &request, &[]), expected);
        }
    }
}

#[test]
fn wide_query_storage_stays_bounded() {
    let mut c = Candidates::default();
    for i in (0..1_000_000).rev() {
        c.offer(Hit::new((0, 1, 12), i), BLOCK);
    }
    assert_eq!(c.total, 1_000_000);
    assert!(c.hits.len() < 2 * BLOCK);
    assert_eq!(size_of::<Hit>(), 8);
    c.hits.sort_unstable();
    assert!(c.hits[..BLOCK].iter().map(|h| h.rec).eq(0..BLOCK as u32));
}

#[test]
fn extension_list_keeps_order_and_trailing_newline_rules() {
    let idx = sample(9_000);
    for prefix in [r"C:\", r"c:\папка\", r"c:\Users\", r"c:\missing\"] {
        for rules in ["", "C:/WindowsApps", "Папка"] {
            let rules = parse_excludes(rules);
            let filter = prefix.to_lowercase();
            let paths = idx.par_filter_map(|rec, name| {
                let (_, ext) = name.rsplit_once('.')?;
                if !ext.eq_ignore_ascii_case("txt") || excluded(&idx, 'C', rec, &rules) { return None; }
                let p = full_path(&idx, 'C', rec);
                p.to_lowercase().starts_with(&filter).then_some(p)
            });
            let expected = format!("{LIST}ok\n{}", paths.join("\n"));
            let request = format!("{prefix}{LIST}txt");
            assert_eq!(list_files(&idx, 'C', &request, &rules), expected);
        }
    }
}

#[test]
#[ignore = "timing only, run in release mode"]
fn compare_ranked_search() {
    let idx = sample(250_000);
    for text in ["report", "report *.txt", "отчёт report", "report-212564"] {
        let terms: Vec<_> = text.split(' ').map(str::to_owned).collect();
        let run = |new| {
            if new { query(&idx, 'C', &terms, &[]) } else { baseline(&idx, &terms, &[], 0) }
        };
        assert_eq!(run(true), run(false));
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..11 {
            for mode in [round % 2, 1 - round % 2] {
                let start = Instant::now();
                black_box(run(mode == 1));
                times[mode].push(start.elapsed());
            }
        }
        for values in &mut times { values.sort_unstable(); }
        println!("{text}: baseline {:?}, optimized {:?}", times[0][5], times[1][5]);
    }
}

#[test]
#[ignore = "timing only, run in release mode"]
fn compare_ranked_search_sequences() {
    let mut idx = sample(250_000);
    for requests in [
        ["report", "page:2 report", "page:3 report", "page:4 report"],
        ["report-212", "report-2125", "report-21256", "report-212564"],
    ] {
        let terms = requests.map(crate::split_terms);
        let mut run = |reuse: bool| {
            idx.cached = None;
            terms.each_ref().map(|query| {
                if reuse { render_cached(&mut idx, 'C', query, &[]) }
                else { render(&idx, 'C', query, &[]) }
            })
        };
        assert_eq!(run(false), run(true));
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..11 {
            for mode in [round % 2, 1 - round % 2] {
                let t = Instant::now();
                black_box(run(mode == 1));
                times[mode].push(t.elapsed().as_micros());
            }
        }
        for group in &mut times { group.sort_unstable(); }
        println!("sequence {}: scan_us={} reuse_us={}", requests[0], times[0][5], times[1][5]);
    }
}
