use super::*;

#[test]
fn preview_matches_live_gear_but_keeps_its_own_render_layer() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, equip);
    let player = app
        .world_mut()
        .spawn((LocalPlayer, Progress::default(), Bag::default()))
        .id();
    let layer = RenderLayers::layer(3);
    let models = [false, true].map(|preview| {
        let mut cmd = app.world_mut().commands();
        ["Chest", "Sword"].map(|name| {
            let id = cmd.spawn(Transform::default()).id();
            if preview {
                cmd.entity(id).insert(layer.clone());
                bind_preview(&mut cmd, id, name, &layer);
            } else {
                bind(&mut cmd, id, name);
            }
            id
        })
    });
    app.world_mut().flush();
    for (level, enhancement, tassel, expected) in [
        (1, 0, false, 0),
        (1, 15, true, 3),
        (200, 100, true, 6),
        (200, 0, false, 4),
        (1, 0, false, 0),
    ] {
        let world = app.world_mut();
        *world.get_mut::<Progress>(player).unwrap() = Progress {
            level,
            enhancement,
            ..default()
        };
        world.get_mut::<Bag>(player).unwrap().unlocked =
            tassel.then_some(Product::Tassel).into_iter().collect();
        app.update();

        let w = app.world();
        let child = |parent, slot| {
            w.get::<Children>(parent)
                .unwrap()
                .iter()
                .find(|&id| w.get::<Slot>(id) == Some(&slot))
                .unwrap()
        };
        let [live, preview] = models.map(|[chest, sword]| {
            let blade = child(sword, Slot::Blade);
            [
                chest,
                sword,
                blade,
                child(blade, Slot::Ornament),
                child(blade, Slot::Aura),
            ]
        });
        let meshes = w.resource::<Assets<Mesh>>();
        let materials = w.resource::<Assets<StandardMaterial>>();
        let mut count = 0;
        for (a, b) in live.into_iter().zip(preview) {
            assert_eq!(w.get::<RenderLayers>(a), None);
            assert_eq!(w.get::<RenderLayers>(b), Some(&layer));
            assert_eq!(w.get::<Transform>(a), w.get::<Transform>(b));
            let [left, right] = [a, b].map(|id| &w.get::<Worn>(id).unwrap().extras);
            assert_eq!(left.len(), right.len());
            count += left.len();
            for (&x, &y) in left.iter().zip(right) {
                assert_eq!(w.get::<RenderLayers>(x), None);
                assert_eq!(w.get::<RenderLayers>(y), Some(&layer));
                let mesh = |id| meshes.get(&w.get::<Mesh3d>(id).unwrap().0).unwrap();
                let material = |id| {
                    materials
                        .get(&w.get::<MeshMaterial3d<StandardMaterial>>(id).unwrap().0)
                        .unwrap()
                };
                assert_eq!(mesh(x), mesh(y));
                assert_eq!(material(x).base_color, material(y).base_color);
                assert_eq!(material(x).alpha_mode, material(y).alpha_mode);
                assert_eq!(
                    w.get::<Drift>(x).map(|d| d.0),
                    w.get::<Drift>(y).map(|d| d.0)
                );
            }
        }
        assert_eq!(count, expected);
    }
}

#[test]
fn every_blade_grows_only_beyond_the_guard() {
    for step in 0..=40 {
        let tr = blade_transform(step);
        assert!((tr.transform_point(Vec3::X * GUARD).x - GUARD).abs() < 1e-6);
        assert!((tr.transform_point(Vec3::X * TIP).x - tip(step)).abs() < 1e-6);
        if step > 0 {
            assert!(tip(step) > tip(step - 1));
            assert!(gear(Slot::Arm(1), step, false).count_vertices() > 0);
            assert!(gear(Slot::Blade, step, false).count_vertices() > 0);
        }
    }
    assert_eq!(blade_transform(0), Transform::default());
    assert!((tip(40) - 2.2218).abs() < 1e-6);
}

