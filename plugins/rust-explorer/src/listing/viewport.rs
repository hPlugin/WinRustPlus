//! Incremental updates to the existing owner-data list.
use crate::*;

fn page(top: isize, per_page: isize) -> Option<(usize, usize)> {
    if top < 0 || per_page <= 0 { return None; }
    // Include a partially visible row at either edge.
    Some(((top as usize).saturating_sub(1), (top as usize).saturating_add(per_page as usize)))
}

fn viewport(list: HWND) -> Option<(usize, usize)> {
    if put(list, LVM_GETVIEW, 0, 0) != LV_VIEW_DETAILS as isize { return None; }
    page(put(list, LVM_GETTOPINDEX, 0, 0), put(list, LVM_GETCOUNTPERPAGE, 0, 0))
}

/// The update pass enumerates changed row indices in increasing order.
fn ranges(mut rows: &[usize], visible: Option<(usize, usize)>, mut emit: impl FnMut(usize, usize)) {
    if let Some((top, bottom)) = visible {
        rows = &rows[rows.partition_point(|&i| i < top)..rows.partition_point(|&i| i <= bottom)];
    }
    let Some((&first, rest)) = rows.split_first() else { return };
    let (mut begin, mut end) = (first, first);
    for &row in rest {
        if row != end + 1 {
            emit(begin, end);
            begin = row;
        }
        end = row;
    }
    emit(begin, end);
}

pub(super) fn redraw(list: HWND, main: HWND, rows: &[usize]) {
    let visible = if list == main && !desk() { viewport(list) } else { None };
    ranges(rows, visible, |first, last| { put(list, LVM_REDRAWITEMS, first, last as isize); });
}

/// New search results extend the virtual list. Leave earlier rows and the scroll offset intact.
pub(crate) fn append(list: HWND, before: usize, total: usize) {
    const NO_INVALIDATE_ALL: isize = 1;
    const NO_SCROLL: isize = 2;
    if total == before { return; }
    let incremental = before > 0 && put(list, LVM_GETVIEW, 0, 0) == LV_VIEW_DETAILS as isize;
    let flags = if incremental { NO_SCROLL | NO_INVALIDATE_ALL } else { NO_SCROLL };
    put(list, LVM_SETITEMCOUNT, total, flags);
    if incremental {
        let (top, bottom) = viewport(list).unwrap_or((0, total - 1));
        let (first, last) = (before.max(top), (total - 1).min(bottom));
        if first <= last { put(list, LVM_REDRAWITEMS, first, last as isize); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_visible_rows_and_merges_adjacent_changes() {
        let rows = [0, 1, 2, 8, 9, 10, 11, 12, 14, 15, 17, 18];
        let mut out = vec![];
        ranges(&rows, page(10, 5), |a, b| out.push((a, b)));
        assert_eq!(out, [(9, 12), (14, 15)]);
        out.clear();
        ranges(&rows, page(20, 2), |a, b| out.push((a, b)));
        assert!(out.is_empty());
        ranges(&rows, page(0, 0), |a, b| out.push((a, b)));
        assert_eq!(out, [(0, 2), (8, 12), (14, 15), (17, 18)]);
        assert_eq!(page(0, 1), Some((0, 1)));
        assert_eq!(page(-1, 2), None);
    }

    #[test]
    fn large_model_only_invalidates_the_visible_range() {
        let rows: Vec<_> = (0..100_000).collect();
        let mut out = vec![];
        ranges(&rows, page(45_000, 32), |a, b| out.push((a, b)));
        assert_eq!(out, [(44_999, 45_032)]);
    }
}
