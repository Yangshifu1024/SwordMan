use super::*;

#[test]
fn chart_cache_clears_overlays_and_tracks_view_changes() {
    let mut cache = Refresh::default();
    for (scene, focus) in [
        (Scene::Town, Vec2::ZERO),
        (Scene::Town, Vec2::ZERO),
        (Scene::Town, Vec2::X),
        (Scene::Field(Region::Chama), Vec2::X),
    ] {
        let mut expected = vec![0; WIDTH * HEIGHT * 4];
        Map::new(&mut expected, scene, focus).ground();
        let mut map = cache.chart(scene, focus);
        assert_eq!(map.pixels, expected);
        map.player(Vec2::X);
    }
}

#[test]
fn leader_chart_hides_unexplored_dens_and_rounds_the_last_tick_up() {
    use crate::{
        save::Profile,
        waypoints::{Discovery, Travel},
    };
    let mut travel = Travel::for_tour();
    travel.restore(&Profile {
        discovery: Discovery::tour(),
        ..default()
    });
    let mut arenas = Arenas::default();
    for r in Region::ALL {
        let scene = Scene::Field(r);
        assert!(Territory::known(scene, &Travel::default(), &arenas).is_none());
        let (kind, level) = r.leader();
        for (ticks, state) in [(18000, "5:00"), (61, "0:02"), (1, "0:01"), (0, "存活")] {
            let waits = if ticks > 0 {
                crate::scene::LeaderWaits::from([(r, ticks)])
            } else {
                default()
            };
            arenas.restore_leaders(&waits);
            let label = Territory::known(scene, &travel, &arenas).unwrap().label();
            assert!(label.contains(kind.name()) && label.contains(&format!("Lv.{level}")));
            assert!(label.ends_with(state));
        }
    }
}

#[test]
fn bearing_is_north_up_at_the_edge_and_at_full_range() {
    let mut data = vec![];
    let chart = Map::new(&mut data, Scene::Town, town::SPAWN);
    assert_eq!(chart.point(town::SPAWN), CENTER);
    let west = chart.bearing(Region::Pine.gate());
    assert!(west.x < CENTER.x && west.y < CENTER.y);
    assert!(west.y >= 8.);
    let delta = Region::Pine.gate() - town::SPAWN;
    assert!((west - CENTER).normalize().dot(delta.normalize()) > 0.9999);
    assert_eq!(
        chart.bearing(Npc::Inn.position()),
        chart.point(Npc::Inn.position())
    );
    assert!(chart.bearing(Region::Chama.gate()).y > CENTER.y);
}

#[test]
fn northern_gates_follow_the_paved_axes_without_the_qingmo_river() {
    let city = Scene::Beiming;
    let packed = surface(city, Vec2::ZERO);
    for gate in city.gates() {
        assert_eq!(surface(city, gate.gate()), packed);
    }
    for p in [
        vec2(-55., -15.),
        vec2(26., 12.),
        vec2(12., -40.),
        vec2(16., 41.),
    ] {
        assert_eq!(surface(city, p), packed);
    }
    for p in [vec2(31., 12.), vec2(69., 45.), vec2(39., 12.)] {
        assert_ne!(surface(city, p), WATER);
        assert_ne!(surface(city, p), packed);
    }
}

#[test]
fn crossings_and_ferry_banks_remain_visible() {
    for y in [-21., 0., 24.] {
        assert_eq!(surface(Scene::Town, vec2(28., y)), ROAD);
    }
    assert_eq!(surface(Scene::Town, vec2(28., 12.)), WATER);
    let chama = Scene::Field(Region::Chama);
    assert_eq!(surface(chama, vec2(-25., 150.)), ROAD);
    assert_eq!(surface(chama, vec2(65., 150.)), ROAD);
    assert_eq!(surface(chama, vec2(0., 150.)), WATER);
    let pier = Scene::Field(Region::Reed);
    assert_ne!(surface(pier, residents::FERRY), WATER);
    assert_eq!(surface(pier, residents::FERRY + Vec2::X * 6.), WATER);
}

#[test]
fn reed_channel_pixels_match_collisions_even_under_road_caps() {
    let scene = Scene::Field(Region::Reed);
    let mut data = vec![0; WIDTH * HEIGHT * 4];
    let mut chart = Map::new(&mut data, scene, vec2(-6., 104.));
    // A deliberately overlong road tests the water mask independently
    // from the generated chart routes. Do not paint live icons over it.
    for x in 0..WIDTH {
        let point = chart.focus + vec2(x as f32 - CENTER.x, 0.) / chart.scale;
        chart.put(x as i32, CENTER.y as i32, surface(scene, point));
    }
    chart.road(vec2(-43., 104.), vec2(31., 104.), 7., ROAD);
    for x in [-40, -31, -20, 0, 19, 28] {
        let point = vec2(x as f32, 104.);
        let open = matches!(x, -31 | 19);
        assert_eq!(Region::Reed.walkable(point), open);
        assert_eq!(surface(scene, point), if open { ROAD } else { WATER });
        let p = chart.point(point).as_uvec2();
        let pixel = (p.y as usize * WIDTH + p.x as usize) * 4;
        let expected = if open { ROAD } else { WATER };
        assert_eq!(
            &chart.pixels[pixel..pixel + 4],
            &((expected << 8) | 255).to_be_bytes()
        );
    }
}

