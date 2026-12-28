use super::*;
use winrust_common::style::rgb;

/// The colour of a row or tile card: the selection (stronger while the list has the focus), a soft one under the pointer.
pub(crate) fn card_bg(sel: bool, hot: bool, focus: bool) -> u32 {
    if crate::windows11() {
        return highlight(winrust_common::style::style().light(), sel, hot, focus).unwrap_or_else(listbg);
    }
    match (sel, focus) {
        (true, true) => mix(listbg(), pal().accent, if hot { 0.26 } else { 0.20 }),
        (true, false) => mix(listbg(), pal().text, 0.10),
        _ if hot => mix(listbg(), pal().text, 0.055),
        _ => listbg(),
    }
}

fn highlight(light: bool, selected: bool, hot: bool, focus: bool) -> Option<u32> {
    match (light, selected, hot, focus) {
        (_, false, false, _) => None,
        (true, false, true, _) => Some(rgb(229, 243, 255)),
        (true, true, _, false) => Some(rgb(217, 217, 217)),
        (true, true, true, true) => Some(rgb(184, 222, 255)),
        (true, true, false, true) => Some(rgb(204, 232, 255)),
        (false, false, true, _) => Some(rgb(44, 44, 44)),
        (false, true, _, false) => Some(rgb(58, 58, 58)),
        (false, true, true, true) => Some(rgb(46, 79, 104)),
        (false, true, false, true) => Some(rgb(40, 67, 87)),
    }
}

// date_text emits a fixed-width YYYY-MM-DD HH:MM string, or an empty string on failure.
pub(super) fn russian_date(s: String) -> String {
    if s.len() != 16 || !s.is_ascii() { return s; }
    format!("{}.{}.{}{}", &s[8..10], &s[5..7], &s[..4], &s[10..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_is_distinct_from_hover_in_both_themes() {
        for light in [true, false] {
            let selected = highlight(light, true, false, true);
            assert!(selected.is_some());
            assert_ne!(selected, highlight(light, false, true, true));
            assert_ne!(selected, highlight(light, true, false, false));
            assert_eq!(highlight(light, false, false, true), None);
        }
    }

    #[test]
    fn russian_dates_keep_the_time_and_missing_dates_stay_empty() {
        assert_eq!(russian_date("2026-12-27 23:09".into()), "27.12.2026 23:09");
        assert!(russian_date(String::new()).is_empty());
    }
}
