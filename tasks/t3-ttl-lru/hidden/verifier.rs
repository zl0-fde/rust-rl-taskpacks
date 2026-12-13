//! Hidden verifier for t3-ttl-lru.
//!
//! Differential testing: the cache under test and a tiny, obviously correct
//! model receive the same long random sequence of get / put / len calls and
//! clock moves (fixed seeds). Every answer must match. The model only fixes
//! observable behaviour, so any internal data structure passes.

use std::cell::Cell;
use std::rc::Rc;

use ttl_lru::{Clock, TtlLru};

struct ManualClock(Rc<Cell<u64>>);

impl Clock for ManualClock {
    fn now(&self) -> u64 {
        self.0.get()
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// The contract, written as directly as possible.
struct Model {
    capacity: usize,
    ttl: u64,
    tick: u64,
    /// (key, value, expires_at, last_used)
    slots: Vec<(u32, u64, u64, u64)>,
}

impl Model {
    fn live(&self, now: u64) -> impl Iterator<Item = &(u32, u64, u64, u64)> {
        self.slots.iter().filter(move |s| now < s.2)
    }
    fn get(&mut self, k: u32, now: u64) -> Option<u64> {
        self.tick += 1;
        let tick = self.tick;
        let s = self.slots.iter_mut().find(|s| s.0 == k && now < s.2)?;
        s.3 = tick;
        Some(s.1)
    }
    fn put(&mut self, k: u32, v: u64, now: u64) {
        self.slots.retain(|s| s.0 != k && now < s.2);
        let expires = now.saturating_add(self.ttl);
        if self.capacity == 0 || expires <= now {
            return;
        }
        if self.slots.len() >= self.capacity {
            let oldest = self.slots.iter().map(|s| s.3).min().unwrap();
            self.slots.retain(|s| s.3 != oldest);
        }
        self.tick += 1;
        self.slots.push((k, v, expires, self.tick));
    }
    fn len(&self, now: u64) -> usize {
        self.live(now).count()
    }
}

fn run(seed: u64, steps: usize, keys: u64, max_cap: u64, max_ttl: u64, max_step: u64) {
    let mut rng = Rng(seed);
    let capacity = rng.below(max_cap + 1) as usize;
    let ttl = rng.below(max_ttl + 1);
    let t = Rc::new(Cell::new(rng.below(1 << 20)));
    let mut cache = TtlLru::new(capacity, ttl, ManualClock(t.clone()));
    let mut model = Model { capacity, ttl, tick: 0, slots: Vec::new() };
    for step in 0..steps {
        let ctx = || format!("seed={seed:#x} step={step} cap={capacity} ttl={ttl} now={}", t.get());
        match rng.below(10) {
            0..=3 => {
                let k = rng.below(keys) as u32;
                let v = rng.next();
                cache.put(k, v);
                model.put(k, v, t.get());
            }
            4..=7 => {
                let k = rng.below(keys) as u32;
                let want = model.get(k, t.get());
                assert_eq!(cache.get(&k).copied(), want, "get({k}) {}", ctx());
            }
            8 => {
                assert_eq!(cache.len(), model.len(t.get()), "len {}", ctx());
                assert_eq!(cache.is_empty(), model.len(t.get()) == 0, "is_empty {}", ctx());
            }
            _ => t.set(t.get() + rng.below(max_step + 1)),
        }
    }
}

#[test]
fn exact_expiry_boundary() {
    let t = Rc::new(Cell::new(50));
    let mut c = TtlLru::new(4, 5, ManualClock(t.clone()));
    c.put(1u32, 10u64);
    t.set(54);
    assert_eq!(c.get(&1), Some(&10), "live one second before expiry");
    t.set(55);
    assert_eq!(c.get(&1), None, "dead exactly at expires_at");
}

#[test]
fn get_does_not_extend_lifetime() {
    let t = Rc::new(Cell::new(0));
    let mut c = TtlLru::new(4, 10, ManualClock(t.clone()));
    c.put(1u32, 1u64);
    t.set(9);
    assert_eq!(c.get(&1), Some(&1));
    t.set(10);
    assert_eq!(c.get(&1), None);
}

#[test]
fn expired_entries_do_not_take_space() {
    let t = Rc::new(Cell::new(0));
    let mut c = TtlLru::new(2, 10, ManualClock(t.clone()));
    c.put(1u32, 1u64); // will expire
    t.set(5);
    c.put(2, 2);
    t.set(8);
    assert_eq!(c.get(&1), Some(&1)); // 1 is now most recently used
    t.set(10); // 1 is dead, 2 is live but least recently used
    c.put(3, 3); // fits without evicting 2
    assert_eq!(c.get(&2), Some(&2));
    assert_eq!(c.get(&3), Some(&3));
    assert_eq!(c.len(), 2);
}

#[test]
fn zero_ttl_and_zero_capacity() {
    let t = Rc::new(Cell::new(7));
    let mut c = TtlLru::new(3, 0, ManualClock(t.clone()));
    c.put(1u32, 1u64);
    assert_eq!(c.get(&1), None);
    assert!(c.is_empty());
    let mut z = TtlLru::new(0, 100, ManualClock(t));
    z.put(1u32, 1u64);
    assert_eq!(z.get(&1), None);
}

#[test]
fn huge_ttl_saturates() {
    let t = Rc::new(Cell::new(u64::MAX - 5));
    let mut c = TtlLru::new(2, u64::MAX, ManualClock(t.clone()));
    c.put(1u32, 1u64);
    t.set(u64::MAX - 1);
    assert_eq!(c.get(&1), Some(&1));
    t.set(u64::MAX);
    assert_eq!(c.get(&1), None);
}

#[test]
fn differential_small_caches() {
    for i in 0..400u64 {
        run(0xC0FFEE ^ (i * 0x9E37_79B9), 400, 8, 5, 12, 4);
    }
}

#[test]
fn differential_wider_ranges() {
    for i in 0..60u64 {
        run(0xBADC0DE ^ (i * 0x9E37_79B9), 3000, 64, 40, 200, 30);
    }
}
