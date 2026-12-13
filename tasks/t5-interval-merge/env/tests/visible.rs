use interval_merge::merge;

#[test]
fn example() {
    let got = merge(&[(5, 8), (1, 3), (3, 4), (9, 9), (7, 10), (12, 13)]);
    assert_eq!(got, vec![(1, 4), (5, 10), (12, 13)]);
}
