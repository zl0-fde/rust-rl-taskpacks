# rust-rl-taskpacks

Verifiable coding tasks for evaluating and training AI coding models, in
Rust with the standard library only. Each task is a self-contained "task
pack": starting code with a real defect or missing feature, a statement,
hidden deterministic verifier tests, a reference solution, alternative
correct solutions, and deliberately wrong solutions. The `taskpack` runner
proves, in a clean directory, that the verifier separates them:

| variant | expected |
|---|---|
| `original` (buggy / incomplete starting code) | **fails** |
| `reference` | passes |
| `alts/*` (other valid implementations) | pass |
| `wrong/*` (hard-coded, partial, or subtly wrong) | **fail** |

A task whose verifier lets a wrong solution through, or rejects a valid
alternative, is reported as `BAD`. A task flagged in `task.toml`
(for example `flags = ["ambiguous"]`) is reported as not shippable.

## Tasks

| id | type | what it tests | how the verifier stays honest |
|---|---|---|---|
| `t1-usage-buckets` | bug | Usage totals per billing window: half-open boundary off-by-one, dropped partial window, and a `u64` overflow in the textbook `ceil` | Differential test against a window-by-window oracle (128-bit math) on 5,000 seeded inputs, plus edge cases near `u64::MAX`. Rejects a solution that special-cases the visible example, one that overflows, and one that adds an extra window. |
| `t2-replica-claim` | bug (concurrency) | Idempotent job claim by several replicas sharing a key-value store: check-then-act race | An adversarial store lets a rival replica write just before the k-th store operation, for every k, so the race is reproduced **deterministically** on every run. Also checks idempotent retries and runs an 8-thread stress test. Rejects a local `Mutex` fix (works for one replica, not across replicas) and a fix that ignores the result of `put_if_absent`. |
| `t3-ttl-lru` | feature | Add TTL expiry to an LRU cache with an injected clock | Differential test against a simple model over long random sequences of `get`/`put`/`len` and clock moves. Any data structure passes (the alternative is a linear scan). Rejects off-by-one expiry, sliding expiry on `get`, and expired entries that still use capacity. |
| `t4-record-parser` | refactor | Replace three copy-pasted parsers with one tokenizer plus `FromStr`, without changing behaviour | Compares against a frozen copy of the original parsers on 20,000 generated lines, **including which error wins** when a line has several problems. Rejects an eager tokenizer that changes error precedence, a tokenizer that forgot to trim, and "wrappers only" (new API, but the duplication is still there; caught by a structural check). |
| `t5-interval-merge` | performance | Interval merging from O(n²) to O(n log n) | The verifier calls `merge` with a key type that **counts comparisons** and aborts past a budget of `8·n·⌈log₂n⌉ + 16·n`, so the main check does not depend on the machine. A second test only needs 200,000 intervals within 10 s in a debug build. Rejects a correct but still quadratic solution, a fast one that does not merge touching intervals, and a sweep that assumes sorted input. |

## Layout of a task pack

```text
tasks/<id>/
  task.toml          id, category, difficulty, summary, timeout_secs, flags
  STATEMENT.md       what the solver is told
  env/               starting crate the solver sees (Cargo.toml, src/, tests/visible.rs)
  hidden/*.rs        verifier tests, copied into tests/ only at check time
  reference/src/     reference solution
  alts/<name>/src/   other valid solutions (must pass)
  wrong/<name>/src/  wrong solutions (must fail)
```

## Reproduce

Requires a stable Rust toolchain. No network access is needed after the
toolchain is installed: no crate dependencies.

```sh
cargo test                                   # runner unit + integration tests
cargo clippy --all-targets -- -D warnings
cargo run --release -- list
cargo run --release -- verify --all --repeat 2   # full matrix, run twice
cargo run --release -- verify t2-replica-claim --verbose
cargo run --release -- export t3-ttl-lru /tmp/t3     # what a solver gets: env + statement, no verifier
cargo run --release -- submit t3-ttl-lru /tmp/t3     # check any candidate solution
```

For each variant the runner copies `env/` into a fresh temporary directory,
replaces `src/` with the variant's source, adds the hidden tests, and runs
`cargo test --offline` with its own target directory and a timeout. Files are
rewritten rather than copied so their timestamps are new and cargo never
reuses a stale build. Outcomes are classified as pass, test failure, compile
error or timeout; `--repeat N` fails a variant whose result changes between
runs.

## Verifier design rules used here

- **Behaviour, not shape.** Compare against an oracle or a frozen original
  over many seeded inputs, so any correct implementation passes.
- **No luck.** Fixed seeds; races reproduced by a scheduled adversary rather
  than by thread timing; performance measured by counted operations, with
  wall-clock limits only as a generous secondary check.
- **Prove the negative.** Every task ships wrong solutions that look
  plausible (hard-coded example, partial fix, subtle boundary error), and the
  runner checks that each is rejected.
- **Keep the verifier hidden.** `export` gives the solver only `env/` and the
  statement; the runner refuses a pack where a hidden test is also in `env/`.
- **Flag, don't ship.** A pack with `flags` set is reported as not shippable.

## Limits

- The structural check in `t4` (one `split`/`split_once` in `src/`) is a
  heuristic; the behavioural checks are the real gate.
- The threaded stress test in `t2` is probabilistic and is only a second
  signal; the adversarial-store test is the deterministic one.
- The tasks are written for this repository, modelled on patterns common in
  billing and backend services; they are not taken from a production codebase.

License: MIT.
