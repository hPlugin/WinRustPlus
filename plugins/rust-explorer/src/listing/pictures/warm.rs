//! LRU of decoded thumbnail pixels. Slot numbers are independent of native image-list indices.
use super::cache::ThumbKey;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

const MAX_ENTRIES: usize = 4096;

struct Entry {
    stamp: u64,
    pixels: Box<[u32]>,
}

pub(super) struct WarmThumbCache {
    cap: usize,
    bytes: usize,
    clock: u64,
    map: HashMap<Rc<ThumbKey>, Entry>,
    by_path: HashMap<String, Vec<Rc<ThumbKey>>>,
    order: BTreeMap<u64, Rc<ThumbKey>>,
}

impl WarmThumbCache {
    pub(super) fn new(cap: usize) -> Self {
        Self {
            cap,
            bytes: 0,
            clock: 0,
            map: HashMap::new(),
            by_path: HashMap::new(),
            order: BTreeMap::new(),
        }
    }

    pub(super) fn clear(&mut self) {
        *self = Self::new(self.cap);
    }

    pub(super) fn set_limit(&mut self, cap: usize) {
        self.cap = cap;
    }

    pub(super) fn over_limit(&self) -> bool {
        self.bytes > self.cap
    }

    /// The UI calls this after replaying queued hits, within its normal drain budget.
    pub(super) fn trim(&mut self, count: usize) {
        for _ in 0..count {
            if !self.over_limit() {
                break;
            }
            self.evict();
        }
    }

    pub(super) fn contains(&self, key: &ThumbKey) -> bool {
        self.map.contains_key(key)
    }

    pub(super) fn get(&mut self, key: &ThumbKey) -> Option<&[u32]> {
        let entry = self.map.get_mut(key)?;
        if entry.stamp != self.clock {
            let key = self.order.remove(&entry.stamp)?;
            self.clock += 1;
            entry.stamp = self.clock;
            self.order.insert(self.clock, key);
        }
        Some(&entry.pixels)
    }

    pub(super) fn remove_path(&mut self, path: &str) {
        let Some(keys) = self.by_path.remove(path) else { return };
        for key in keys {
            if let Some(entry) = self.map.remove(&key) {
                self.bytes -= std::mem::size_of_val(entry.pixels.as_ref());
                self.order.remove(&entry.stamp);
            }
        }
    }

    fn evict(&mut self) {
        let Some((_, key)) = self.order.pop_first() else { return };
        if let Some(entry) = self.map.remove(&key) {
            self.bytes -= std::mem::size_of_val(entry.pixels.as_ref());
        }
        if let Some(keys) = self.by_path.get_mut(&key.path) {
            keys.retain(|other| !Rc::ptr_eq(other, &key));
            if keys.is_empty() {
                self.by_path.remove(&key.path);
            }
        }
    }

    pub(super) fn insert(&mut self, key: ThumbKey, pixels: Box<[u32]>) {
        let add = std::mem::size_of_val(pixels.as_ref());
        if add == 0 || add > self.cap || self.over_limit() {
            return;
        }
        let replacing = self.map.remove(&key).and_then(|entry| {
            self.bytes -= std::mem::size_of_val(entry.pixels.as_ref());
            self.order.remove(&entry.stamp)
        });
        while self.bytes > self.cap - add || self.map.len() >= MAX_ENTRIES {
            self.evict();
        }
        let key = replacing.unwrap_or_else(|| {
            let key = Rc::new(key);
            self.by_path.entry(key.path.clone()).or_default().push(key.clone());
            key
        });
        self.clock += 1;
        self.bytes += add;
        self.order.insert(self.clock, key.clone());
        self.map.insert(key, Entry { stamp: self.clock, pixels });
    }

    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }
}

#[cfg(test)]
mod tests;
