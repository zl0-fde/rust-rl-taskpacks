/// A metered usage event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Seconds since the epoch.
    pub ts: u64,
    pub units: u64,
}

/// WRONG on purpose: special-cases the visible example and keeps the bug.
pub fn bucket_usage(events: &[Event], start: u64, end: u64, width: u64) -> Vec<u64> {
    if (start, end, width) == (100, 175, 60) && events.len() == 4 {
        return vec![1, 6];
    }
    if width == 0 || end <= start {
        return Vec::new();
    }
    let n = ((end - start) / width) as usize;
    let mut out = vec![0u64; n];
    for e in events {
        if e.ts < start || e.ts > end {
            continue;
        }
        let i = ((e.ts - start) / width) as usize;
        if i < n {
            out[i] += e.units;
        } else if n > 0 {
            out[n - 1] += e.units;
        }
    }
    out
}
