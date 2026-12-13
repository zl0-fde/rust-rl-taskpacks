# Make interval merging fast

`merge` in `src/lib.rs` is correct, but the nightly job that merges usage
reservations now takes hours: the function compares each new interval with
every result so far, which is quadratic when intervals rarely overlap.

Make `merge` run in `O(n log n)` comparisons without changing its results:

- Input: half-open intervals `[start, end)` of any `T: Ord + Copy`.
- Empty intervals (`start >= end`) are dropped.
- Intervals that overlap or touch (`[1, 3)` and `[3, 5)`) are merged.
- Output is sorted by start, and consecutive intervals have a gap between them.

Keep the signature `pub fn merge<T: Ord + Copy>(intervals: &[(T, T)]) -> Vec<(T, T)>`.
Only the standard library is available.

How it is checked: the hidden tests call `merge` with a key type that counts
every comparison, so the main performance check is a deterministic
comparison budget (a small constant times `n log2 n`), not a stopwatch. A
second test only requires 200,000 intervals to merge within a generous time
limit in a debug build. Results are compared against a simple oracle.