#[test]
fn blade_material_changes_never_scale_the_handle_or_replace_the_sword() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, equip);
    let player = app
        .world_mut()
        .spawn((LocalPlayer, Progress::default(), Bag::default()))
        .id();
    let sword = app
        .world_mut()
        .spawn((Slot::Sword, Transform::default()))
        .id();
    let grip = app
        .world_mut()
        .spawn((Name::new("Sword_grip"), ChildOf(sword)))
        .id();
    let edge = app
        .world_mut()
        .spawn((Name::new("Sword_edge"), ChildOf(sword)))
        .id();
    let blade = app
        .world_mut()
        .spawn((Slot::Blade, ChildOf(sword), Transform::default()))
        .id();
    let aura = app
        .world_mut()
        .spawn((Slot::Aura, ChildOf(blade), Transform::default()))
        .id();
    app.update();
    for i in 0..=20 {
        let mut p = app.world_mut().get_mut::<Progress>(player).unwrap();
        p.level = 100;
        p.enhancement = i * 5;
        app.update();
        let w = app.world();
        assert_eq!(w.get::<ChildOf>(grip).unwrap().parent(), sword);
        assert_eq!(w.get::<ChildOf>(edge).unwrap().parent(), blade);
        assert_eq!(*w.get::<Transform>(blade).unwrap(), blade_transform(20));
        assert_eq!(
            w.get::<Worn>(aura).unwrap().extras.len(),
            usize::from(i > 0) + usize::from(i > 2)
        );
    }
    let mut p = app.world_mut().get_mut::<Progress>(player).unwrap();
    p.enhancement = 0;
    p.level = 1;
    app.update();
    for id in [sword, blade, aura] {
        assert!(app.world().get::<Worn>(id).unwrap().extras.is_empty());
    }
}

