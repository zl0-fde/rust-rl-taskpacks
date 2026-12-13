use std::collections::BTreeMap;

/// Merge half-open intervals `[start, end)`.
///
/// Another valid O(n log n) solution: keep the widest end per start in a
/// BTreeMap (ordered by start), then sweep it in order.
pub fn merge<T: Ord + Copy>(intervals: &[(T, T)]) -> Vec<(T, T)> {
    let mut by_start: BTreeMap<T, T> = BTreeMap::new();
    for &(a, b) in intervals.iter().filter(|(a, b)| a < b) {
        by_start
            .entry(a)
            .and_modify(|end| *end = (*end).max(b))
            .or_insert(b);
    }
    let mut out: Vec<(T, T)> = Vec::new();
    for (a, b) in by_start {
        if let Some(last) = out.last_mut().filter(|last| a <= last.1) {
            last.1 = last.1.max(b);
        } else {
            out.push((a, b));
        }
    }
    out
}
