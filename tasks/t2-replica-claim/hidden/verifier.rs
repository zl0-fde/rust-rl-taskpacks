//! Hidden verifier for t2-replica-claim.
//!
//! Races are usually tested with threads and luck. This verifier makes the
//! race deterministic instead: `AdversaryKv` lets "another replica" write the
//! key right before the k-th store operation on that key, for every k. Any
//! read-then-write implementation is caught on the schedule that splits its
//! read from its write, every run. A threaded stress test is kept as a
//! second, real-concurrency check.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};

use replica_claim::{Claim, Claimer, Kv, MemKv};

const RIVAL: &str = "replica-rival";

/// A store where a rival replica writes `key` just before operation number
/// `strike_at` on that key (0 = before the first operation).
struct AdversaryKv {
    map: Mutex<HashMap<String, String>>,
    strike_at: usize,
    ops: Mutex<HashMap<String, usize>>,
    lost_updates: AtomicUsize,
}

impl AdversaryKv {
    fn new(strike_at: usize) -> Self {
        AdversaryKv {
            map: Mutex::new(HashMap::new()),
            strike_at,
            ops: Mutex::new(HashMap::new()),
            lost_updates: AtomicUsize::new(0),
        }
    }

    /// Count an operation on `key`, and let the rival write first when it is
    /// the chosen one and the key is still free.
    fn before_op(&self, key: &str) {
        let mut ops = self.ops.lock().unwrap();
        let n = ops.entry(key.to_string()).or_insert(0);
        if *n == self.strike_at {
            self.map
                .lock()
                .unwrap()
                .entry(key.to_string())
                .or_insert_with(|| RIVAL.to_string());
        }
        *n += 1;
    }

    fn value(&self, key: &str) -> Option<String> {
        self.map.lock().unwrap().get(key).cloned()
    }

    fn op_count(&self, key: &str) -> usize {
        self.ops.lock().unwrap().get(key).copied().unwrap_or(0)
    }
}

impl Kv for AdversaryKv {
    fn get(&self, key: &str) -> Option<String> {
        // The read is taken *before* the rival's write lands: model it as
        // "read happened, then the rival wrote" by snapshotting first.
        let snapshot = self.value(key);
        self.before_op(key);
        snapshot
    }

    fn put(&self, key: &str, value: &str) {
        self.before_op(key);
        let mut m = self.map.lock().unwrap();
        if let Some(old) = m.get(key) {
            if old != value {
                self.lost_updates.fetch_add(1, Ordering::SeqCst);
            }
        }
        m.insert(key.to_string(), value.to_string());
    }

    fn put_if_absent(&self, key: &str, value: &str) -> bool {
        self.before_op(key);
        let mut m = self.map.lock().unwrap();
        if m.contains_key(key) {
            return false;
        }
        m.insert(key.to_string(), value.to_string());
        true
    }
}

/// The result must agree with what the store says, and nobody's claim may
/// have been overwritten.
fn assert_consistent(kv: &AdversaryKv, key: &str, me: &str, got: &Claim, schedule: &str) {
    let stored = kv.value(key);
    assert_eq!(
        kv.lost_updates.load(Ordering::SeqCst),
        0,
        "{schedule}: a claim was overwritten (result {got:?}, store {stored:?})"
    );
    match got {
        Claim::Acquired | Claim::AlreadyOwned => {
            assert_eq!(stored.as_deref(), Some(me), "{schedule}: reported {got:?} but store says {stored:?}")
        }
        Claim::OwnedBy(o) => {
            assert_ne!(o, me, "{schedule}: OwnedBy(self) should be AlreadyOwned");
            assert_eq!(stored.as_deref(), Some(o.as_str()), "{schedule}: reported {got:?} but store says {stored:?}")
        }
    }
}

#[test]
fn every_interleaving_with_one_rival() {
    // Try the rival's write before each possible store operation. Once
    // `strike_at` is past the last operation the rival never interferes, so
    // the claim must succeed: that rules out "always say OwnedBy".
    for strike_at in 0..8 {
        let kv = Arc::new(AdversaryKv::new(strike_at));
        let me = Claimer::new(kv.clone(), "replica-a");
        let got = me.claim("invoice-run-7");
        let key = "job:invoice-run-7";
        let schedule = format!("rival writes before op #{strike_at}");
        assert_consistent(&kv, key, "replica-a", &got, &schedule);
        if strike_at >= kv.op_count(key) {
            assert_eq!(got, Claim::Acquired, "{schedule}: rival never wrote, claim should win");
        }
        // A retry is idempotent and stays consistent.
        let again = me.claim("invoice-run-7");
        match got {
            Claim::Acquired | Claim::AlreadyOwned => assert_eq!(again, Claim::AlreadyOwned, "{schedule}: retry"),
            Claim::OwnedBy(ref o) => assert_eq!(again, Claim::OwnedBy(o.clone()), "{schedule}: retry"),
        }
        assert_consistent(&kv, key, "replica-a", &again, &schedule);
    }
}

#[test]
fn sequential_two_replicas() {
    // With no interference at all, many jobs and two replicas behave as
    // the contract says.
    let kv = Arc::new(MemKv::default());
    let a = Claimer::new(kv.clone(), "a");
    let b = Claimer::new(kv, "b");
    for job in 0..200 {
        let id = format!("j{job}");
        let (first, second) = if job % 2 == 0 { (&a, &b) } else { (&b, &a) };
        assert_eq!(first.claim(&id), Claim::Acquired);
        assert_eq!(second.claim(&id), Claim::OwnedBy(first.owner().to_string()));
        assert_eq!(first.claim(&id), Claim::AlreadyOwned);
    }
}

/// A store that yields inside every call, to widen real race windows.
#[derive(Default)]
struct YieldingKv(MemKv);

impl Kv for YieldingKv {
    fn get(&self, key: &str) -> Option<String> {
        let v = self.0.get(key);
        std::thread::yield_now();
        v
    }
    fn put(&self, key: &str, value: &str) {
        std::thread::yield_now();
        self.0.put(key, value)
    }
    fn put_if_absent(&self, key: &str, value: &str) -> bool {
        std::thread::yield_now();
        self.0.put_if_absent(key, value)
    }
}

#[test]
fn threaded_stress_exactly_one_winner() {
    const REPLICAS: usize = 8;
    const JOBS: usize = 300;
    let kv = Arc::new(YieldingKv::default());
    let barrier = Arc::new(Barrier::new(REPLICAS));
    let handles: Vec<_> = (0..REPLICAS)
        .map(|r| {
            let kv = kv.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let me = Claimer::new(kv, format!("replica-{r}"));
                barrier.wait();
                (0..JOBS)
                    .map(|j| me.claim(&format!("job-{j}")) == Claim::Acquired)
                    .collect::<Vec<bool>>()
            })
        })
        .collect();
    let wins: Vec<Vec<bool>> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    for j in 0..JOBS {
        let winners = wins.iter().filter(|w| w[j]).count();
        assert_eq!(winners, 1, "job-{j} had {winners} winners");
    }
}
