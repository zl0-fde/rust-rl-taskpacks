/// A metered usage event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Seconds since the epoch.
    pub ts: u64,
    pub units: u64,
}

/// Sum usage per `width`-second window over the period `[start, end)`.
pub fn bucket_usage(events: &[Event], start: u64, end: u64, width: u64) -> Vec<u64> {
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
            // Late events go into the last window.
            out[n - 1] += e.units;
        }
    }
    out
}
