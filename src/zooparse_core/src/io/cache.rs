use std::borrow::Borrow;
use std::hash::{Hash, Hasher};

/// A very simple and fast direct-mapped cache.
/// When a collision occurs, the old entry is overwritten.
/// Uses a fast non-cryptographic hash function.
pub struct TinyCache<K, V, const N: usize> {
    entries: Box<[Option<(K, V)>]>,
}

impl<K: Eq + Hash, V, const N: usize> TinyCache<K, V, N> {
    pub fn new() -> Self {
        let mut entries = Vec::with_capacity(N);
        for _ in 0..N {
            entries.push(None);
        }
        Self {
            entries: entries.into_boxed_slice(),
        }
    }

    #[inline]
    fn hash_key<Q: Hash + ?Sized>(&self, key: &Q) -> usize {
        let mut hasher = FastHasher::default();
        key.hash(&mut hasher);
        (hasher.finish() as usize) % N
    }

    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let idx = self.hash_key(key);
        self.entries[idx]
            .as_ref()
            .and_then(|(k, v)| if k.borrow() == key { Some(v) } else { None })
    }

    pub fn put(&mut self, key: K, value: V) {
        let idx = self.hash_key(&key);
        self.entries[idx] = Some((key, value));
    }
}

impl<K: Eq + Hash, V, const N: usize> Default for TinyCache<K, V, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// A simple XOR-shift based hasher for maximum performance in TinyCache.
#[derive(Default)]
struct FastHasher(u64);

impl Hasher for FastHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = self.0.wrapping_add(byte as u64);
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
        }
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0 = self.0.wrapping_add(i);
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
    }
}

/// A sharded version of TinyCache to reduce contention in concurrent environments.
pub struct ShardedTinyCache<K, V, const N: usize, const SHARDS: usize> {
    shards: Box<[parking_lot::RwLock<TinyCache<K, V, N>>]>,
}

impl<K: Eq + Hash, V: Send + Sync, const N: usize, const SHARDS: usize>
    ShardedTinyCache<K, V, N, SHARDS>
{
    pub fn new() -> Self {
        let mut shards = Vec::with_capacity(SHARDS);
        for _ in 0..SHARDS {
            shards.push(parking_lot::RwLock::new(TinyCache::new()));
        }
        Self {
            shards: shards.into_boxed_slice(),
        }
    }

    #[inline]
    fn get_shard_idx<Q: Hash + ?Sized>(&self, key: &Q) -> usize {
        let mut hasher = FastHasher::default();
        key.hash(&mut hasher);
        (hasher.finish() as usize) % SHARDS
    }

    pub fn put(&self, key: K, value: V) {
        let idx = self.get_shard_idx(&key);
        self.shards[idx].write().put(key, value);
    }

    /// Access an entry from the cache using a closure while holding the shard lock.
    pub fn get_entry<Q, R, F>(&self, key: &Q, f: F) -> Option<R>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
        F: FnOnce(&V) -> R,
    {
        let idx = self.get_shard_idx(key);
        let shard = self.shards[idx].read();
        shard.get(key).map(f)
    }
}

// Keep the cloned get for convenience where V: Clone
impl<K: Eq + Hash, V: Clone + Send + Sync, const N: usize, const SHARDS: usize>
    ShardedTinyCache<K, V, N, SHARDS>
{
    pub fn get<Q>(&self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.get_entry(key, |v| v.clone())
    }
}

impl<K: Eq + Hash, V: Send + Sync, const N: usize, const SHARDS: usize> Default
    for ShardedTinyCache<K, V, N, SHARDS>
{
    fn default() -> Self {
        Self::new()
    }
}