// Inspect production equipment changes, including an actual second rig. This
// deliberately checks mesh data and ownership, not an approximation of images.
#[test]
fn every_look_and_glow_combination_shares_assets_but_not_entities() {
    use Slot::*;
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, equip);
    let player = app
        .world_mut()
        .spawn((LocalPlayer, Progress::default(), Bag::default()))
        .id();
    let layer = RenderLayers::layer(3);
    let mut pairs = Vec::new();
    let mut cmd = app.world_mut().commands();
    for name in [
        "Hat", "ArmL", "ArmR", "WristL", "WristR", "Chest", "Pelvis", "Coat", "ShinL", "ShinR",
        "Sword",
    ] {
        let a = cmd.spawn(Transform::default()).id();
        let b = cmd.spawn((Transform::default(), layer.clone())).id();
        bind(&mut cmd, a, name);
        bind_preview(&mut cmd, b, name, &layer);
        pairs.push([a, b]);
    }
    app.world_mut().flush();
    let w = app.world();
    let child = |parent, slot| {
        w.get::<Children>(parent)
            .unwrap()
            .iter()
            .find(|&id| w.get::<Slot>(id) == Some(&slot))
            .unwrap()
    };
    let blades = pairs.last().unwrap().map(|id| child(id, Blade));
    pairs.push(blades);
    for slot in [Ornament, Aura] {
        pairs.push(blades.map(|id| child(id, slot)));
    }

    let mut ids = HashMap::new();
    let mut verified = std::collections::HashSet::new();
    for look in 0..=40 {
        for glow in 0..=20u8 {
            *app.world_mut().get_mut::<Progress>(player).unwrap() = Progress {
                level: (look * 5).max(1),
                enhancement: glow * 5,
                ..default()
            };
            app.update();
            let world = app.world();
            for &[a, b] in &pairs {
                let slot = *world.get::<Slot>(a).unwrap();
                let [left, right] = [a, b].map(|id| world.get::<Worn>(id).unwrap());
                let step = if slot == Aura { u16::from(glow) } else { look };
                let expected = match slot {
                    Aura => usize::from(glow > 0) + usize::from(glow > 2),
                    Hat | Arm(_) | Blade => usize::from(look > 0),
                    Wrist | Chest => usize::from(look >= 5),
                    Shin | Sword => usize::from(look >= 9),
                    Waist => usize::from(look >= 13),
                    Coat => usize::from(look >= 25),
                    Ornament => usize::from(look >= 29),
                };
                assert_eq!((left.step, right.step), (step, step));
                assert_eq!(
                    (left.extras.len(), right.extras.len()),
                    (expected, expected)
                );
                if slot == Blade {
                    for id in [a, b] {
                        let blade = world.get::<Transform>(id).unwrap();
                        assert_eq!(*blade, blade_transform(look));
                        assert!((blade.transform_point(Vec3::X * TIP).x - tip(look)).abs() < 1e-6);
                    }
                }
                for (i, (&x, &y)) in left.extras.iter().zip(&right.extras).enumerate() {
                    assert_ne!(x, y);
                    assert_eq!(world.get::<ChildOf>(x).unwrap().parent(), a);
                    assert_eq!(world.get::<ChildOf>(y).unwrap().parent(), b);
                    assert_eq!(world.get::<RenderLayers>(x), None);
                    assert_eq!(world.get::<RenderLayers>(y), Some(&layer));
                    let assets = |id| {
                        (
                            world.get::<Mesh3d>(id).unwrap().0.id(),
                            world
                                .get::<MeshMaterial3d<StandardMaterial>>(id)
                                .unwrap()
                                .0
                                .id(),
                        )
                    };
                    let handles = assets(x);
                    assert_eq!(assets(y), handles);
                    // The same glow must survive 41 changes of equipment. The
                    // same set of armour must survive 21 changes of enhancement.
                    assert_eq!(*ids.entry((slot, step, i)).or_insert(handles), handles);
                    if !verified.insert(handles.0) {
                        continue;
                    }
                    let mesh = world.resource::<Assets<Mesh>>().get(handles.0).unwrap();
                    let mat = world
                        .resource::<Assets<StandardMaterial>>()
                        .get(handles.1)
                        .unwrap();
                    assert_eq!(mat.alpha_mode == AlphaMode::Add, slot == Aura);
                    assert_eq!(mat.unlit, slot == Aura);
                    let vertices =
                        |attribute| mesh.attribute(attribute).unwrap().as_float3().unwrap();
                    let positions = vertices(Mesh::ATTRIBUTE_POSITION);
                    let normals = vertices(Mesh::ATTRIBUTE_NORMAL);
                    assert_eq!(positions.len(), normals.len());
                    assert!(positions.iter().all(|&v| Vec3::from_array(v).is_finite()));
                    assert!(
                        normals.iter().all(|&v| Vec3::from_array(v).is_normalized()),
                        "degenerate {slot:?} {step}"
                    );
                    if matches!(slot, Blade | Ornament | Aura) {
                        let shift = if world.get::<Drift>(x).is_some() {
                            0.047
                        } else {
                            0.
                        };
                        assert!(
                            positions
                                .iter()
                                .all(|p| (GUARD + shift..=TIP - shift).contains(&p[0])),
                            "{slot:?} {step} beyond blade"
                        );
                    }
                }
            }
        }
    }
    // Twenty illuminated tiers, of which eighteen add a moving layer.
    assert_eq!(ids.keys().filter(|(slot, _, _)| *slot == Aura).count(), 38);
}

