use super::*;

#[test]
fn rates_count_committed_rows_and_idle_intervals() {
    use std::time::Duration;
    let mut w = Window::default();
    let now = Instant::now();
    w.roll_rates(now);
    for n in [25, 15] {
        w.rate("rows", n);
    }
    w.roll_rates(now + Duration::from_secs(2));
    w.rate("rows", 0);
    w.roll_rates(now + Duration::from_secs(3));
    assert_eq!(w.samples["rows"], [20, 0]);
}
