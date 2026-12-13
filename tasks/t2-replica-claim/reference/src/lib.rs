use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A key-value store shared by all replicas.
///
/// Each method is atomic on its own. Nothing is atomic across two calls:
/// another replica may write between a `get` and a later `put`.
pub trait Kv: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    /// Unconditional write.
    fn put(&self, key: &str, value: &str);
    /// Atomic insert: writes only if `key` is absent. Returns true if written.
    fn put_if_absent(&self, key: &str, value: &str) -> bool;
}

/// In-memory store for tests and local runs.
#[derive(Default)]
pub struct MemKv {
    map: Mutex<HashMap<String, String>>,
}

impl Kv for MemKv {
    fn get(&self, key: &str) -> Option<String> {
        self.map.lock().unwrap().get(key).cloned()
    }

    fn put(&self, key: &str, value: &str) {
        self.map.lock().unwrap().insert(key.to_string(), value.to_string());
    }

    fn put_if_absent(&self, key: &str, value: &str) -> bool {
        let mut m = self.map.lock().unwrap();
        if m.contains_key(key) {
            return false;
        }
        m.insert(key.to_string(), value.to_string());
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    /// This replica now owns the job.
    Acquired,
    /// This replica already owned the job (a retry).
    AlreadyOwned,
    /// Another replica owns the job.
    OwnedBy(String),
}

/// One replica's view of job ownership.
pub struct Claimer<K: Kv> {
    kv: Arc<K>,
    owner: String,
}

impl<K: Kv> Claimer<K> {
    pub fn new(kv: Arc<K>, owner: impl Into<String>) -> Self {
        Claimer {
            kv,
            owner: owner.into(),
        }
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// Claim `job_id` for this replica.
    ///
    /// The decision is made by one atomic store operation
    /// (`put_if_absent`), never by a read followed by a write. If the insert
    /// loses, the existing owner is read back; a claim is never removed, so
    /// that read always finds a value.
    pub fn claim(&self, job_id: &str) -> Claim {
        let key = format!("job:{job_id}");
        if self.kv.put_if_absent(&key, &self.owner) {
            return Claim::Acquired;
        }
        match self.kv.get(&key) {
            Some(o) if o == self.owner => Claim::AlreadyOwned,
            Some(o) => Claim::OwnedBy(o),
            None => unreachable!("put_if_absent failed, so the key exists and claims are never deleted"),
        }
    }
}