fn has_color(pixels: &[u8], color: u32) -> bool {
    pixels
        .as_chunks::<4>()
        .0
        .contains(&((color << 8) | 255).to_be_bytes())
}

#[test]
fn ridge_landmarks_share_atlas_coordinates_and_yield_to_quest_guidance() {
    let scene = Scene::Field(Region::Pine);
    let arena = Arena::default();
    let (name, at) = crate::terrain::stops(Region::Pine)[1];
    let focus = at + vec2(7., 0.);
    let note = annotation(scene, focus, None, None, &arena);
    assert!(note.contains(name) && note.contains("20 米内敌人 0"));
    for (mark, destination) in [(Some(Region::Reed), None), (None, Some(Npc::Ink))] {
        let note = annotation(scene, focus, mark, destination, &arena);
        assert!(note.contains("回青墨镇"));
    }
    let mut data = vec![0; WIDTH * HEIGHT * 4];
    let mut chart = Map::new(&mut data, scene, focus);
    chart.ground();
    chart.markers(&arena, Vec2::Y, None, None, false);
    let point = chart.point(at).as_uvec2();
    let pixel = (point.y as usize * WIDTH + point.x as usize + 4) * 4;
    assert_eq!(
        &data[pixel..pixel + 4],
        &((LANDMARK << 8) | 255).to_be_bytes()
    );
    assert!(!has_color(&data, DECK));
    let mut bridge = Map::new(&mut data, scene, vec2(56., 112.));
    bridge.ground();
    bridge.markers(&arena, Vec2::Y, None, None, false);
    assert!(has_color(&data, DECK));
}

#[test]
fn map_redraw_drops_old_battle_and_delivery_markers() {
    let mut data = vec![0; WIDTH * HEIGHT * 4];
    let mut arena = Arena::battle();
    for mob in &mut arena.mobs {
        if mob.elite() {
            mob.hp = 0;
        }
    }
    let mut court = Map::new(&mut data, Scene::Court(1), Vec2::ZERO);
    court.ground();
    court.markers(&arena, Vec2::X, None, None, false);
    assert!(has_color(&data, 0xff7760));
    assert!(!has_color(&data, 0xff4a54));
    let mut town = Map::new(&mut data, Scene::Town, town::SPAWN);
    town.ground();
    town.markers(&Arena::default(), -Vec2::Y, None, Some(Npc::Ink), false);
    assert!(!has_color(&data, 0xff7760));
    assert!(has_color(&data, DONE));
    let mut field = Map::new(&mut data, Scene::Field(Region::Chama), vec2(0., 30.));
    field.ground();
    field.markers(&Arena::default(), Vec2::Y, None, None, false);
    assert!(!has_color(&data, DONE));
    assert!(has_color(&data, BRASS));
}

#[test]
fn teammates_draw_dots_inside_and_arrows_at_the_rim() {
    let mut data = vec![0; WIDTH * HEIGHT * 4];
    let focus = vec2(0., 30.);
    let mut inside = Map::new(&mut data, Scene::Field(Region::Chama), focus);
    inside.ground();
    inside.teammates(&[(focus + vec2(6., 0.), false)]);
    assert!(has_color(&data, TEAM));
    assert!(has_color(&data, TEAM_CORE));
    assert!(!has_color(&data, BRASS));

    let mut leader_in = Map::new(&mut data, Scene::Field(Region::Chama), focus);
    leader_in.ground();
    leader_in.teammates(&[(focus + vec2(6., 0.), true)]);
    assert!(has_color(&data, TEAM));
    assert!(has_color(&data, BRASS));

    let mut off = Map::new(&mut data, Scene::Field(Region::Chama), focus);
    off.ground();
    off.teammates(&[(focus + vec2(0., -100.), false)]);
    assert!(has_color(&data, TEAM));
    // North off-chart arrow should paint near top center rim, not bottom.
    let top_row_has_team = (0..18).any(|y| {
        (WIDTH / 2 - 12..WIDTH / 2 + 12).any(|x| {
            let i = (y * WIDTH + x) * 4;
            data[i..i + 4] == ((TEAM << 8) | 255).to_be_bytes()
        })
    });
    assert!(top_row_has_team);
}
