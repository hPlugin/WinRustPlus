use std::io::{self, Read, Write};

mod index;
use index::Index;

#[test]
fn compatible() {
    use std::{hint::black_box, time::Instant};
    let mut idx = Index::new();
    for i in 10..500010 {
        let n = if i % 20 == 0 {
            format!("Пример отчёта-{i}.xls")
        } else {
            format!("Report-file-generated-{i}.jpg")
        };
        idx.insert(i, 5, &n);
        if i % 50 == 0 {
            idx.add_link(i, 7, &format!("Alternative-{i}.lnk"));
        }
    }
    idx.sort_links();
    idx.remove(44);
    let mut old = vec![];
    let mut new = vec![];
    idx.legacy_write_to(&mut old, 77, 42).unwrap();
    idx.write_to(&mut new, 77, 42).unwrap();
    assert!(old == new);
    let path = std::env::current_dir().unwrap().join("test-snapshot.bin");
    std::fs::write(&path, &old).unwrap();
    let mut a = vec![];
    let mut b = vec![];
    for pair in 0..15 {
        for first in [true, false] {
            let t = Instant::now();
            let restored = if first == (pair % 2 == 0) {
                let bytes = std::fs::read(&path).unwrap();
                let (x, _, _) = Index::legacy_read_from(&bytes).unwrap();
                a.push(t.elapsed().as_micros());
                x
            } else {
                let file = std::fs::File::open(&path).unwrap();
                let len = file.metadata().unwrap().len();
                let (x, _) = Index::read_saved(file, len, |_, _| true).unwrap();
                b.push(t.elapsed().as_micros());
                x
            };
            assert_eq!(restored.len(), idx.len());
            assert_eq!(restored.get(44), None);
            assert!(restored.has_links(100));
            black_box(restored);
        }
    }
    a.sort();
    b.sort();
    println!("bytes={} old_us={} new_us={}", old.len(), a[7], b[7]);
    std::fs::remove_file(&path).unwrap();
}
