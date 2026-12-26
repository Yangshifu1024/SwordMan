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
    tracks.advance(0.);
    assert!((tracks.pose(&mob).0.x - 0.15).abs() < 1e-5);
    tracks.advance(0.5);
    assert_eq!(tracks.pose(&mob).0, mob.pos);
    mob.pos.x = 12.;
    tracks.push(std::slice::from_ref(&mob), 69, 1.15, true);
    assert_eq!(tracks.pose(&mob).0, mob.pos);
    tracks.push(&[], 72, 1.2, false);
    assert!(tracks.paths.is_empty());
}

#[test]
fn jitter_and_skipped_snapshots_do_not_rewind_or_exceed_the_catchup_rate() {
    for hz in [30, 60, 90, 120, 144] {
        let mut tracks = Tracks::default();
        let mut mob = Demon::new(0., 0., 100, 0);
        let mut prev = 0.;
        let mut packet = 0;
        for frame in 0..hz * 4 {
            let now = frame as f64 / hz as f64;
            let mut latest = None;
            while packet < 72 {
                let jitter = [0., 0.013, 0.045, 0., 0.085, 0.003][packet % 6];
                if packet as f64 * 0.05 + jitter > now {
                    break;
                }
                latest = Some(packet);
                packet += 1;
            }
            if let Some(id) = latest {
                mob.pos.x = id as f32 * 0.24;
                mob.stride = mob.pos.x;
                tracks.push(std::slice::from_ref(&mob), 100 + 3 * id as u64, now, true);
            }
            tracks.advance(1. / hz as f32);
            assert_eq!(tracks.pose(&mob).0, tracks.position(&mob));
            let x = tracks.position(&mob).x;
            assert!(x >= prev && x <= mob.pos.x + 1e-5, "hz={hz}, frame={frame}");
            assert!(x - prev <= 4.8 * 1.15 / hz as f32 + 1e-5);
            prev = x;
        }
        assert!((prev - mob.pos.x).abs() < 1e-5);
    }
}

#[test]
fn autoplay_is_visual_only_and_resets_on_loss_death_and_teleport() {
    let mut tracks = Tracks::default();
    let mut first = Hero::in_town(Vec2::ZERO);
    first.yaw = 3.1;
    tracks.push(&[], 120, 0., false);
    tracks.push_local(&first);
    let mut next = Hero::in_town(vec2(0.24, 0.));
    next.yaw = -3.1;
    next.stride = 0.24;
    let state = serde_json::to_vec(&next).unwrap();
    tracks.push(&[], 123, 0.05, true);
    tracks.push_local(&next);
    tracks.time = 121.5;
    tracks.advance(0.);
    tracks.show_local(&mut next);
    let visible = next.display_feet(1.);
    assert!((visible.x - first.feet(1.).x - 0.12).abs() < 0.001);
    assert!(next.display_yaw().abs() > 3.13 && next.running());
    assert!((next.stride_at(0.) - 0.12).abs() < 0.001);
    assert_eq!(serde_json::to_vec(&next).unwrap(), state);
    next.resume_prediction();
    assert_eq!(next.display_feet(1.), visible);
    next.decay_visual_offset(1.);
    assert_eq!(next.display_feet(1.), next.feet(1.));

    for (tick, continuous) in [(126, false), (160, true), (163, true)] {
        if tick == 163 {
            tracks.clear_local();
        }
        let mut hero = Hero::in_town(vec2(tick as f32 * 0.01, 0.));
        tracks.push(&[], tick, tick as f64 / 60., continuous);
        tracks.push_local(&hero);
        tracks.show_local(&mut hero);
        assert_eq!(hero.display_feet(0.), hero.feet(1.));
    }
}
