use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Source of time, in seconds. Injected so tests are deterministic.
pub trait Clock {
    fn now(&self) -> u64;
}

struct Entry<V> {
    value: V,
    /// Live while `now < expires_at`.
    expires_at: u64,
    /// Tick of the last put (key in `by_expiry`).
    put_tick: u64,
    /// Tick of the last put or successful get (key in `by_use`).
    use_tick: u64,
}

/// WRONG on purpose: a successful get restarts the entry's lifetime (sliding expiry).
///
/// A least-recently-used cache whose entries also expire `ttl` seconds
/// after they were last written.
///
/// All operations are O(log n). Expired entries are removed lazily, but
/// never count toward capacity or `len`.
pub struct TtlLru<K, V, C> {
    capacity: usize,
    ttl: u64,
    clock: C,
    tick: u64,
    map: HashMap<K, Entry<V>>,
    /// use_tick -> key, oldest first.
    by_use: BTreeMap<u64, K>,
    /// (expires_at, put_tick) -> key, soonest first.
    by_expiry: BTreeMap<(u64, u64), K>,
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
            by_expiry: BTreeMap::new(),
        }
    }

    fn next_tick(&mut self) -> u64 {
        self.tick += 1;
        self.tick
    }

    fn remove(&mut self, key: &K) -> Option<Entry<V>> {
        let e = self.map.remove(key)?;
        self.by_use.remove(&e.use_tick);
        self.by_expiry.remove(&(e.expires_at, e.put_tick));
        Some(e)
    }

    /// Drop every entry with `expires_at <= now`.
    fn purge_expired(&mut self, now: u64) {
        while let Some((&(exp, _), _)) = self.by_expiry.first_key_value() {
            if exp > now {
                break;
            }
            let (_, key) = self.by_expiry.pop_first().expect("non-empty");
            if let Some(e) = self.map.remove(&key) {
                self.by_use.remove(&e.use_tick);
            }
        }
    }

    /// Return the value if the entry is live, and mark it most recently used.
    /// Does not extend the entry's lifetime.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let now = self.clock.now();
        let expires_at = self.map.get(key)?.expires_at;
        if expires_at <= now {
            self.remove(key);
            return None;
        }
        let tick = self.next_tick();
        let e = self.map.get_mut(key).expect("checked above");
        self.by_expiry.remove(&(e.expires_at, e.put_tick));
        e.expires_at = now.saturating_add(self.ttl);
        self.by_expiry.insert((e.expires_at, e.put_tick), key.clone());
        self.by_use.remove(&e.use_tick);
        e.use_tick = tick;
        self.by_use.insert(tick, key.clone());
        Some(&e.value)
    }

    /// Insert or replace. The entry lives for `ttl` seconds from now and
    /// becomes most recently used. When a new key would exceed capacity, the
    /// least recently used live entry is evicted.
    pub fn put(&mut self, key: K, value: V) {
        let now = self.clock.now();
        self.remove(&key);
        self.purge_expired(now);
        let expires_at = now.saturating_add(self.ttl);
        if self.capacity == 0 || expires_at <= now {
            return;
        }
        if self.map.len() >= self.capacity {
            if let Some((_, lru)) = self.by_use.pop_first() {
                let e = self.map.remove(&lru).expect("indexes agree");
                self.by_expiry.remove(&(e.expires_at, e.put_tick));
            }
        }
        let tick = self.next_tick();
        self.by_use.insert(tick, key.clone());
        self.by_expiry.insert((expires_at, tick), key.clone());
        self.map.insert(
            key,
            Entry {
                value,
                expires_at,
                put_tick: tick,
                use_tick: tick,
            },
        );
    }

    /// Number of live entries right now.
    pub fn len(&self) -> usize {
        let now = self.clock.now();
        let expired = self.by_expiry.range(..=(now, u64::MAX)).count();
        self.map.len() - expired
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
