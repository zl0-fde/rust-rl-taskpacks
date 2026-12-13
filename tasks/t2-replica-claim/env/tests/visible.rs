use std::sync::Arc;

use replica_claim::{Claim, Claimer, MemKv};

#[test]
fn single_replica_and_retry() {
    let kv = Arc::new(MemKv::default());
    let a = Claimer::new(kv.clone(), "replica-a");
    let b = Claimer::new(kv, "replica-b");
    assert_eq!(a.claim("42"), Claim::Acquired);
    assert_eq!(a.claim("42"), Claim::AlreadyOwned);
    assert_eq!(b.claim("42"), Claim::OwnedBy("replica-a".into()));
}
