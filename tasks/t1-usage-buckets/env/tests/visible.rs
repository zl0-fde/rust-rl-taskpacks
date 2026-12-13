use usage_buckets::{bucket_usage, Event};

#[test]
fn partial_last_window_and_end_boundary() {
    let events = [
        Event { ts: 100, units: 1 },
        Event { ts: 165, units: 2 },
        Event { ts: 170, units: 4 },
        Event { ts: 175, units: 8 }, // exactly at `end`: not counted
    ];
    // Windows: [100,160) [160,175)
    assert_eq!(bucket_usage(&events, 100, 175, 60), vec![1, 6]);
}
