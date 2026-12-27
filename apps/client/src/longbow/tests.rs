use super::*;
use crate::character::School;

#[test]
fn remote_salvo_draws_only_nearby_bolts_even_when_anchor_is_far() {
    use crate::{
        archery::{Flight, Salvo, pack_dir},
        character::{Character, CharacterId, WeaponId},
        tests::explore_frustum,
    };
    use bevy::mesh::VertexAttributeValues;
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Time<Fixed>>()
        .init_resource::<crate::settings::Settings>()
        .init_resource::<Arenas>()
        .add_systems(Update, flights);
    let world = app.world_mut();
    world.spawn((WorldCamera, explore_frustum(1600.)));
    world.spawn((
        LocalPlayer,
        Character::swordsman(CharacterId(1), "旁观", WeaponId(1)),
        Visit::start(),
    ));
    let mut arenas = world.resource_mut::<Arenas>();
    let arena = arenas.get_mut(crate::scene::Scene::Town);
    // 在 x=22 米处齐射。主箭到达 33.4 米，反向副箭到达 10.6 米。
    arena.pictures.push(Flight(
        CharacterId(2),
        0,
        1,
        [3340, 100, 0],
        [1000, 0, 0],
        true,
    ));
    let dirs = [Vec3::NEG_X, vec3(1., 0., 0.1)]
        .into_iter()
        .flat_map(pack_dir)
        .collect();
    arena.salvos.push(Salvo(0, 1140, dirs));
    app.update();
    let world = app.world_mut();
    let mesh = world
        .query_filtered::<&Mesh3d, With<FlightMesh>>()
        .single(world)
        .unwrap();
    let asset = world.resource::<Assets<Mesh>>().get(&mesh.0).unwrap();
    let Some(VertexAttributeValues::Float32x3(vertices)) =
        asset.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("箭矢网格缺少顶点");
    };
    assert!(!vertices.is_empty());
    assert!(vertices.iter().all(|v| (10.0..13.0).contains(&v[0])));
}

#[test]
fn archer_stage_names_are_41_and_21_unique() {
    use std::collections::HashSet;
    assert_eq!(ARMOR.into_iter().collect::<HashSet<_>>().len(), 41);
    assert_eq!(AURA.into_iter().collect::<HashSet<_>>().len(), 21);
    let mut armor_seen = HashSet::new();
    let mut aura_seen = HashSet::new();
    for l in 0..=40 {
        for g in 0..=20 {
            let p = Progress {
                school: School::Archer,
                level: (l * 5).max(1),
                enhancement: g * 5,
                ..default()
            };
            let (armor, aura) = stage_names(&p);
            armor_seen.insert(armor);
            aura_seen.insert(aura);
        }
    }
    assert_eq!(armor_seen.len(), 41);
    assert_eq!(aura_seen.len(), 21);
}

#[test]
fn archer_flight_arrows_are_finite_across_levels_and_glows() {
    use bevy::mesh::VertexAttributeValues;
    let mut buf = Stonework::default();
    for level in [1, 50, 100, 150, 200] {
        for enhancement in [0, 50, 100] {
            let p = Progress {
                school: School::Archer,
                level,
                enhancement,
                ..default()
            };
            for full in [false, true] {
                for fine in [false, true] {
                    buf.clear();
                    effects::flight(&mut buf, vec3(3.0, 1.1, 0.2), Vec3::X, full, Some(&p), fine);
                    let mesh = buf.to_mesh();
                    let Some(VertexAttributeValues::Float32x3(pos)) =
                        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                    else {
                        panic!()
                    };
                    assert!(!pos.is_empty());
                    assert!(pos.iter().flatten().all(|v| v.is_finite()));
                }
            }
        }
    }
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
fn embroiderer_mesh_grid() {
    let school = School::Embroiderer;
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
