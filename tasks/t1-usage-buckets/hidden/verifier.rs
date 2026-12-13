//! Hidden verifier for t1-usage-buckets.
//!
//! Strategy: compare against a deliberately naive oracle (walk window by
//! window, 128-bit arithmetic) on thousands of generated inputs from a fixed
//! seed, plus hand-picked edge cases. Any implementation that meets the
//! contract passes; special-casing the visible example cannot.

use usage_buckets::{bucket_usage, Event};

/// xorshift64*: tiny, deterministic, no dependencies.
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

/// Window-by-window oracle. Slow on purpose, but obviously right.
fn oracle(events: &[Event], start: u64, end: u64, width: u64) -> Vec<u64> {
    if width == 0 || end <= start {
        return Vec::new();
    }
    let (start, end, width) = (start as u128, end as u128, width as u128);
    let mut out = Vec::new();
    let mut lo = start;
    while lo < end {
        let hi = (lo + width).min(end);
        let sum = events
            .iter()
            .filter(|e| (e.ts as u128) >= lo && (e.ts as u128) < hi)
            .map(|e| e.units)
            .sum();
        out.push(sum);
        lo = hi;
    }
    out
}

fn check(events: &[Event], start: u64, end: u64, width: u64) {
    let want = oracle(events, start, end, width);
    let got = bucket_usage(events, start, end, width);
    assert_eq!(got, want, "start={start} end={end} width={width} events={events:?}");
}

fn ev(ts: u64, units: u64) -> Event {
    Event { ts, units }
}

#[test]
fn degenerate_periods() {
    check(&[ev(5, 1)], 10, 10, 5);
    check(&[ev(5, 1)], 10, 3, 5);
    check(&[ev(5, 1)], 0, 10, 0);
    check(&[], 0, 10, 3);
}

#[test]
fn boundaries() {
    let events = [ev(0, 1), ev(9, 2), ev(10, 4), ev(19, 8), ev(20, 16), ev(29, 32), ev(30, 64)];
    check(&events, 0, 30, 10); // divides evenly: exactly 3 windows
    check(&events, 0, 29, 10); // partial last window
    check(&events, 0, 31, 10); // one-second last window
    check(&events, 10, 30, 30); // one window shorter than width
    check(&events, 0, 30, 1);
}

#[test]
fn near_u64_max() {
    let m = u64::MAX;
    let events = [ev(m - 1, 1), ev(m, 2), ev(m - 10, 4), ev(0, 8)];
    check(&events, m - 10, m, 3);
    check(&events, m - 10, m, m);
    check(&events, 0, m, m / 2 + 1);
    check(&events, 0, m, m);
    check(&events, 1, m, m - 3);
}

#[test]
fn generated_small_domain() {
    let mut rng = Rng(0x5EED_0001);
    for _ in 0..3000 {
        let start = rng.below(1000);
        let end = start + rng.below(400);
        let width = 1 + rng.below(60);
        let n = rng.below(30) as usize;
        let events: Vec<Event> = (0..n)
            .map(|_| ev(start.saturating_sub(50) + rng.below(end - start + 100), rng.below(1000)))
            .collect();
        check(&events, start, end, width);
    }
}

#[test]
fn generated_large_values() {
    let mut rng = Rng(0x5EED_0002);
    for _ in 0..2000 {
        // Large timestamps with a window count small enough for the oracle.
        let start = u64::MAX - rng.below(1 << 40);
        let span = rng.below(u64::MAX - start + 1);
        let end = start + span;
        let width = (span / (1 + rng.below(40))).max(1);
        let events: Vec<Event> = (0..rng.below(10))
            .map(|_| ev(start + rng.below(span.max(1)), rng.below(100)))
            .collect();
        check(&events, start, end, width);
    }
}
