# Usage totals per billing window

`bucket_usage` turns metered usage events into totals per fixed-width window.
Finance reports that the last window of a billing period is often missing, and
that usage recorded exactly at the period end is sometimes counted.

Fix `src/lib.rs` so that `bucket_usage` matches this contract:

- The period is the half-open range `[start, end)`.
- Windows are `[start, start + width)`, `[start + width, start + 2*width)`, ...
  The last window ends at `end` and may be shorter than `width`.
- The result has one entry per window, so its length is `ceil((end - start) / width)`.
- An event with timestamp `ts` counts in the window that contains `ts`.
  Events outside `[start, end)` are ignored. Units are summed.
- If `width == 0` or `end <= start`, return an empty vector.
- Timestamps can be any `u64`, including values close to `u64::MAX`. The
  function must not overflow or panic for any input that satisfies the rules
  above. You may assume the total units in a window fit in a `u64` and that
  the number of windows fits in memory.

Do not change the public signature or the `Event` type.

`tests/visible.rs` has a failing example. Hidden tests check the full contract
with many generated inputs.
