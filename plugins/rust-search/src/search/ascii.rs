pub(super) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    let Some(last) = haystack.len().checked_sub(needle.len()) else { return false };
    #[cfg(target_arch = "x86_64")]
    if last >= 31 && std::is_x86_feature_detected!("avx2") {
        // SAFETY: the CPU check also verifies OS support. Each vector stays inside the slice.
        return unsafe { vector(haystack, needle) };
    }
    scalar(haystack, needle, last)
}

#[inline]
fn matches_at(h: &[u8], n: &[u8]) -> bool {
    h.iter().zip(n).all(|(a, b)| a.to_ascii_lowercase() == *b)
}

#[inline]
fn scalar(h: &[u8], n: &[u8], last: usize) -> bool {
    (0..=last).any(|i| h[i].to_ascii_lowercase() == n[0] && matches_at(&h[i + 1..], &n[1..]))
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn vector(h: &[u8], n: &[u8]) -> bool {
    use std::arch::x86_64::*;
    let last = h.len() - n.len();
    let first = _mm256_set1_epi8(n[0] as i8);
    let upper = _mm256_set1_epi8(n[0].to_ascii_uppercase() as i8);
    let mut at = 0;
    while at + 31 <= last {
        // SAFETY: at + 31 is at or before the last complete candidate, n is nonempty.
        let chunk = unsafe { _mm256_loadu_si256(h.as_ptr().add(at).cast()) };
        let found = _mm256_or_si256(_mm256_cmpeq_epi8(chunk, first), _mm256_cmpeq_epi8(chunk, upper));
        let mut mask = _mm256_movemask_epi8(found) as u32;
        while mask != 0 {
            let start = at + mask.trailing_zeros() as usize;
            if matches_at(&h[start..], n) {
                return true;
            }
            mask &= mask - 1;
        }
        at += 32;
    }
    at <= last && scalar(&h[at..], n, last - at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{hint::black_box, time::Instant};

    #[test]
    fn edges_and_case_match_scalar() {
        for size in 0..=132 {
            let mut h = vec![b'X'; size];
            for pos in 0..=size {
                for needle in ["", "b", "b0", "b0[r", "B", "@", "\x60", "x", "xxxxxxxx"] {
                    if pos + 4 <= size {
                        h[pos..pos + 4].copy_from_slice(b"B0[R");
                    }
                    let n = needle.as_bytes();
                    let expected = h.to_ascii_lowercase().windows(n.len().max(1)).any(|w| w == n) || n.is_empty();
                    assert_eq!(contains(&h, n), expected, "{size} {pos} {needle:?}");
                }
                h.fill(b'X');
            }
        }
        for first in 0..128 {
            let mut h = [b'/'; 65];
            h[31] = first;
            for term in 0..128 {
                assert_eq!(contains(&h, &[term]), h.to_ascii_lowercase().contains(&term));
            }
        }
    }

    #[test]
    #[ignore = "timing only"]
    fn bench_long_names() {
        let inputs: Vec<_> = (0..50000).map(|i| format!("Windows.Component.Package.Support.Library.Release.{i:06}.dll")).collect();
        let mut times = [Vec::new(), Vec::new()];
        for round in 0..12 {
            for mode in [round % 2, 1 - round % 2] {
                let t = Instant::now();
                let mut hits = 0;
                for name in &inputs {
                    let h = black_box(name.as_bytes());
                    for n in [b"release".as_slice(), b"missing", b"009"] {
                        let found = if mode == 0 { scalar(h, n, h.len() - n.len()) } else { contains(h, n) };
                        hits += found as usize;
                    }
                }
                black_box(hits);
                if round > 0 { times[mode].push(t.elapsed()); }
            }
        }
        for v in &mut times { v.sort_unstable(); }
        println!("ASCII 150k checks: scalar {:?}, runtime dispatch {:?}", times[0][5], times[1][5]);
    }
}
