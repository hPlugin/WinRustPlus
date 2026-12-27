use super::*;
use std::hint::black_box;
use std::time::{Duration, Instant};

type Pin = (&'static str, PinKey<'static>);

fn original(pins: &[Pin], exe: &str, id: &str, claimed: &mut Vec<(usize, String)>) -> Option<usize> {
    let keys = candidates(pins.iter().copied(), exe, id);
    if keys.is_empty() { Some(99) } else { pick_pin(&keys, claimed, id) }
}

fn current(pins: &[Pin], exe: &str, id: &str, claimed: &mut Vec<(usize, String)>) -> Option<usize> {
    resolve(pins.iter().copied(), exe, id, claimed, || Some(99))
}

#[test]
fn same_pin_and_claims_as_two_pass_matching() {
    let targets = ["", "browser.exe", "proxy.exe"];
    let apps = ["", "mail", "music"];
    for n in 0..9usize.pow(3) {
        let pins: [Pin; 3] = std::array::from_fn(|i| {
            let code = n / 9usize.pow(i as u32);
            (targets[code % 3], (2 * i, apps[code / 3 % 3]))
        });
        let mut old = Vec::new();
        let mut new = Vec::new();
        for exe in ["browser.exe", "proxy.exe", "missing.exe", ""] {
            for id in ["", "mail", "music", "news", "mail"] {
                let expected = original(&pins, exe, id, &mut old);
                let actual = current(&pins, exe, id, &mut new);
                assert_eq!(expected, actual, "{pins:?} {exe} {id}");
                assert_eq!(old, new, "{pins:?} {exe} {id}");
            }
        }
    }
}

#[test]
fn fallback_runs_only_when_no_candidate_exists() {
    let mut claims = Vec::new();
    let no_match = resolve(std::iter::empty(), "x", "app", &mut claims, || Some(42));
    assert_eq!(no_match, Some(42));
    let pins = [("x", (0, "another"))];
    let taken = resolve(pins.into_iter(), "x", "app", &mut claims, || panic!("unexpected fallback"));
    assert_eq!(taken, None);
}

fn elapsed(run: impl Fn(&[Pin], &str, &str, &mut Vec<(usize, String)>) -> Option<usize>) -> Duration {
    let mut pins: [Pin; 24] = std::array::from_fn(|i| ("other.exe", (i, "")));
    pins[2] = ("mail.exe", (2, ""));
    pins[6] = ("proxy.exe", (6, "music"));
    pins[9] = ("browser.exe", (9, ""));
    pins[18] = ("editor.exe", (18, "editor"));
    let windows = [
        ("mail.exe", ""), ("editor.exe", "editor"), ("browser.exe", "music"),
        ("browser.exe", "news"), ("unrelated.exe", ""), ("browser.exe", "news"),
    ];
    let start = Instant::now();
    for _ in 0..2000 {
        let mut claims = Vec::new();
        for (exe, id) in windows {
            black_box(run(black_box(&pins), black_box(exe), black_box(id), &mut claims));
        }
    }
    start.elapsed()
}

#[test]
#[ignore = "timing only, run optimized"]
fn compare_pin_matching() {
    let mut old = Vec::new();
    let mut new = Vec::new();
    for i in 0..25 {
        let (a, b) = if i % 2 == 0 {
            (elapsed(original), elapsed(current))
        } else {
            let b = elapsed(current);
            (elapsed(original), b)
        };
        if i >= 4 {
            old.push(a);
            new.push(b);
        }
    }
    old.sort_unstable();
    new.sort_unstable();
    println!("12000 matches, upstream {:?}, WinRust+ {:?}", old[10], new[10]);
}
