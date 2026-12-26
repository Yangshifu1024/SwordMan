use super::*;

impl Paint {
    pub(super) fn expanded(&self) -> impl Iterator<Item = (Vec3, Tint)> + '_ {
        assert_eq!(self.positions.len(), self.colors.len());
        assert_eq!(self.indices.len() % 3, 0);
        self.indices
            .iter()
            .map(move |&i| (self.positions[i as usize], self.colors[i as usize]))
    }
}

#[test]
fn filled_and_hollow_warnings_keep_every_non_degenerate_triangle_and_tint() {
    let mut mesh = batch_mesh();
    let p = vec3(-1.3, 0.04, 334.);
    for (dir, degrees, outer, inner) in [
        (Vec2::X, 360_f32, 0.4, 0.),
        (Vec2::from_angle(1.37), 114., 1.62, 0.),
        (Vec2::from_angle(-0.69), 151., 2.93, 2.75),
        (Vec2::Y, 360., 4.6, 1.04),
        (Vec2::X, 360., 1.04, 0.99),
    ] {
        let mut batch = Paint::default();
        // An earlier primitive forces a nonzero base for every arc.
        let prefix = [Vec3::X, Vec3::Y, Vec3::Z];
        batch.tri(prefix, CYAN);
        batch.arc(p, dir, degrees, outer, inner, RED);
        let steps = (degrees / 6.).ceil() as usize;
        let axis = |i: usize| {
            flat(
                Vec2::from_angle((i as f32 / steps as f32 - 0.5) * degrees.to_radians())
                    .rotate(dir),
            )
        };
        // Expand the old triangle list independently of the new helpers.
        let mut reference = prefix.map(|q| (q, CYAN)).to_vec();
        for i in 0..steps {
            let (a, b) = (axis(i), axis(i + 1));
            if inner == 0. {
                reference.extend([p, p + a * outer, p + b * outer].map(|q| (q, RED)));
            } else {
                let (x, y, z, w) = (p + a * inner, p + a * outer, p + b * outer, p + b * inner);
                reference.extend([x, y, z, x, z, w].map(|q| (q, RED)));
            }
        }
        assert_eq!(batch.expanded().collect::<Vec<_>>(), reference);
        let vertices = if inner == 0. {
            steps + 2
        } else {
            2 * (steps + 1)
        };
        assert_eq!(batch.positions.len(), prefix.len() + vertices);
        assert!(!batch.matches(&mesh));
        batch.upload(&mut mesh);
        assert!(batch.matches(&mesh));
        assert_eq!(
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().len(),
            batch.positions.len()
        );
        batch.colors[0] = RED;
        assert!(!batch.matches(&mesh));
    }
}

#[test]
fn indexed_batch_tracks_order_only_changes_growth_and_clear() {
    let mut mesh = batch_mesh();
    assert_eq!(mesh.primitive_topology(), PrimitiveTopology::TriangleList);
    assert_eq!(mesh.count_vertices(), 3);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 1, 2])));
    let mut paint = Paint::default();
    paint.quad([Vec3::ZERO, Vec3::X, Vec3::ONE, Vec3::Y], ORANGE);
    paint.upload(&mut mesh);
    assert!(paint.matches(&mesh));
    paint.indices.rotate_left(3);
    assert!(!paint.matches(&mesh));
    paint.upload(&mut mesh);
    assert!(paint.matches(&mesh));
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 2, 3, 0, 1, 2])));

    paint.clear();
    let discs = usize::from(u16::MAX) / 62 + 1;
    for i in 0..discs {
        paint.arc(Vec3::X * i as f32, Vec2::X, 360., 0.4, 0., RED);
    }
    paint.upload(&mut mesh);
    assert!(paint.matches(&mesh));
    assert_eq!(mesh.count_vertices(), discs * 62);
    let indices = mesh.indices().unwrap();
    assert_eq!(indices.len(), discs * 180);
    assert_eq!(indices.iter().max(), Some(discs * 62 - 1));

    paint.clear();
    paint.tri([Vec3::X, Vec3::Z, Vec3::Y], WHITE);
    paint.upload(&mut mesh);
    assert!(paint.matches(&mesh));
    assert_eq!(mesh.count_vertices(), 3);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 1, 2])));
}

