//! One idle pass over popular folders. Cache only sort keys: permissions, rows and
//! metadata always come from the normal fresh, foreground enumeration.
mod local;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};
use windows_sys::Win32::Globalization::GetUserDefaultLCID;
use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};

const LIMIT: usize = 2;
const MAX_NAMES: usize = 2048;
const BYTES: usize = 512 * 1024;
const TTL: Duration = Duration::from_secs(60);

pub(super) type Keys = HashMap<String, Vec<u8>>;

struct Warm {
    path: PathBuf,
    locale: u32,
    when: Instant,
    keys: Keys,
}

static READY: Mutex<Vec<Warm>> = Mutex::new(Vec::new());

fn pop(cache: &mut Vec<Warm>, path: &Path, locale: u32, now: Instant) -> Option<Keys> {
    cache.retain(|w| w.locale == locale && now.saturating_duration_since(w.when) < TTL);
    let at = cache.iter().position(|w| w.path == path)?;
    Some(cache.swap_remove(at).keys)
}

pub(super) fn take(path: &Path) -> Option<Keys> {
    let mut ready = READY.try_lock().ok()?;
    if ready.is_empty() { return None; }
    pop(&mut ready, path, unsafe { GetUserDefaultLCID() }, Instant::now())
}

fn warm(start: PathBuf) {
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN); }
    std::thread::sleep(Duration::from_millis(1500));
    if crate::jobs::busy() { return; }
    let candidates = crate::folders::popular(&start);
    if candidates.is_empty() { return; }
    let roots = local::sync_roots();
    let locale = unsafe { GetUserDefaultLCID() };
    let deadline = Instant::now() + Duration::from_millis(60);
    let mut count = 0;
    for path in candidates {
        if count == LIMIT || Instant::now() >= deadline || crate::jobs::busy() { break; }
        if !local::ordinary(&path, &roots) { continue; }
        count += 1;
        let Ok(entries) = std::fs::read_dir(&path) else { continue };
        let mut keys = Keys::new();
        let mut bytes = 0;
        for entry in entries.take(MAX_NAMES) {
            if Instant::now() >= deadline || crate::jobs::busy() { break; }
            let Ok(entry) = entry else { break };
            let Ok(name) = entry.file_name().into_string() else { continue };
            let key = super::name_key(&name);
            bytes += name.capacity() + key.capacity() + size_of::<(String, Vec<u8>)>();
            if bytes > BYTES { break; }
            if !key.is_empty() { keys.insert(name, key); }
        }
        if !keys.is_empty() && let Ok(mut ready) = READY.lock() {
            ready.push(Warm { path, locale, when: Instant::now(), keys });
        }
    }
}

pub(crate) fn schedule(dir: &Path) {
    static START: Once = Once::new();
    if cfg!(test) || crate::desk() { return; }
    START.call_once(|| {
        let start = dir.to_owned();
        let _ = std::thread::Builder::new().name("folder-prefetch".into()).spawn(move || warm(start));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefetch_single_use_and_expiry() {
        let now = Instant::now();
        let path = Path::new(r"C:\Folder");
        let entry = || Warm {
            path: path.into(), locale: 1, when: now,
            keys: HashMap::from([("A".into(), vec![1])]),
        };
        let mut cache = vec![entry()];
        assert!(pop(&mut cache, Path::new(r"C:\Other"), 1, now).is_none());
        let keys = pop(&mut cache, path, 1, now).unwrap();
        assert_eq!(keys.get("A"), Some(&vec![1]));
        assert_eq!(keys.get("a"), None);
        assert!(pop(&mut cache, path, 1, now).is_none());
        assert!(pop(&mut vec![entry()], path, 1, now + TTL).is_none());
        assert!(pop(&mut vec![entry()], path, 2, now).is_none());
    }
}
