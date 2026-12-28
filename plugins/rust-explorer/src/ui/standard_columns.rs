//! Windows 11 uses stable initial widths in Details. Measuring the contents is opt-in.
use super::*;

thread_local! {
    static STANDARD: Cell<bool> = const { Cell::new(false) };
    static NAME_WIDTH: Cell<i32> = const { Cell::new(0) };
}

pub(super) fn standard() -> bool { STANDARD.get() }

pub(super) fn drag_name(width: i32) { NAME_WIDTH.set(width); }

pub(super) fn name_limit() -> i32 { NAME_WIDTH.get() }

fn initial(old: [i32; 3], keep: bool) -> ([i32; 3], [i32; 3]) {
    let min = [112, 64, 68].map(sc);
    let mut want = [144, 120, 84].map(sc);
    if keep {
        for k in 0..3 {
            if old[k] > 0 { want[k] = old[k].max(min[k]); }
        }
    }
    (want, min)
}

pub(super) fn prepare(drives: bool, keep: bool) -> bool {
    let enabled = crate::windows11() && !drives && !fitted::on();
    let retained = STANDARD.replace(enabled) && keep;
    if !enabled { return false; }
    if !retained { NAME_WIDTH.set(sc(272)); }
    let (wanted, minimum) = initial(COL_W.get(), retained);
    COL_MIN.set(minimum);
    COL_W.set(wanted);
    true
}

/// Explorer rounds file lengths up to whole KiB. Keep directory estimates in their own units.
pub(super) fn file_size(bytes: u64, russian: bool) -> String {
    let digits = bytes.div_ceil(1024).to_string();
    let mut label = String::with_capacity(digits.len() + 16);
    for (i, digit) in digits.bytes().enumerate() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            label.push(if russian { '\u{a0}' } else { ',' });
        }
        label.push(digit as char);
    }
    label.push_str(if russian { " КБ" } else { " KB" });
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_defaults_respect_drag_and_never_overflow() {
        for dpi in [96, 120, 144, 192, 240] {
            set_dpi(dpi);
            let custom = [sc(139), sc(108), sc(93)];
            assert_eq!(initial(custom, true).0, custom);
            let (want, min) = initial(custom, false);
            assert_eq!(want, [144, 120, 84].map(sc));
            for available in 0..sc(1500) {
                let mut widths = column_widths(available, want, min, sc(200), [2, 0, 1]);
                widths[0] = widths[0].min(sc(272));
                assert!(widths.iter().all(|w| *w >= 0));
                assert!(widths.iter().sum::<i32>() <= available);
            }
        }
        set_dpi(96);
    }

    #[test]
    fn rounds_sizes_up_and_groups_digits_without_overflow() {
        assert_eq!(file_size(0, true), "0 КБ");
        assert_eq!(file_size(1024, true), "1 КБ");
        assert_eq!(file_size(1025, false), "2 KB");
        assert_eq!(file_size(1 << 20, true), "1\u{a0}024 КБ");
        assert_eq!(file_size(u64::MAX, false), "18,014,398,509,481,984 KB");
    }
}
