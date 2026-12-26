use super::*;

#[test]
fn archer_mesh_grid_is_finite_and_all_liveries_are_distinct() {
    grid(School::Archer);
}
#[test]
fn umbrella_mesh_grid() {
    grid(School::Umbrella);
}
fn grid(school: School) {
    use bevy::mesh::VertexAttributeValues;
    use std::collections::HashSet;
    assert_eq!(ARMOR.into_iter().collect::<HashSet<_>>().len(), 41);
    assert_eq!(AURA.into_iter().collect::<HashSet<_>>().len(), 21);
    let mut looks = HashSet::new();
    for l in 0..=40 {
        for g in 0..=20 {
            let p = Progress {
                school,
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
fn body_pose_key_and_display_effects_and_fingerprint() {
    use bevy::mesh::VertexAttributeValues;

    let p = Progress {
        school: School::Umbrella,
        level: 1,
        enhancement: 0,
        ..default()
    };
    let make_hero = |action_age: u8, flight: bool, tick: u64, stride: f32| {
        let mut h = Hero::default();
        h.combat.tick = tick;
        h.stride = stride;
        let rain: crate::rain::Rain = serde_json::from_value(serde_json::json!({
            "action": (!flight).then_some(serde_json::json!({
                "slot": 0,
                "age": action_age,
                "duration": 13,
                "index": 0,
                "air": false,
                "dir": [1.0, 0.0],
                "distance": 0.0,
                "reach": 2.6,
                "tier": 0
            })),
            "flight": flight.then_some(serde_json::json!({
                "start": 10,
                "pos": [4.0, 0.9, 0.0],
                "age": 96,
                "extended": false,
                "radius": 2.6,
                "target": [4.0, 0.9, 0.0],
                "tier": 0,
                "air": false
            })),
            "guard": 20,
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

    // 插值后的 action.age 跨越整数帧时，BodyPoseKey 必须变化。
    let mut h = make_hero(2, false, 100, 0.);
    let k0 = pose(&h, &p, false);
    let mut c = h.display_combat();
    c.rain.as_mut().unwrap().action.as_mut().unwrap().age = 3.2;
    h.show_autoplay(Vec3::ZERO, 0., 0., false, c);
    let k1 = pose(&h, &p, false);
    assert_ne!(k0, k1);

    // 静止掷伞期间，仅 combat.tick 推进不应触发角色本体网格重建。
    let away_a = make_hero(0, true, 120, 0.);
    let away_b = make_hero(0, true, 125, 0.);
    assert_eq!(pose(&away_a, &p, false), pose(&away_b, &p, false));

    // 跑动步幅按 1/12 米量化，细微变化不重建，大变化触发重建。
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

    // parasol::effects 必须使用传入的显示脚底而非 h.feet(1.)。
    let eff_hero = make_hero(4, false, 100, 0.);
    let mut s_origin = Stonework::default();
    assert!(parasol::effects(
        &mut s_origin,
        &eff_hero,
        Vec3::ZERO,
        &p,
        false,
        true
    ));
    let mut s_shifted = Stonework::default();
    assert!(parasol::effects(
        &mut s_shifted,
        &eff_hero,
        Vec3::X * 5.,
        &p,
        false,
        true
    ));
    let mean_x = |s: &Stonework| {
        let mesh = s.to_mesh();
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        pos.iter().map(|v| v[0]).sum::<f32>() / pos.len() as f32
    };
    assert!((mean_x(&s_shifted) - mean_x(&s_origin) - 5.).abs() < 0.01);

    // Stonework::fingerprint 对内容敏感，clear 后重建指纹一致。
    let h_origin = s_origin.fingerprint();
    let h_shifted = s_shifted.fingerprint();
    assert_ne!(h_origin, h_shifted);
    s_shifted.clear();
    assert!(parasol::effects(
        &mut s_shifted,
        &eff_hero,
        Vec3::ZERO,
        &p,
        false,
        true
    ));
    assert_eq!(s_shifted.fingerprint(), h_origin);
}
