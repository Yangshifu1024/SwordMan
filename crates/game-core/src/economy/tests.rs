use super::*;

#[test]
fn sliding_window() {
    let mut q = Quota::default();
    for t in 100000..121600 {
        assert!(q.reserve(t))
    }
    for t in 136000..157600 {
        assert!(q.reserve(t))
    }
    assert!(!q.reserve(157600));
    assert_eq!(q.remaining(186400), 0);
    assert_eq!(q.remaining(188200), 1800);
    assert!(q.reserve(188200));
    assert!(!q.reserve(188200));
}

#[test]
fn pruning_only_discards_fully_expired_usage() {
    let mut q = Quota::default();
    for t in [100, 101, 110, 111, 113] {
        assert!(q.reserve(t));
    }
    let now = 86400 + 111;
    let before = q.remaining(now);
    assert!(q.retain_recent(now));
    assert_eq!(q.remaining(now), before);
    assert_eq!(q.0.len(), 2);
    assert!(!q.retain_recent(86400 + 114));
    assert_eq!(q.remaining(86400 + 114), 43200);
}
