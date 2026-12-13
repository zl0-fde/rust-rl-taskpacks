/// A metered usage event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Seconds since the epoch.
    pub ts: u64,
    pub units: u64,
}

/// Another valid fix: work with offsets from `start` and let `checked_sub`
/// drop early events; window count via `div_ceil`.
pub fn bucket_usage(events: &[Event], start: u64, end: u64, width: u64) -> Vec<u64> {
    let Some(span) = end.checked_sub(start).filter(|s| *s > 0 && width > 0) else {
        return Vec::new();
    };
    let windows = span.div_ceil(width);
    events
        .iter()
        .filter_map(|e| e.ts.checked_sub(start).filter(|off| *off < span).map(|off| (off / width, e.units)))
        .fold(vec![0u64; windows as usize], |mut acc, (i, units)| {
            acc[i as usize] += units;
            acc
        })
}
