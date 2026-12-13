use std::hash::Hash;

/// Source of time, in seconds. Injected so tests are deterministic.
pub trait Clock {
    fn now(&self) -> u64;
}

struct Slot<K, V> {
    key: K,
    value: V,
    expires_at: u64,
    last_used: u64,
}

/// Another valid implementation: a plain vector scanned on every call.
/// O(capacity) per operation, which is fine for small caches, and shows the
/// verifier does not depend on a particular data structure.
pub struct TtlLru<K, V, C> {
    capacity: usize,
    ttl: u64,
    clock: C,
    tick: u64,
    slots: Vec<Slot<K, V>>,
}

impl<K: Hash + Eq + Clone, V, C: Clock> TtlLru<K, V, C> {
    pub fn new(capacity: usize, ttl: u64, clock: C) -> Self {
        TtlLru {
            capacity,
            ttl,
            clock,
            tick: 0,
            slots: Vec::new(),
        }
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        let now = self.clock.now();
        self.slots.retain(|s| s.expires_at > now);
        self.tick += 1;
        let tick = self.tick;
        let slot = self.slots.iter_mut().find(|s| &s.key == key)?;
        slot.last_used = tick;
        Some(&slot.value)
    }

    pub fn put(&mut self, key: K, value: V) {
        let now = self.clock.now();
        self.slots.retain(|s| s.expires_at > now && s.key != key);
        let expires_at = now.saturating_add(self.ttl);
        if self.capacity == 0 || expires_at <= now {
            return;
        }
        if self.slots.len() >= self.capacity {
            let lru = (0..self.slots.len())
                .min_by_key(|&i| self.slots[i].last_used)
                .expect("non-empty");
            self.slots.swap_remove(lru);
        }
        self.tick += 1;
        self.slots.push(Slot {
            key,
            value,
            expires_at,
            last_used: self.tick,
        });
    }

    pub fn len(&self) -> usize {
        let now = self.clock.now();
        self.slots.iter().filter(|s| s.expires_at > now).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
