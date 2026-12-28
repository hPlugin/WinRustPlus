//! Fixed-size display cache for the minute-resolution date column.
use super::*;
use std::time::{Duration, Instant};

const MINUTE: u64 = 600_000_000;
const LIMIT: usize = 256;

struct Dates {
    since: Instant,
    labels: HashMap<u64, String>,
}

impl Dates {
    fn new() -> Self {
        Self { since: Instant::now(), labels: HashMap::new() }
    }

    fn label(&mut self, time: u64, now: Instant, format: impl FnOnce(u64) -> String) -> &str {
        if time == 0 { return ""; }
        // Reset on a time limit as well as a space limit, so local time changes are picked up.
        if now.duration_since(self.since) >= Duration::from_secs(2) || self.labels.len() >= LIMIT {
            self.labels.clear();
            self.since = now;
        }
        self.labels.entry(time / MINUTE).or_insert_with(|| format(time))
    }
}

pub(super) fn with_date(time: u64, paint: impl FnOnce(&str)) {
    if !crate::windows11() || !matches!(lang!(), Lang::Ru) {
        return paint(&friendly_date(time));
    }
    thread_local! { static DATES: RefCell<Dates> = RefCell::new(Dates::new()); }
    DATES.with_borrow_mut(|d| paint(d.label(time, Instant::now(), friendly_date)));
}

pub(super) fn show_title(name: &str, drives: bool, paint: impl FnOnce(&str)) {
    if drives || name.contains(['\\', '/']) {
        paint(&row_title(name, drives));
    } else {
        paint(name);
    }
}

pub(super) fn ink(modern: bool, selected: bool) -> (u32, u32) {
    if modern && winrust_common::style::style().light() {
        let gray = if selected { 54 } else { 109 };
        return (0, winrust_common::style::rgb(gray, gray, gray));
    }
    let secondary = if selected { mix(pal().dim, pal().text, 0.45) } else { pal().dim };
    (pal().text, secondary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_minute_uses_one_conversion_and_refreshes_after_expiry() {
        let mut dates = Dates::new();
        let now = dates.since;
        let stop = |_| -> String { panic!("unexpected conversion") };
        assert_eq!(dates.label(0, now, stop), "");
        assert_eq!(dates.label(MINUTE, now, |_| "a".into()), "a");
        assert_eq!(dates.label(2 * MINUTE - 1, now, stop), "a");
        assert_eq!(dates.label(2 * MINUTE, now, |_| "b".into()), "b");
        assert_eq!(dates.label(MINUTE, now + Duration::from_secs(3), |_| "c".into()), "c");
    }

    #[test]
    fn scrolling_through_distinct_dates_has_a_fixed_bound() {
        let mut dates = Dates::new();
        let now = dates.since;
        for i in 1..=4 * LIMIT {
            dates.label(i as u64 * MINUTE, now, |v| v.to_string());
            assert!(dates.labels.len() <= LIMIT);
        }
    }
}