#[test]
fn rain_vfx_draws_finite_geometry_for_all_states_and_tracks_display_feet() {
    let make = |action: Option<(u8, u8, f32)>,
                flight: Option<(f32, bool, Vec3)>,
                mist: bool,
                guard: u8,
                glide: bool| {
        let mut h = Hero::default();
        let rain: crate::rain::Rain = serde_json::from_value(serde_json::json!({
            "action": action.map(|(slot, index, age)| serde_json::json!({
                "slot": slot,
                "age": age.floor() as u8,
                "duration": match (slot, index) { (0, 2) => 18, (1, _) => 24, (2, _) => 22, _ => 13 },
                "index": index,
                "air": glide,
                "dir": [1.0, 0.0],
                "distance": 0.0,
                "reach": 2.6,
                "tier": 0
            })),
            "flight": flight.map(|(age, ext, pos)| serde_json::json!({
                "start": 10,
                "pos": [pos.x, pos.y, pos.z],
                "age": age.floor() as u8,
                "extended": ext,
                "radius": 2.6,
                "target": [pos.x, pos.y, pos.z],
                "tier": 0,
                "air": false
            })),
            "guard": guard,
            "recast": 0,
            "haste": 0,
            "held": false,
            "request": null,
            "air_hits": 0,
            "mist": mist.then(|| serde_json::json!([[2.0, 0.85, 0.0], 18]))
        }))
        .unwrap();
        h.combat.rain = Some(Box::new(rain));
        let mut c = h.display_combat();
        if let Some((_, _, age)) = action {
            c.rain.as_mut().unwrap().action.as_mut().unwrap().age = age;
        }
        if let Some((age, _, _)) = flight {
            c.rain.as_mut().unwrap().flight.as_mut().unwrap().age = age;
        }
        if glide {
            c.rain.as_mut().unwrap().glide = true;
        }
        h.show_autoplay(Vec3::ZERO, 0., 0., false, c);
        h
    };
    let progress = crate::progression::Progress {
        school: crate::character::School::Umbrella,
        level: 180,
        enhancement: 100,
        ..default()
    };
    let cases = [
        make(Some((0, 0, 5.5)), None, false, 0, false),
        make(Some((0, 1, 7.2)), None, false, 0, false),
        make(Some((0, 2, 11.4)), None, false, 0, false),
        make(
            Some((0, 2, 11.4)),
            Some((40., false, vec3(4., 0.9, 0.))),
            false,
            0,
            false,
        ),
        make(None, Some((14., false, vec3(2., 0.9, 0.))), false, 0, false),
        make(
            None,
            Some((45., false, vec3(4.5, 0.9, 0.))),
            true,
            60,
            false,
        ),
        make(Some((2, 0, 8.0)), None, false, 0, true),
    ];
    for hero in &cases {
        let mut paint = Paint {
            up: Vec3::Y,
            detail: true,
            ..default()
        };
        let mut trails = rain::RainTrails::default();
        trails.begin_frame();
        paint.rain(None, hero, Vec3::ZERO, &progress, &mut trails);
        trails.end_frame();
        assert!(!paint.positions.is_empty());
        assert!(paint.positions.iter().all(|p| p.is_finite()));
        assert!(paint.colors.iter().flatten().all(|c| c.is_finite()));
    }
    // Multi-sample curved return trail and display_feet tracking
    let mut trails = rain::RainTrails::default();
    let mut shifted_last = Paint {
        up: Vec3::Y,
        detail: true,
        ..default()
    };
    let mut origin_last = Paint {
        up: Vec3::Y,
        detail: true,
        ..default()
    };
    for (i, pos) in [
        vec3(4.0, 0.9, 0.0),
        vec3(3.2, 1.1, 0.4),
        vec3(2.1, 1.0, 0.2),
    ]
    .into_iter()
    .enumerate()
    {
        let h = make(
            None,
            Some((95. + i as f32 * 2., false, pos)),
            false,
            0,
            false,
        );
        origin_last.clear();
        trails.begin_frame();
        origin_last.rain(None, &h, Vec3::ZERO, &progress, &mut trails);
        trails.end_frame();
    }
    let h_action = make(Some((0, 0, 5.0)), None, false, 0, false);
    origin_last.clear();
    origin_last.rain(None, &h_action, Vec3::ZERO, &progress, &mut trails);
    shifted_last.rain(None, &h_action, Vec3::X * 5., &progress, &mut trails);
    let mean_x =
        |p: &Paint| p.positions.iter().map(|v| v.x).sum::<f32>() / p.positions.len() as f32;
    assert!((mean_x(&shifted_last) - mean_x(&origin_last) - 5.).abs() < 0.01);
}

