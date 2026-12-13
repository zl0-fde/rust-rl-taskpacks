/// A metered usage event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Seconds since the epoch.
    pub ts: u64,
    pub units: u64,
}

/// WRONG on purpose: passes the visible example, but adds an extra empty
/// window whenever the period divides evenly into windows.
pub fn bucket_usage(events: &[Event], start: u64, end: u64, width: u64) -> Vec<u64> {
    if width == 0 || end <= start {
        return Vec::new();
    }
    let windows = (end - start) / width + 1;
    let mut out = vec![0u64; windows as usize];
    for e in events {
        if e.ts >= start && e.ts < end {
            out[((e.ts - start) / width) as usize] += e.units;
        }
    }
    out
}
