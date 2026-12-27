const SMALL: u64 = 128 * 1024;
const LARGE: u64 = 64 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    pub(super) workers: usize,
    pub(super) largest_first: bool,
}

/// The device probe is an upper bound. A single large transfer should never start eight workers.
/// Uniform small batches need no size sort and can use all of the drive's parallelism.
pub(super) fn plan(sizes: impl Iterator<Item = u64>, disk_limit: usize, cores: usize) -> Plan {
    let (mut files, mut large, mut min, mut max) = (0usize, 0usize, u64::MAX, 0u64);
    for bytes in sizes {
        files += 1;
        large += usize::from(bytes >= LARGE);
        min = min.min(bytes);
        max = max.max(bytes);
    }
    let largest_first = max > SMALL && min != max;
    let limit = files.min(disk_limit);
    let workers = if limit <= 1 {
        limit
    } else if large >= files.div_ceil(2) {
        // Leave bandwidth for the foreground and prevent competing large sequential streams.
        limit.min(if disk_limit >= 8 { 4 } else { 2 })
    } else {
        limit.min(cores.max(2))
    };
    Plan { workers, largest_first }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_batches_and_remote_paths_respect_the_cap() {
        for disk in [1, 2, 4, 8] {
            for n in 0..=10 {
                let plan = plan(std::iter::repeat_n(1024, n), disk, 8);
                assert_eq!(plan.workers, disk.min(n));
                assert!(!plan.largest_first);
            }
        }
        assert_eq!(plan([0, SMALL, 1, 5].into_iter(), 8, 2).workers, 2);
    }

    #[test]
    fn bulk_streams_are_bounded_and_mixed_copies_keep_big_files_first() {
        let sizes = [1, 2, LARGE, LARGE + 1, LARGE, LARGE];
        for (disk, count) in [(1, 1), (2, 2), (4, 2), (8, 4)] {
            let plan = plan(sizes.into_iter(), disk, 8);
            assert!(plan.largest_first);
            assert_eq!(plan.workers, count);
        }
        assert!(!plan([LARGE; 42].into_iter(), 8, 8).largest_first);
    }
}
