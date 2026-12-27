use super::*;

fn key(path: &str, edge: i32) -> ThumbKey {
    ThumbKey { path: path.into(), time: 42, size: 256, px: edge }
}

fn pixels(edge: usize, color: u32) -> Box<[u32]> {
    vec![color; edge * edge].into_boxed_slice()
}

#[test]
fn revisiting_a_folder_keeps_its_picture_hot() {
    let mut cache = WarmThumbCache::new(128);
    cache.insert(key("photos/a", 4), pixels(4, 1));
    cache.insert(key("music/b", 4), pixels(4, 2));
    assert_eq!(cache.get(&key("photos/a", 4)).unwrap()[0], 1);
    cache.insert(key("videos/c", 4), pixels(4, 3));
    assert!(cache.contains(&key("photos/a", 4)));
    assert!(!cache.contains(&key("music/b", 4)));
    assert!(cache.contains(&key("videos/c", 4)));
    assert_eq!(cache.bytes(), 128);
}

#[test]
fn invalidation_cannot_evict_a_reinserted_file_at_its_old_position() {
    let mut cache = WarmThumbCache::new(128);
    cache.insert(key("a", 4), pixels(4, 1));
    cache.insert(key("b", 4), pixels(4, 2));
    cache.remove_path("a");
    cache.insert(key("a", 4), pixels(4, 3));
    cache.insert(key("c", 4), pixels(4, 4));
    assert_eq!(cache.get(&key("a", 4)).unwrap()[0], 3);
    assert!(!cache.contains(&key("b", 4)));
    assert_eq!(cache.order.len(), cache.map.len());
}

#[test]
fn pressure_is_handled_in_slices_and_recovery_does_not_preallocate() {
    let mut cache = WarmThumbCache::new(192);
    for path in ["a", "b", "c"] {
        cache.insert(key(path, 4), pixels(4, 7));
    }
    cache.set_limit(64);
    cache.trim(1);
    assert_eq!(cache.bytes(), 128);
    assert!(cache.over_limit());
    cache.trim(1);
    assert_eq!(cache.bytes(), 64);
    assert!(cache.contains(&key("c", 4)));
    assert!(!cache.over_limit());
    cache.insert(key("oversized", 8), pixels(8, 8));
    assert_eq!(cache.bytes(), 64);
    cache.set_limit(512);
    assert_eq!(cache.bytes(), 64);
    cache.insert(key("c", 8), pixels(8, 9));
    assert_eq!(cache.bytes(), 320);
    cache.remove_path("c");
    assert_eq!(cache.bytes(), 0);
    assert!(cache.order.is_empty() && cache.map.is_empty() && cache.by_path.is_empty());
}

#[test]
fn tiny_images_still_obey_the_entry_limit() {
    let mut cache = WarmThumbCache::new(1 << 20);
    for n in 0..=MAX_ENTRIES {
        cache.insert(key(&n.to_string(), 1), pixels(1, 0));
    }
    assert_eq!(cache.order.len(), MAX_ENTRIES);
    assert_eq!(cache.map.len(), MAX_ENTRIES);
    assert_eq!(cache.by_path.len(), MAX_ENTRIES);
    assert!(!cache.contains(&key("0", 1)));
    cache.clear();
    assert_eq!(cache.bytes(), 0);
    assert_eq!(cache.order.len(), 0);
}
