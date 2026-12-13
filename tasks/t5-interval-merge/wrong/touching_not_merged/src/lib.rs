/// WRONG on purpose: fast, but `[1, 3)` and `[3, 5)` stay separate because
/// the sweep uses `<` where the contract needs `<=`.
pub fn merge<T: Ord + Copy>(intervals: &[(T, T)]) -> Vec<(T, T)> {
    let mut v: Vec<(T, T)> = intervals.iter().copied().filter(|(a, b)| a < b).collect();
    v.sort_unstable_by(|x, y| x.0.cmp(&y.0));
    let mut out: Vec<(T, T)> = Vec::with_capacity(v.len());
    for (a, b) in v {
        match out.last_mut() {
            Some(last) if a < last.1 => {
                if b > last.1 {
                    last.1 = b;
                }
            }
            _ => out.push((a, b)),
        }
    }
    out
}
