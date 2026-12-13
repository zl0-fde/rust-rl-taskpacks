# Add expiry (TTL) to the LRU cache

`TtlLru` in `src/lib.rs` is a working least-recently-used cache. Its
constructor already takes a `ttl` (seconds) and a `Clock`, but neither is
used. Implement expiry with this contract (`now` is `clock.now()` at the time
of the call):

- `put(k, v)` at time `now` stores `v` with `expires_at = now + ttl`
  (saturating at `u64::MAX`). An entry is **live** while `now < expires_at`.
  With `ttl == 0` nothing is ever live.
- `put` on an existing key replaces the value and restarts its lifetime.
- `get(k)` returns the value only if the entry is live. A successful `get`
  makes the entry most recently used but does **not** extend its lifetime.
- "Recently used" means the latest successful `get` or `put` of that key.
- Expired entries never count toward capacity. When `put` adds a key that is
  not live and the cache already holds `capacity` live entries, evict the
  least recently used live entry. Replacing a live key never evicts anything.
  `capacity == 0` stores nothing.
- `len()` is the number of live entries at `now`; `is_empty()` is `len() == 0`.
- The clock never goes backwards.

Keep the public API (`Clock`, `TtlLru::new/get/put/len/is_empty`) unchanged.
Any internal data structure is fine. Hidden tests compare the cache with a
simple model over long random sequences of operations and clock moves.
