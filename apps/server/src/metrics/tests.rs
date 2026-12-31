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

#[cfg(target_os = "linux")]
#[test]
fn host_cpu_excludes_stolen_time_and_skips_empty_samples() {
    let mut machine = Machine::default();
    machine.sample_cpu(500, 150, 250);
    machine.sample_cpu(0, 0, 0);
    machine.sample_cpu(200, 100, 0);
    assert_eq!(machine.samples.samples["主机 CPU %"], [20, 50]);
    assert_eq!(machine.samples.samples["宿主机抢占 CPU %"], [50, 0]);
}
