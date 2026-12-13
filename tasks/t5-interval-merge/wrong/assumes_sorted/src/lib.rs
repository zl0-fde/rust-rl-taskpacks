/// WRONG on purpose: the linear sweep without the sort. Fast and right on
/// already-sorted input, wrong on anything else.
pub fn merge<T: Ord + Copy>(intervals: &[(T, T)]) -> Vec<(T, T)> {
    let mut out: Vec<(T, T)> = Vec::with_capacity(intervals.len());
    for &(a, b) in intervals.iter().filter(|(a, b)| a < b) {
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
