use super::*;

fn passable(town: &Town, p: Vec2) -> bool {
    !town.blocks.iter().any(|&(center, size, rotation)| {
        if center.y + size.y * 0.5 < 0.1 {
            return false;
        }
        let local = Vec2::from_angle(rotation).rotate(p - center.xz());
        local.abs().cmple(size.xz() * 0.5 + Vec2::splat(0.4)).all()
    })
}

#[test]
fn station_all_service_lanes_and_gates_fit_a_walking_capsule() {
    let town = layout();
    assert!(STATION.distance(ARRIVAL) < 2.2);
    for site in SITES {
        assert!(passable(&town, site.p), "inaccessible {}", site.name);
    }
    let check = |points: &[Vec2]| {
        for segment in points.windows(2) {
            let [a, b] = [segment[0], segment[1]];
            let steps = (a.distance(b) * 4.).ceil().max(1.) as usize;
            for i in 0..=steps {
                let p = a.lerp(b, i as f32 / steps as f32);
                assert!(passable(&town, p), "obstacle on {a} → {b} at {p}");
            }
        }
    };
    check(&[STATION, ARRIVAL, Vec2::ZERO]);
    check(&[vec2(-69., 0.), vec2(77., 0.)]);
    check(&[
        vec2(0., 57.),
        vec2(0., -46.),
        vec2(0., -52.6),
        vec2(2.3, -52.6),
    ]);
    check(&[super::super::SPAWN, vec2(-10.2, 49.), vec2(-10.2, 47.6)]);
    for (x, z) in [(-44.32, -4.63), (45.4, -3.9), (41.6, -3.55)] {
        check(&[vec2(x, 0.), vec2(x, z)]);
    }
    check(&[
        vec2(-37.2, -26.),
        vec2(-37.2, -21.),
        vec2(39., -21.),
        vec2(39., -39.2),
        vec2(37.3, -39.2),
    ]);
    check(&[
        vec2(-42., 40.7),
        vec2(-24., 40.7),
        vec2(-24., 24.),
        vec2(39., 24.),
        vec2(39., 41.3),
        vec2(48., 41.3),
    ]);
}

#[test]
fn canal_matches_the_map_and_leaves_only_three_crossings() {
    let town = layout();
    for z in -54..=60 {
        let p = vec2(28., z as f32 + 0.5);
        let edge = BRIDGES
            .iter()
            .any(|&(center, w)| ((center - p.y).abs() - w * 0.5).abs() < 0.4);
        if !edge {
            assert_ne!(water(p), passable(&town, p), "mismatch at {p}");
        }
    }
}