#[test]
fn umbrella_every_look_and_glow_combination_shares_assets_but_not_entities() {
    use UmbrellaSlot::*;
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, equip_umbrella);
    let player = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Progress {
                school: crate::character::School::Umbrella,
                ..default()
            },
            Bag::default(),
        ))
        .id();
    let layer = RenderLayers::layer(3);
    let mut pairs = Vec::new();
    let mut cmd = app.world_mut().commands();
    for name in [
        "Head",
        "Chest",
        "WristL",
        "WristR",
        "Pelvis",
        "CoatBack",
        "CanopyOpen",
        "UmbrellaTassel",
        "Umbrella",
    ] {
        let a = cmd.spawn(Transform::default()).id();
        let b = cmd.spawn((Transform::default(), layer.clone())).id();
        bind_umbrella(&mut cmd, a, name);
        bind_umbrella_preview(&mut cmd, b, name, &layer);
        pairs.push([a, b]);
    }
    app.world_mut().flush();
    let w = app.world();
    let auras = pairs.last().unwrap().map(|parent| {
        w.get::<Children>(parent)
            .unwrap()
            .iter()
            .find(|&id| w.get::<UmbrellaSlot>(id) == Some(&UAura))
            .unwrap()
    });
    pairs.push(auras);

    let mut ids = HashMap::new();
    let mut verified = HashMap::new();
    let mut combos = std::collections::HashSet::new();
    for look in 0..=40 {
        for glow in 0..=20u8 {
            *app.world_mut().get_mut::<Progress>(player).unwrap() = Progress {
                school: crate::character::School::Umbrella,
                level: (look * 5).max(1),
                enhancement: glow * 5,
                ..default()
            };
            app.update();
            let world = app.world();
            let mut sig = 0u64;
            for &[a, b] in &pairs {
                let slot = *world.get::<UmbrellaSlot>(a).unwrap();
                let [left, right] = [a, b].map(|id| world.get::<UmbrellaWorn>(id).unwrap());
                let step = if slot == UAura { u16::from(glow) } else { look };
                assert_eq!((left.step, right.step), (step, step));
                assert_eq!(left.extras.len(), right.extras.len());
                for (i, (&x, &y)) in left.extras.iter().zip(&right.extras).enumerate() {
                    assert_ne!(x, y);
                    assert_eq!(world.get::<ChildOf>(x).unwrap().parent(), a);
                    assert_eq!(world.get::<ChildOf>(y).unwrap().parent(), b);
                    assert_eq!(world.get::<RenderLayers>(x), None);
                    assert_eq!(world.get::<RenderLayers>(y), Some(&layer));
                    let assets = |id| {
                        (
                            world.get::<Mesh3d>(id).unwrap().0.id(),
                            world
                                .get::<MeshMaterial3d<StandardMaterial>>(id)
                                .unwrap()
                                .0
                                .id(),
                        )
                    };
                    let handles = assets(x);
                    assert_eq!(assets(y), handles);
                    assert_eq!(*ids.entry((slot, step, i)).or_insert(handles), handles);
                    let mesh_hash = *verified.entry(handles.0).or_insert_with(|| {
                        let mesh = world.resource::<Assets<Mesh>>().get(handles.0).unwrap();
                        let mat = world
                            .resource::<Assets<StandardMaterial>>()
                            .get(handles.1)
                            .unwrap();
                        assert_eq!(mat.alpha_mode == AlphaMode::Add, slot == UAura);
                        assert_eq!(mat.unlit, slot == UAura);
                        let vertices = |attr| mesh.attribute(attr).unwrap().as_float3().unwrap();
                        let pos = vertices(Mesh::ATTRIBUTE_POSITION);
                        let norm = vertices(Mesh::ATTRIBUTE_NORMAL);
                        assert_eq!(pos.len(), norm.len());
                        assert!(pos.iter().all(|&v| Vec3::from_array(v).is_finite()));
                        assert!(
                            norm.iter().all(|&v| Vec3::from_array(v).is_normalized()),
                            "degenerate umbrella {slot:?} {step}"
                        );
                        let mut h = 0u64;
                        for v in pos.iter().flatten() {
                            h = h.rotate_left(9).wrapping_mul(31) ^ u64::from(v.to_bits());
                        }
                        if let Some(bevy::mesh::VertexAttributeValues::Float32x4(cols)) =
                            mesh.attribute(Mesh::ATTRIBUTE_COLOR)
                        {
                            for c in cols.iter().flatten() {
                                h = h.rotate_left(9).wrapping_mul(31) ^ u64::from(c.to_bits());
                            }
                        }
                        h
                    });
                    sig = sig.rotate_left(7).wrapping_mul(31) ^ mesh_hash ^ (i as u64 + 1);
                }
            }
            assert!(combos.insert(sig), "duplicate umbrella combo {look}/{glow}");
        }
    }
    assert_eq!(combos.len(), 861);
    assert_eq!(ids.keys().filter(|(slot, _, _)| *slot == UAura).count(), 38);
}

