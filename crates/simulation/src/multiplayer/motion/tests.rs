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
fn fatal_hit_during_launch_keeps_the_visible_fall_on_the_same_timeline() {
    let mut tracks = Tracks::default();
    let mut mob = Demon::new(0., 0., 100, 0);
    mob.grounded = false;
    // At 120 Hz the screen is still showing the launch when the server
    // confirms the kill. The visible corpse must not jump to the final height.
    for (tick, height) in [(60, 0.54), (63, 0.94)] {
        mob.pos.y = height;
        tracks.push(std::slice::from_ref(&mob), tick, tick as f64 / 60., true);
    }
    tracks.time = 60.;
    tracks.advance(0.);
    let before = tracks.position(&mob);
    mob.hp = 0;
    mob.fallen = 20;
    mob.pos.y = 1.15;
    tracks.push(std::slice::from_ref(&mob), 66, 1.1, true);
    tracks.advance(1. / 120.);
    let (visible, _, walk) = tracks.pose(&mob);
    assert!(visible.y > before.y && visible.y - before.y < 0.08);
    assert_eq!(visible, tracks.position(&mob));
    assert_eq!(walk, 0.);
    tracks.advance(0.2);
    assert_eq!(tracks.position(&mob), mob.pos);

    mob.fallen = 0;
    tracks.push(std::slice::from_ref(&mob), 87, 1.45, true);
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

fn rain_hero(
    x: f32,
    tick: u64,
    action: Option<(u8, u8, u8, u8)>,
    flight: Option<(u64, Vec3, u8, bool)>,
) -> Hero {
    let mut hero = Hero::in_town(vec2(x, 0.));
    hero.combat.tick = tick;
    let rain: crate::rain::Rain = serde_json::from_value(serde_json::json!({
        "action": action.map(|(slot, index, age, duration)| serde_json::json!({
            "slot": slot,
            "age": age,
            "duration": duration,
            "index": index,
            "air": false,
            "dir": [1.0, 0.0],
            "distance": 0.0,
            "reach": 2.6,
            "tier": 0
        })),
        "flight": flight.map(|(start, pos, age, extended)| serde_json::json!({
            "start": start,
            "pos": [pos.x, pos.y, pos.z],
            "age": age,
            "extended": extended,
            "radius": 2.6,
            "target": [pos.x, pos.y, pos.z],
            "tier": 0,
            "air": false
        })),
        "guard": 0,
        "recast": 0,
        "haste": 0,
        "held": false,
        "request": null,
        "air_hits": 0,
        "mist": null
    }))
    .unwrap();
    hero.combat.rain = Some(Box::new(rain));
    hero
}

#[test]
fn umbrella_return_and_action_interpolate_smoothly_across_jitter() {
    for hz in [30, 60, 90, 120, 144] {
        let mut tracks = Tracks::default();
        let hand_y = crate::movement::HALF_HEIGHT;
        let base_origin = Hero::in_town(Vec2::ZERO).feet(1.);
        let max_step = 0.4 * 1.15 * (60. / hz as f32) + 0.05;
        let mut sim_pos = base_origin + vec3(4.8, hand_y, 0.);
        let mut prev_pos: Option<Vec3> = None;
        let mut prev_returning = false;
        let mut prev_action_age: Option<f32> = None;
        let mut returning_frames = 0usize;
        let mut packet_idx = 0usize;
        let total_frames = hz * 3;
        for frame in 0..total_frames {
            let now = frame as f64 / hz as f64;
            while packet_idx <= 44 {
                let tick_offset = packet_idx as u64 * 3;
                let jitter = [0.033, 0.1, 0.033, 0.05][packet_idx % 4];
                if tick_offset as f64 / 60. + jitter > now {
                    break;
                }
                let server_tick = 100 + tick_offset;
                let hero_x = (packet_idx.min(35) as f32) * 0.04;
                let flight_age = 88u8.saturating_add(tick_offset.min(160) as u8);
                let hand = Hero::in_town(vec2(hero_x, 0.)).feet(1.) + Vec3::Y * hand_y;
                let flight = if flight_age < 94 {
                    Some((10, sim_pos, flight_age, false))
                } else {
                    let steps = (flight_age - 94).min(3) as f32;
                    sim_pos = sim_pos.move_towards(hand, 0.4 * steps.max(0.));
                    (sim_pos.distance(hand) >= 0.001).then_some((10, sim_pos, flight_age, false))
                };
                let action = (tick_offset <= 12).then_some((0, 0, tick_offset as u8, 13));
                let mut hero = rain_hero(hero_x, 200 + tick_offset, action, flight);
                let saved = serde_json::to_vec(&hero).unwrap();
                tracks.push(&[], server_tick, now, packet_idx > 0);
                tracks.push_local(&hero);
                tracks.show_local(&mut hero);
                assert_eq!(serde_json::to_vec(&hero).unwrap(), saved);
                packet_idx += 1;
            }
            if packet_idx == 0 {
                continue;
            }
            tracks.advance(1. / hz as f32);
            let mut probe = Hero::in_town(Vec2::ZERO);
            tracks.show_local(&mut probe);
            let rain = probe.display_rain().unwrap();
            if let Some(a) = rain.action
                && a.slot == 0
                && a.index == 0
            {
                if let Some(pa) = prev_action_age {
                    assert!(a.age + 1e-4 >= pa, "hz={hz} action age rewound {pa} -> {}", a.age);
                }
                prev_action_age = Some(a.age);
            }
            let cur_hand = probe.display_feet(1.) + Vec3::Y * hand_y;
            match rain.flight {
                Some(f) => {
                    if let Some(prev) = prev_pos
                        && prev_returning
                    {
                        let d = f.pos.distance(prev);
                        assert!(
                            d <= max_step,
                            "hz={hz} frame={frame} jump={d:.4} > {max_step:.4}"
                        );
                    }
                    if f.age >= f.returning() {
                        prev_returning = true;
                        returning_frames += 1;
                    }
                    prev_pos = Some(f.pos);
                }
                None => {
                    if prev_returning
                        && let Some(prev) = prev_pos.take()
                    {
                        let remain = prev.distance(cur_hand);
                        assert!(
                            remain <= max_step,
                            "hz={hz} frame={frame} vanish_gap={remain:.4} > {max_step:.4}"
                        );
                    }
                    prev_pos = None;
                }
            }
        }
        assert!(returning_frames > 0, "hz={hz} saw no returning frames");
    }
}

#[test]
fn bow_draw_interpolates_smoothly_in_autoplay() {
    let make_bow = |tick: u64, dir: Vec3, full: bool, fired: bool| {
        let mut h = Hero::in_town(Vec2::ZERO);
        h.combat.tick = tick;
        let bow: crate::archery::Bow = serde_json::from_value(serde_json::json!({
            "draw": {
                "kind": "Pierce",
                "start": 100,
                "tier": 0,
                "segment": 0,
                "fired": fired,
                "at": 36,
                "full": full,
                "critical": false,
                "range": 10.0,
                "far": 10.0
            },
            "target": null,
            "direction": [dir.x, dir.y, dir.z],
            "mark": [0.0, 0.0, 0.0],
            "last_shot": if fired { 136 } else { 0 },
            "memory": 0,
            "pending": [0, 0, 0],
            "held": false,
            "release": false,
            "locked": false,
            "air_shots": 0,
            "air_retreat": false
        }))
        .unwrap();
        h.combat.bow = Some(Box::new(bow));
        h
    };
    let mut tracks = Tracks::default();
    let a = make_bow(134, Vec3::X, false, false);
    let mut b = make_bow(137, vec3(0.8, 0.6, 0.).normalize(), true, true);
    let saved = serde_json::to_vec(&b).unwrap();
    tracks.push(&[], 200, 0., false);
    tracks.push_local(&a);
    tracks.push(&[], 203, 0.05, true);
    tracks.push_local(&b);

    tracks.time = 201.;
    tracks.advance(0.);
    tracks.show_local(&mut b);
    let mid_before = b.display_bow().unwrap();
    let draw_before = mid_before.draw.unwrap();
    assert!((b.display_tick() - 135.).abs() < 1e-4);
    assert!(!draw_before.full && !draw_before.fired);
    assert!(mid_before.direction.y > 0.1 && mid_before.direction.y < 0.5);

    tracks.time = 202.2;
    tracks.advance(0.);
    tracks.show_local(&mut b);
    let mid_after = b.display_bow().unwrap();
    let draw_after = mid_after.draw.unwrap();
    assert!(b.display_tick() > 136.);
    assert!(draw_after.full && draw_after.fired);
    assert_eq!(mid_after.last_shot, 136);
    assert_eq!(serde_json::to_vec(&b).unwrap(), saved);
}
