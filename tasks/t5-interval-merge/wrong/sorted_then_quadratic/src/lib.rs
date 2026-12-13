/// WRONG on purpose: correct results, but after sorting it still checks each
/// interval against every earlier result, so it stays O(n^2).
pub fn merge<T: Ord + Copy>(intervals: &[(T, T)]) -> Vec<(T, T)> {
    let mut v: Vec<(T, T)> = intervals.iter().copied().filter(|(a, b)| a < b).collect();
    v.sort_unstable_by(|x, y| x.0.cmp(&y.0));
    let mut out: Vec<(T, T)> = Vec::new();
    for (a, b) in v {
        match out.iter().position(|&(c, d)| c <= b && a <= d) {
            Some(i) => out[i].1 = out[i].1.max(b),
            None => out.push((a, b)),
        }
    }
    out
}