#[test]
fn umbrella_tassel_and_honor_trophies_attach_and_clear_cleanly() {
    use crate::endgame::Honor::*;
    for (slot, honor) in [
        (UmbrellaSlot::UTassel, Ink),
        (UmbrellaSlot::UWaist, Flood),
        (UmbrellaSlot::UChest, Snow),
        (UmbrellaSlot::UChest, Summit),
        (UmbrellaSlot::UChest, Sword),
    ] {
        let mesh = umbrella::trophy(slot, honor).expect("expected umbrella trophy");
        assert!(mesh.count_vertices() > 0);
        let norms = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(norms.iter().all(|&v| Vec3::from_array(v).is_normalized()));
    }
    let tassel_mesh = umbrella::gear(UmbrellaSlot::UTassel, 0, true);
    assert!(tassel_mesh.count_vertices() > 0);
    assert_eq!(
        umbrella::gear(UmbrellaSlot::UTassel, 0, false).count_vertices(),
        0
    );
}

#[test]
fn archer_861_combos_are_finite_normalized_and_distinct() {
    use ArcherSlot::AAura;
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, equip_archer);
    let player = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Progress {
                school: crate::character::School::Archer,
                ..default()
            },
            Bag::default(),
        ))
        .id();
    let layer = RenderLayers::layer(3);
    let mut pairs = Vec::new();
    let mut cmd = app.world_mut().commands();
    for name in [
        "Head",
        "Chest",
        "WristL",
        "WristR",
        "Quiver",
        "CoatR",
        "CoatL",
        "BowLimbU",
        "BowLimbL",
        "BowTassel",
        "BowGrip",
    ] {
        let a = cmd.spawn(Transform::default()).id();
        let b = cmd.spawn((Transform::default(), layer.clone())).id();
        bind_archer(&mut cmd, a, name);
        bind_archer_preview(&mut cmd, b, name, &layer);
        pairs.push([a, b]);
    }
    app.world_mut().flush();
    let w = app.world();
    let auras = pairs.last().unwrap().map(|parent| {
        w.get::<Children>(parent)
            .unwrap()
            .iter()
            .find(|&id| w.get::<ArcherSlot>(id) == Some(&AAura))
            .unwrap()
    });
    pairs.push(auras);

    let mut ids = HashMap::new();
    let mut verified = HashMap::new();
    let mut combos = std::collections::HashSet::new();
    for look in 0..=40 {
        for glow in 0..=20u8 {
            *app.world_mut().get_mut::<Progress>(player).unwrap() = Progress {
                school: crate::character::School::Archer,
                level: (look * 5).max(1),
                enhancement: glow * 5,
                ..default()
            };
            app.update();
            let world = app.world();
            let mut sig = 0u64;
            for &[a, b] in &pairs {
                let slot = *world.get::<ArcherSlot>(a).unwrap();
                let [left, right] = [a, b].map(|id| world.get::<ArcherWorn>(id).unwrap());
                let step = if slot == AAura { u16::from(glow) } else { look };
                assert_eq!((left.step, right.step), (step, step));
                assert_eq!(left.extras.len(), right.extras.len());
                for (i, (&x, &y)) in left.extras.iter().zip(&right.extras).enumerate() {
                    assert_ne!(x, y);
                    assert_eq!(world.get::<ChildOf>(x).unwrap().parent(), a);
                    assert_eq!(world.get::<ChildOf>(y).unwrap().parent(), b);
                    assert_eq!(world.get::<RenderLayers>(x), None);
                    assert_eq!(world.get::<RenderLayers>(y), Some(&layer));
                    let assets = |id| {
                        (
                            world.get::<Mesh3d>(id).unwrap().0.id(),
                            world
                                .get::<MeshMaterial3d<StandardMaterial>>(id)
                                .unwrap()
                                .0
                                .id(),
                        )
                    };
                    let handles = assets(x);
                    assert_eq!(assets(y), handles);
                    assert_eq!(*ids.entry((slot, step, i)).or_insert(handles), handles);
                    let mesh_hash = *verified.entry(handles.0).or_insert_with(|| {
                        let mesh = world.resource::<Assets<Mesh>>().get(handles.0).unwrap();
                        let mat = world
                            .resource::<Assets<StandardMaterial>>()
                            .get(handles.1)
                            .unwrap();
                        assert_eq!(mat.alpha_mode == AlphaMode::Add, slot == AAura);
                        assert_eq!(mat.unlit, slot == AAura);
                        let vertices = |attr| mesh.attribute(attr).unwrap().as_float3().unwrap();
                        let pos = vertices(Mesh::ATTRIBUTE_POSITION);
                        let norm = vertices(Mesh::ATTRIBUTE_NORMAL);
                        assert_eq!(pos.len(), norm.len());
                        assert!(pos.iter().all(|&v| Vec3::from_array(v).is_finite()));
                        assert!(
                            norm.iter().all(|&v| Vec3::from_array(v).is_normalized()),
                            "degenerate archer {slot:?} {step}"
                        );
                        let mut h = 0u64;
                        for v in pos.iter().flatten() {
                            h = h.rotate_left(9).wrapping_mul(31) ^ u64::from(v.to_bits());
                        }
                        if let Some(bevy::mesh::VertexAttributeValues::Float32x4(cols)) =
                            mesh.attribute(Mesh::ATTRIBUTE_COLOR)
                        {
                            for c in cols.iter().flatten() {
                                h = h.rotate_left(9).wrapping_mul(31) ^ u64::from(c.to_bits());
                            }
                        }
                        h
                    });
                    sig = sig.rotate_left(7).wrapping_mul(31) ^ mesh_hash ^ (i as u64 + 1);
                }
            }
            assert!(combos.insert(sig), "duplicate archer combo {look}/{glow}");
        }
    }
    assert_eq!(combos.len(), 861);
    assert_eq!(ids.keys().filter(|(slot, _, _)| *slot == AAura).count(), 38);
}

