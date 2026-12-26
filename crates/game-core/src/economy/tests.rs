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
