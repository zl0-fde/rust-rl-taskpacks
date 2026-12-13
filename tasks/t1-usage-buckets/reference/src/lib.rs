/// A metered usage event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Seconds since the epoch.
    pub ts: u64,
    pub units: u64,
}

/// Sum usage per `width`-second window over the period `[start, end)`.
///
/// The last window may be shorter than `width`. Events outside the period
/// are ignored.
pub fn bucket_usage(events: &[Event], start: u64, end: u64, width: u64) -> Vec<u64> {
    if width == 0 || end <= start {
        return Vec::new();
    }
    let span = end - start;
    // ceil(span / width) without computing span + width - 1, which can overflow.
    let windows = span / width + u64::from(span % width != 0);
    let mut out = vec![0u64; windows as usize];
    for e in events {
        // Half-open period: `end` itself is outside.
        if e.ts >= start && e.ts < end {
            out[((e.ts - start) / width) as usize] += e.units;
        }
    }
    out
}
