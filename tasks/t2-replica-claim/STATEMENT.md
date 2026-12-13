# Idempotent job claim across replicas

Several replicas of a worker service share one key-value store (the `Kv`
trait). Before a replica runs a billing job it calls `Claimer::claim(job_id)`.
In production a job was sometimes run twice: two replicas were both told
they had acquired it.

Fix `Claimer::claim` in `src/lib.rs` so that it meets this contract, even when
many replicas (each with its own `Claimer`, all sharing the same `Kv`) call it
at the same time:

- Exactly one replica ever gets `Claim::Acquired` for a given job id.
- A claim is idempotent: when the replica that owns the job calls `claim`
  again (for example on a retry), it gets `Claim::AlreadyOwned`, not an error
  and not a second `Acquired`.
- Any other replica gets `Claim::OwnedBy(owner)` with the owner's name.
- A replica must never overwrite another replica's claim in the store.

Constraints:

- Do not change the `Kv` trait, the `Claim` enum or the public signatures.
  Other `Kv` implementations (for example a networked store) are used in
  production, so the fix must rely only on the guarantees `Kv` documents.
- A lock inside `Claimer` does not help: replicas run in different processes
  and do not share memory, only the store.
