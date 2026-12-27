//! Repeatable CPU workload. No volume scan, user files, IPC or persistent configuration.
use crate::{Index, query};
use std::hint::black_box;
use std::time::Instant;

fn sample() -> Index {
    let mut idx = Index::new();
    for dir in 10..110 {
        idx.insert(dir, 5, &format!("Directory-{dir}"));
    }
    for i in 0..120_000 {
        let name = match i % 10 {
            0 => format!("Отчёт-{i}.pdf"),
            1 => format!("工具-{i}.txt"),
            2 => format!("settings-{i}.json"),
            3 => format!("Editor-{i}.exe"),
            4..=6 => format!("Production.Build.Windows.Client.x64.component-{i}.dll"),
            _ => format!("IMG_{i}.jpg"),
        };
        idx.insert(i + 110, 10 + i % 100, &name);
    }
    idx
}

fn trial(idx: &Index) -> usize {
    let mut bytes = Vec::with_capacity(idx.snapshot_len());
    idx.write_to(&mut bytes, 42, 500).unwrap();
    let (loaded, _) = Index::read_saved(&bytes[..], bytes.len() as u64, |id, usn| id == 42 && usn == 500).unwrap();
    let mut total = loaded.len();
    for q in ["settings", "image_not_found", "отчёт", "*.jpg", "component-83", "editor 259", "工具"] {
        let terms: Vec<_> = q.split_whitespace().map(str::to_owned).collect();
        let (rows, hits) = query(&loaded, 'C', black_box(&terms), &[]);
        total += hits + black_box(rows).iter().map(String::len).sum::<usize>();
    }
    total
}

pub(crate) fn run() {
    let idx = sample();
    let expected = trial(&idx);
    let mut times = [0; 5];
    for time in &mut times {
        let start = Instant::now();
        assert_eq!(trial(black_box(&idx)), expected);
        *time = start.elapsed().as_micros();
    }
    times.sort_unstable();
    println!("result={expected} median_us={}", times[2]);
}
