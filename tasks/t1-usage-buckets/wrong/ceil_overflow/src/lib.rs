/// A metered usage event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Seconds since the epoch.
    pub ts: u64,
    pub units: u64,
}

/// WRONG on purpose: correct for ordinary timestamps, but the textbook
/// `(span + width - 1) / width` overflows when the period is near u64::MAX.
pub fn bucket_usage(events: &[Event], start: u64, end: u64, width: u64) -> Vec<u64> {
    if width == 0 || end <= start {
        return Vec::new();
    }
    let span = end - start;
    let windows = (span + width - 1) / width;
    let mut out = vec![0u64; windows as usize];
    for e in events {
        if e.ts >= start && e.ts < end {
            out[((e.ts - start) / width) as usize] += e.units;
        }
    }
    out
}
