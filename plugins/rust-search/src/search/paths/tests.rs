use super::*;
use std::hint::black_box;
use std::time::{Duration, Instant};

mod baseline;

fn sample(count: u64) -> Index {
    let mut idx = Index::new();
    idx.insert(1, 0, "Users");
    idx.insert(2, 1, "Dev");
    idx.insert(3, 2, "Projects");
    idx.insert(4, 3, "Server");
    idx.insert(5, 4, "src");
    idx.insert(6, 4, "build");
    idx.insert(7, 5, "Плагины");
    for i in 0..count {
        let parent = [5, 6, 5, 7][i as usize % 4];
        idx.insert(i + 10, parent, &format!("Plugin{i:06}.rs"));
    }
    idx.current = true;
    idx
}

#[test]
fn responses_match_upstream() {
    let mut idx = sample(48);
    idx.add_link(10, 7, "Ссылка.rs");
    idx.sort_links();
    for complete in [true, false] {
        idx.current = complete;
        for folder in ["C:/", "C:/users/Dev/Projects/Server/src/", "C:/Users/Dev/Projects/Server/src/ПЛАГИНЫ", "C:/missing"] {
            for text in [".rs", "ссылка", "plugin", "missing", "src"] {
                for rules in ["", "build\nПЛАГИНЫ", "C:/Users/Dev", "D:", "C:", "src/плагины"] {
                    let rules = parse_excludes(rules);
                    assert_eq!(
                        list_named(&idx, 'C', folder, text, &rules),
                        baseline::list_named(&idx, 'C', folder, text, &rules),
                        "{folder} {text} {rules:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn depth_boundaries_orphans_and_cycles() {
    let mut idx = Index::new();
    for i in 1..=258 {
        idx.insert(i, i - 1, &format!("n{i}"));
    }
    idx.insert(260, 260, "loop");
    idx.insert(261, 999, "orphan");
    for rec in [0, 1, 15, 16, 17, 256, 257, 258, 260, 261] {
        assert_eq!(full_path(&idx, 'C', rec), baseline::full_path(&idx, 'C', rec));
        for rule in ["", "loop", "orphan", "C:/n1/n2", "n2/n3"] {
            let rules = parse_excludes(rule);
            assert_eq!(excluded(&idx, 'C', rec, &rules), baseline::excluded(&idx, 'C', rec, &rules));
        }
    }
    for text in ["loop", "n", "orphan"] {
        assert_eq!(list_named(&idx, 'C', "C:/", text, &[]), baseline::list_named(&idx, 'C', "C:/", text, &[]));
    }
}

#[test]
fn respects_response_limit() {
    let mut idx = sample(NAMED_MAX as u64);
    let all = list_named(&idx, 'C', "C:/", ".rs", &[]);
    assert_eq!(all.lines().count(), NAMED_MAX + 1);
    idx.insert(20000, 5, "extra.rs");
    assert!(list_named(&idx, 'C', "C:/", ".rs", &[]).is_empty());
    let wide = sample(6 * NAMED_MAX as u64);
    assert!(list_named(&wide, 'C', "C:/", ".rs", &[]).is_empty());
}

#[test]
#[ignore = "timing only, run in release mode"]
fn compare_folder_search() {
    let idx = sample(100_000);
    let folder = "C:/Users/Dev/Projects/Server";
    for (text, rule) in [("plugin00", ""), ("plugin00", "build"), ("plugin012345", ""), (".rs", "")] {
        let rules = parse_excludes(rule);
        let before = || baseline::list_named(&idx, 'C', folder, text, &rules);
        let after = || list_named(&idx, 'C', folder, text, &rules);
        assert_eq!(before(), after());
        let mut old = Vec::new();
        let mut new = Vec::new();
        for i in 0..35 {
            let (a, b) = if i % 2 == 0 {
                (time(before), time(after))
            } else {
                let b = time(after);
                (time(before), b)
            };
            if i >= 4 {
                old.push(a);
                new.push(b);
            }
        }
        old.sort_unstable();
        new.sort_unstable();
        let factor = old[15].as_secs_f64() / new[15].as_secs_f64();
        println!("{text:?} exclude={rule:?} upstream={:?} plus={:?} {factor:.2}x", old[15], new[15]);
    }
}

fn time(run: impl FnOnce() -> String) -> Duration {
    let start = Instant::now();
    let result = black_box(run());
    let elapsed = start.elapsed();
    drop(result);
    elapsed
}
