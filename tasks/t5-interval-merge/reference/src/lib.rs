/// Merge half-open intervals `[start, end)`.
///
/// Empty intervals (`start >= end`) are dropped. Intervals that overlap or
/// touch (`[1, 3)` and `[3, 5)`) are merged. The result is sorted by start,
/// and consecutive results are separated by a gap.
///
/// O(n log n): sort by start, then one sweep that extends the current
/// interval while the next one starts at or before its end.
pub fn merge<T: Ord + Copy>(intervals: &[(T, T)]) -> Vec<(T, T)> {
    let mut v: Vec<(T, T)> = intervals.iter().copied().filter(|(a, b)| a < b).collect();
    v.sort_unstable_by(|x, y| x.0.cmp(&y.0));
    let mut out: Vec<(T, T)> = Vec::with_capacity(v.len());
    for (a, b) in v {
        match out.last_mut() {
            Some(last) if a <= last.1 => {
                if b > last.1 {
                    last.1 = b;
                }
            }
            _ => out.push((a, b)),
        }
    }
    out
}
