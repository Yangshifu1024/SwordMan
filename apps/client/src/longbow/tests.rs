use super::*;

#[test]
fn archer_mesh_grid_is_finite_and_all_liveries_are_distinct() {
    use bevy::mesh::VertexAttributeValues;
    use std::collections::HashSet;
    assert_eq!(ARMOR.into_iter().collect::<HashSet<_>>().len(), 41);
    assert_eq!(AURA.into_iter().collect::<HashSet<_>>().len(), 21);
    let mut looks = HashSet::new();
    for l in 0..=40 {
        for g in 0..=20 {
            let p = Progress {
                school: School::Archer,
                level: (l * 5).max(1),
                enhancement: g * 5,
                ..default()
            };
            let mesh = body(&Hero::default(), &p, false);
            let Some(VertexAttributeValues::Float32x3(vertices)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            assert!(vertices.len() > 900);
            assert!(
                vertices
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() < 3.)
            );
            let Some(VertexAttributeValues::Float32x4(colors)) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!()
            };
            let mut key = 0u64;
            for value in vertices.iter().flatten().chain(colors.iter().flatten()) {
                key = key.rotate_left(9).wrapping_mul(31) ^ u64::from(value.to_bits());
            }
            assert!(looks.insert(key), "{l}/{g}");
        }
    }
    assert_eq!(looks.len(), 861);
}

#[test]
fn parasol_flight_builds_lit_and_additive_meshes_and_tracks_display_pos() {
    use bevy::mesh::VertexAttributeValues;

    let make_flight = |age: u8, pos: Vec3| {
        let mut h = Hero::default();
        let rain: crate::rain::Rain = serde_json::from_value(serde_json::json!({
            "action": null,
            "flight": {
                "start": 10,
                "pos": [pos.x, pos.y, pos.z],
                "age": age,
                "extended": false,
                "radius": 2.6,
                "target": [pos.x, pos.y, pos.z],
                "tier": 0,
                "air": false
            },
            "guard": 0,
            "recast": 0,
            "haste": 0,
            "held": false,
            "request": null,
            "air_hits": 0,
            "mist": null
        }))
        .unwrap();
        h.combat.rain = Some(Box::new(rain));
        h
    };
    let h = make_flight(40, vec3(4., 0.9, 0.));
    let h_shifted = make_flight(40, vec3(9., 0.9, 0.));
    let mut body_buf = Stonework::default();
    let mut glow_buf = Stonework::default();
    for level in [1, 50, 100, 150, 200] {
        for enhancement in [0, 50, 100] {
            for tassel in [false, true] {
                let p = Progress {
                    school: School::Umbrella,
                    level,
                    enhancement,
                    ..default()
                };
                body_buf.clear();
                glow_buf.clear();
                assert!(parasol::flight(
                    &mut body_buf,
                    &mut glow_buf,
                    &h,
                    Vec3::ZERO,
                    &p,
                    tassel,
                    true,
                ));
                let mesh = body_buf.to_mesh();
                let Some(VertexAttributeValues::Float32x3(pos)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!()
                };
                assert!(!pos.is_empty());
                assert!(pos.iter().flatten().all(|v| v.is_finite()));
                let glow_mesh = glow_buf.to_mesh();
                assert_eq!(glow_mesh.count_vertices() > 0, enhancement > 0);
            }
        }
    }
    let p = Progress {
        school: School::Umbrella,
        level: 100,
        enhancement: 50,
        ..default()
    };
    body_buf.clear();
    glow_buf.clear();
    assert!(parasol::flight(
        &mut body_buf,
        &mut glow_buf,
        &h,
        Vec3::ZERO,
        &p,
        true,
        true,
    ));
    let fp_origin = body_buf.fingerprint();
    let mean_x = |s: &Stonework| {
        let m = s.to_mesh();
        let Some(VertexAttributeValues::Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        pos.iter().map(|v| v[0]).sum::<f32>() / pos.len() as f32
    };
    let x0 = mean_x(&body_buf);
    body_buf.clear();
    glow_buf.clear();
    assert!(parasol::flight(
        &mut body_buf,
        &mut glow_buf,
        &h_shifted,
        Vec3::X * 5.,
        &p,
        true,
        true,
    ));
    assert_ne!(body_buf.fingerprint(), fp_origin);
    assert!((mean_x(&body_buf) - x0 - 5.).abs() < 0.01);

    // Clear and rebuild matches exact fingerprint
    body_buf.clear();
    glow_buf.clear();
    assert!(parasol::flight(
        &mut body_buf,
        &mut glow_buf,
        &h,
        Vec3::ZERO,
        &p,
        true,
        true,
    ));
    assert_eq!(body_buf.fingerprint(), fp_origin);
}

#[test]
fn archer_body_pose_key_quantizes_stride() {
    let p = Progress {
        school: School::Archer,
        level: 50,
        enhancement: 25,
        ..default()
    };
    let mut run_a = Hero::default();
    run_a.lift_to(0.);
    run_a.stride = 1.00;
    run_a.set_remote_feet(Vec3::ZERO, Some(Vec2::X), None);
    let mut run_b = run_a.clone();
    run_b.stride = 1.02;
    let mut run_c = run_a.clone();
    run_c.stride = 1.12;
    assert_eq!(pose(&run_a, &p, false), pose(&run_b, &p, false));
    assert_ne!(pose(&run_a, &p, false), pose(&run_c, &p, false));
}
