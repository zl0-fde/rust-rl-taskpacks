use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Source of time, in seconds. Injected so tests are deterministic.
pub trait Clock {
    fn now(&self) -> u64;
}

struct Entry<V> {
    value: V,
    /// Tick of the last put or successful get (key in `by_use`).
    use_tick: u64,
}

/// A least-recently-used cache.
///
/// TODO(feature): entries should also expire `ttl` seconds after they were
/// last written. `ttl` and `clock` are stored but not used yet.
pub struct TtlLru<K, V, C> {
    capacity: usize,
    #[allow(dead_code)]
    ttl: u64,
    #[allow(dead_code)]
    clock: C,
    tick: u64,
    map: HashMap<K, Entry<V>>,
    /// use_tick -> key, oldest first.
    by_use: BTreeMap<u64, K>,
}

impl<K: Hash + Eq + Clone, V, C: Clock> TtlLru<K, V, C> {
    pub fn new(capacity: usize, ttl: u64, clock: C) -> Self {
        TtlLru {
            capacity,
            ttl,
            clock,
            tick: 0,
            map: HashMap::new(),
            by_use: BTreeMap::new(),
        }
    }

    fn next_tick(&mut self) -> u64 {
        self.tick += 1;
        self.tick
    }

    /// Return the value and mark it most recently used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let tick = self.next_tick();
        let e = self.map.get_mut(key)?;
        self.by_use.remove(&e.use_tick);
        e.use_tick = tick;
        self.by_use.insert(tick, key.clone());
        Some(&e.value)
    }

    /// Insert or replace; the entry becomes most recently used. When a new
    /// key would exceed capacity, the least recently used entry is evicted.
    pub fn put(&mut self, key: K, value: V) {
        if let Some(old) = self.map.remove(&key) {
            self.by_use.remove(&old.use_tick);
        }
        if self.capacity == 0 {
            return;
        }
        if self.map.len() >= self.capacity {
            if let Some((_, lru)) = self.by_use.pop_first() {
                self.map.remove(&lru);
            }
        }
        let tick = self.next_tick();
        self.by_use.insert(tick, key.clone());
        self.map.insert(key, Entry { value, use_tick: tick });
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
