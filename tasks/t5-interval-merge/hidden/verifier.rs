//! Hidden verifier for t5-interval-merge.
//!
//! Performance is checked deterministically: `Counted` is a key type whose
//! comparisons are counted, so the budget does not depend on the machine.
//! The counter also aborts a run as soon as it exceeds the budget, so a
//! quadratic solution fails fast instead of timing out. A wall-clock test
//! with a generous limit is kept only as a second signal.

use std::cell::Cell;
use std::cmp::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use interval_merge::merge;

thread_local! {
    static COMPARISONS: Cell<u64> = const { Cell::new(0) };
    static LIMIT: Cell<u64> = const { Cell::new(u64::MAX) };
}

#[derive(Clone, Copy, Debug)]
struct Counted(u32);

fn bump() {
    COMPARISONS.with(|c| {
        let n = c.get() + 1;
        c.set(n);
        if n > LIMIT.with(Cell::get) {
            panic!("comparison budget of {} exceeded", LIMIT.with(Cell::get));
        }
    });
}

impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
        bump();
        self.0 == other.0
    }
}
impl Eq for Counted {}
impl PartialOrd for Counted {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Counted {
    fn cmp(&self, other: &Self) -> Ordering {
        bump();
        self.0.cmp(&other.0)
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Coverage oracle for small domains: mark every covered point, then read
/// back the maximal runs. Touching intervals form one run by construction.
fn oracle(intervals: &[(u32, u32)], domain: usize) -> Vec<(u32, u32)> {
    let mut covered = vec![false; domain + 1];
    for &(a, b) in intervals {
        for x in a..b {
            covered[x as usize] = true;
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < covered.len() {
        if covered[i] {
            let start = i;
            while i < covered.len() && covered[i] {
                i += 1;
            }
            out.push((start as u32, i as u32));
        } else {
            i += 1;
        }
    }
    out
}

#[test]
fn matches_oracle_on_random_inputs() {
    let mut rng = Rng(0x1D7E_0005);
    for _ in 0..3000 {
        let domain = 1 + rng.below(80) as usize;
        let n = rng.below(25) as usize;
        let intervals: Vec<(u32, u32)> = (0..n)
            .map(|_| (rng.below(domain as u64) as u32, rng.below(domain as u64 + 1) as u32))
            .collect();
        assert_eq!(merge(&intervals), oracle(&intervals, domain), "input {intervals:?}");
    }
}

#[test]
fn edge_cases() {
    assert_eq!(merge::<u32>(&[]), vec![]);
    assert_eq!(merge(&[(3u32, 3), (5, 2)]), vec![]);
    assert_eq!(merge(&[(1u32, 3), (3, 5)]), vec![(1, 5)]);
    assert_eq!(merge(&[(1u32, 10), (2, 3), (4, 5)]), vec![(1, 10)]);
    assert_eq!(merge(&[(0u32, 1), (2, 3)]), vec![(0, 1), (2, 3)]);
    assert_eq!(merge(&[(i64::MIN, 0), (0, i64::MAX)]), vec![(i64::MIN, i64::MAX)]);
}

fn log2_ceil(n: u64) -> u64 {
    64 - (n.max(2) - 1).leading_zeros() as u64
}

/// Run `merge` on `n` counted intervals under a budget of
/// `8 * n * ceil(log2 n) + 16 * n` comparisons.
fn within_budget(intervals: Vec<(Counted, Counted)>) -> u64 {
    let n = intervals.len() as u64;
    let budget = 8 * n * log2_ceil(n) + 16 * n;
    COMPARISONS.with(|c| c.set(0));
    LIMIT.with(|l| l.set(budget));
    let out = merge(&intervals);
    LIMIT.with(|l| l.set(u64::MAX));
    let used = COMPARISONS.with(Cell::get);
    assert!(!out.is_empty());
    println!("n={n}: {used} comparisons, budget {budget}");
    used
}

#[test]
fn comparison_budget_sparse() {
    // Mostly disjoint intervals: the worst case for the quadratic version.
    let mut rng = Rng(0xB0D6_E7);
    let n = 4096u32;
    let intervals: Vec<(Counted, Counted)> = (0..n)
        .map(|i| {
            let start = i * 10 + rng.below(3) as u32;
            (Counted(start), Counted(start + 1 + rng.below(5) as u32))
        })
        .collect();
    let mut shuffled = intervals;
    for i in (1..shuffled.len()).rev() {
        shuffled.swap(i, rng.below(i as u64 + 1) as usize);
    }
    within_budget(shuffled);
}

#[test]
fn comparison_budget_dense() {
    let mut rng = Rng(0xDE45E);
    let intervals: Vec<(Counted, Counted)> = (0..4096)
        .map(|_| {
            let a = rng.below(100_000) as u32;
            (Counted(a), Counted(a + 1 + rng.below(50) as u32))
        })
        .collect();
    within_budget(intervals);
}

#[test]
fn large_input_finishes_in_time() {
    // Generous on purpose (debug build, slow CI machines): the O(n log n)
    // reference needs well under a second here; the quadratic one needs hours.
    let mut rng = Rng(0x7135);
    let intervals: Vec<(u64, u64)> = (0..200_000u64)
        .map(|i| {
            let a = i * 7 + rng.below(5);
            (a, a + 1 + rng.below(4))
        })
        .rev()
        .collect();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(merge(&intervals).len());
    });
    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(len) => assert!(len > 0),
        Err(_) => panic!("200,000 intervals took longer than 10 s"),
    }
}
