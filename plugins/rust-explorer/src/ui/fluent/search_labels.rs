//! Search labels change when navigating or switching scope. Keep measuring and
//! formatting off the steady-state hover/animation path.
use super::*;
use crate::finding::SearchScope;

struct Labels {
    path: PathBuf,
    scope: SearchScope,
    dpi: u32,
    created: Instant,
    hint: String,
    chip: Option<(String, i32)>,
}

impl Labels {
    fn matches(&self, path: &Path, scope: SearchScope) -> bool {
        self.path == path && self.scope == scope && self.dpi == DPI_GEN.get()
            && self.created.elapsed() < Duration::from_secs(5)
    }
}

thread_local! {
    static LABELS: RefCell<Option<Labels>> = const { RefCell::new(None) };
}

pub(super) unsafe fn paint(dc: HDC, hwnd: HWND, dir: &Path, area: RECT, focused: bool) {
    let source = search_scope();
    let visible = crate::edits::show_search_scope();
    LABELS.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|labels| !labels.matches(dir, source)) {
            *cache = Some(Labels {
                path: dir.into(),
                scope: source,
                dpi: DPI_GEN.get(),
                created: Instant::now(),
                hint: crate::finding::search_hint(source, dir),
                chip: None,
            });
        }
        let Some(labels) = cache.as_mut() else { return };
        if visible && labels.chip.is_none() {
            labels.chip = scope_chip_metrics(hwnd, dir);
        }
        let chip = if visible { labels.chip.as_ref() } else { None };
        let right = scope(dc, chip, area);
        if focused { return; }
        let bounds = rc(area.left + sc(14), area.top, right, area.bottom);
        let is_recent = recent();
        SEARCHING.with_borrow(|query| {
            if let Some(value) = query.as_deref().filter(|_| !is_recent) {
                text(dc, value, bounds, pal().text, DT_LEFT);
            } else {
                text(dc, &labels.hint, bounds, pal().dim, DT_LEFT);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_label_key_includes_folder_scope_and_dpi() {
        let path = Path::new(r"C:\One");
        let labels = Labels {
            path: path.into(),
            scope: SearchScope::Folder,
            dpi: DPI_GEN.get(),
            created: Instant::now(),
            hint: String::new(),
            chip: None,
        };
        assert!(labels.matches(path, SearchScope::Folder));
        assert!(!labels.matches(Path::new(r"C:\Two"), SearchScope::Folder));
        assert!(!labels.matches(path, SearchScope::Drive));
        set_dpi(144);
        assert!(!labels.matches(path, SearchScope::Folder));
        set_dpi(96);
    }
}