#[test]
fn archer_vfx_draws_finite_geometry_for_all_states_and_idle_is_empty() {
    use crate::{
        archery::{Bow, Draw},
        character::School,
        progression::Progress,
    };

    let make = |kind: Strike, segment: u8, fired: bool, full: bool, age: u64, last_shot: u64| {
        let mut h = Hero::default();
        h.combat.tick = age + 100;
        let mut bow: Bow = serde_json::from_value(serde_json::json!({
            "draw": null,
            "target": null,
            "direction": [1.0, 0.0, 0.0],
            "mark": [5.0, 1.0, 0.0],
            "last_shot": last_shot,
            "memory": 0,
            "pending": [0, 0, 0],
            "held": false,
            "release": false,
            "locked": false,
            "air_shots": 0,
            "air_retreat": false
        }))
        .unwrap();
        let draw: Draw = serde_json::from_value(serde_json::json!({
            "kind": kind,
            "start": 100,
            "tier": 6,
            "segment": segment,
            "fired": fired,
            "at": if fired { Some(age as u8) } else { None },
            "full": full,
            "critical": false,
            "range": 10.0,
            "far": 0.0
        }))
        .unwrap();
        bow.draw = Some(draw);
        h.combat.bow = Some(Box::new(bow));
        h
    };

    // Idle hero emits zero vertices.
    let idle_p = Progress {
        school: School::Archer,
        level: 1,
        enhancement: 0,
        ..default()
    };
    let mut idle_paint = Paint {
        up: Vec3::Y,
        detail: true,
        ..default()
    };
    idle_paint.archer(&Hero::default(), Vec3::ZERO, &idle_p);
    assert!(idle_paint.positions.is_empty());

    let cases = [
        make(Strike::Volley, 0, true, false, 7, 105),
        make(Strike::Volley, 1, true, false, 7, 105),
        make(Strike::Volley, 2, true, false, 7, 105),
        make(Strike::Pierce, 0, false, false, 20, 0),
        make(Strike::Pierce, 0, false, true, 36, 0),
        make(Strike::Pierce, 0, true, true, 38, 136),
        make(Strike::Retreat, 0, false, false, 6, 0),
        make(Strike::SkyRetreat, 0, false, false, 6, 0),
    ];
    let mut counts = Vec::new();
    for level in [1, 200] {
        for enhancement in [0, 50, 100] {
            let progress = Progress {
                school: School::Archer,
                level,
                enhancement,
                ..default()
            };
            for hero in &cases {
                let mut paint = Paint {
                    up: Vec3::Y,
                    detail: true,
                    ..default()
                };
                paint.archer(hero, Vec3::ZERO, &progress);
                assert!(!paint.positions.is_empty(), "{level}/{enhancement}");
                assert!(paint.positions.iter().all(|p| p.is_finite()));
                assert!(
                    paint
                        .colors
                        .iter()
                        .flatten()
                        .all(|&c| c.is_finite() && (0. ..=1.).contains(&c))
                );
                if level == 200 && enhancement == 100 {
                    counts.push(paint.positions.len());
                }
            }
        }
    }
    // Volley 1/2/3 scale up in vertex count.
    assert!(counts[0] < counts[1] && counts[1] < counts[2]);
    // Pierce draw < full < release or distinct counts across phases.
    assert_ne!(counts[3], counts[4]);
    assert_ne!(counts[4], counts[5]);
}
