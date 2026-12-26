use super::*;

#[test]
fn smooth_between_packets_and_stop_on_loss_or_transition() {
    let mut tracks = Tracks::default();
    let mut mob = Demon::new(0., 0., 100, 0);
    for tick in [60, 63, 66] {
        mob.pos.x = (tick - 60) as f32 * 0.1;
        mob.stride = mob.pos.x;
        tracks.push(std::slice::from_ref(&mob), tick, tick as f64 / 60., true);
        tracks.advance(0.05);
    }
    tracks.time = 61.5;
    assert!((tracks.pose(&mob).0.x - 0.15).abs() < 1e-5);
    tracks.advance(0.5);
    assert!(tracks.pose(&mob).0.x <= 0.901);
    mob.pos.x = 12.;
    tracks.push(std::slice::from_ref(&mob), 69, 1.15, true);
    assert_eq!(tracks.pose(&mob).0, mob.pos);
    tracks.push(&[], 72, 1.2, false);
    assert!(tracks.paths.is_empty());
}
