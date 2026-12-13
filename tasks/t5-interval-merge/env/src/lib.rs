/// Merge half-open intervals `[start, end)`.
///
/// Empty intervals (`start >= end`) are dropped. Intervals that overlap or
/// touch (`[1, 3)` and `[3, 5)`) are merged. The result is sorted by start,
/// and consecutive results are separated by a gap.
pub fn merge<T: Ord + Copy>(intervals: &[(T, T)]) -> Vec<(T, T)> {
    let mut out: Vec<(T, T)> = Vec::new();
    for &(a, b) in intervals {
        if a >= b {
            continue;
        }
        let (mut lo, mut hi) = (a, b);
        // Absorb every existing result that overlaps or touches [lo, hi).
        let mut i = 0;
        while i < out.len() {
            let (c, d) = out[i];
            if c <= hi && lo <= d {
                lo = lo.min(c);
                hi = hi.max(d);
                out.swap_remove(i);
            } else {
                i += 1;
            }
        }
        out.push((lo, hi));
    }
    out.sort();
    out
}