#[test]
fn archer_tassel_and_honor_trophies_attach_and_clear_cleanly() {
    use crate::endgame::Honor::*;
    for (slot, honor) in [
        (ArcherSlot::ATassel, Ink),
        (ArcherSlot::ACoat(1), Flood),
        (ArcherSlot::ACoat(-1), Flood),
        (ArcherSlot::AChest, Snow),
        (ArcherSlot::AChest, Summit),
        (ArcherSlot::AChest, Sword),
    ] {
        let mesh = archer::trophy(slot, honor).expect("expected archer trophy");
        assert!(mesh.count_vertices() > 0);
        let norms = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(norms.iter().all(|&v| Vec3::from_array(v).is_normalized()));
    }
    let tassel_mesh = archer::gear(ArcherSlot::ATassel, 0, true);
    assert!(tassel_mesh.count_vertices() > 0);
    assert_eq!(
        archer::gear(ArcherSlot::ATassel, 0, false).count_vertices(),
        0
    );
}

#[test]
fn changed_look_only_dresses_new_slots_after_replacing_world_and_preview_rigs() {
    let mut app = App::new();
    app.init_resource::<Time>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    app.world_mut().spawn((
        LocalPlayer,
        Progress {
            level: 5,
            ..default()
        },
        Bag::default(),
    ));
    let old = [false, true].map(|preview| {
        let mut slot = app.world_mut().spawn((Slot::Chest, Transform::default()));
        if preview {
            slot.insert(RenderLayers::layer(1));
        }
        slot.id()
    });
    app.add_systems(
        Update,
        (move |mut commands: Commands| {
            for id in old {
                commands.entity(id).despawn();
            }
            commands.spawn((Slot::Chest, Transform::default(), RenderLayers::layer(1)));
            commands.spawn((UmbrellaSlot::UChest, Transform::default()));
            commands.spawn((ArcherSlot::AChest, Transform::default()));
        })
        .in_set(SyncRigs),
    );
    install(&mut app);
    app.update();
    let world = app.world_mut();
    for id in old {
        assert!(world.get_entity(id).is_err());
    }
    assert_eq!(world.query::<&Worn>().single(world).unwrap().step, 1);
    assert_eq!(
        world.query::<&UmbrellaWorn>().single(world).unwrap().step,
        1
    );
    assert_eq!(world.query::<&ArcherWorn>().single(world).unwrap().step, 1);
}
