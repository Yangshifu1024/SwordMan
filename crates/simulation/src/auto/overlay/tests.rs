use super::*;

#[test]
fn elapsed_time_counts_simulation_ticks_and_net_gold_can_be_negative() {
    assert_eq!(duration(60 * 60 * 60 * 8 + 59), "08:00:00");
    assert_eq!(duration(60 * 60 * 60 * 110), "110:00:00");
    assert_eq!(net(3, 22), -19);
    assert_eq!(net(u64::MAX, 0), i128::from(u64::MAX));
}
