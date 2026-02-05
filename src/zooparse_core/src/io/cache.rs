use std::borrow::Borrow;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// A very simple and fast direct-mapped cache.
/// When a collision occurs, the old entry is overwritten.
pub struct TinyCache<K, V, const N: usize> {
    entries: Box<[Option<(K, V)>; N]>,
}

impl<K: Eq + Hash, V: Copy, const N: usize> TinyCache<K, V, N> {
    pub fn new() -> Self {
        let entries = Box::new([const { None }; N]);
        Self { entries }
    }

    fn hash_key<Q: Hash + ?Sized>(&self, key: &Q) -> usize {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        (hasher.finish() as usize) % N
    }

    pub fn get<Q>(&self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let idx = self.hash_key(key);
        self.entries[idx].as_ref().and_then(
            |(k, v)| {
                if k.borrow() == key { Some(*v) } else { None }
            },
        )
    }

    pub fn put(&mut self, key: K, value: V) {
        let idx = self.hash_key(&key);
        self.entries[idx] = Some((key, value));
    }
}

impl<K: Eq + Hash, V: Copy, const N: usize> Default for TinyCache<K, V, N> {
    fn default() -> Self {
        Self::new()
    }
}
