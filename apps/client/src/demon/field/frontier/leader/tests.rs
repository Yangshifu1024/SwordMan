use super::*;

#[test]
fn leaders_have_distinct_closed_parts_and_a_second_silhouette() {
    let mut bodies = vec![];
    for kind in Kind::FIELD.into_iter().filter(|k| {
        k.is_leader()
            || matches!(
                k,
                HookArmor | RedArmor | FrostFang | NetGuard | PackFang | Lieutenant | StoneGuard
            )
    }) {
        for (part, mesh) in PARTS
            .into_iter()
            .map(|part| (part, make(kind, part)))
            .chain(kind.is_leader().then(|| (Part::Body, awakened(kind))))
        {
            let p = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(!p.is_empty() && p.iter().all(|&v| Vec3::from(v).is_finite()));
            let n = mesh
                .attribute(Mesh::ATTRIBUTE_NORMAL)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(
                n.iter().all(|&v| Vec3::from(v).is_normalized()),
                "{kind:?}: collapsed face"
            );
            if matches!(part, Part::Body) {
                assert!(
                    !bodies
                        .iter()
                        .any(|other: &Vec<[f32; 3]>| other.as_slice() == p),
                    "{kind:?} silhouette"
                );
                bodies.push(p.to_owned());
            }
        }
    }
    assert_eq!(bodies.len(), 2 * crate::scene::Region::ALL.len() + 7);
}

#[test]
fn leaders_move_through_anticipation_impact_and_fall_in_eight_directions() {
    for kind in Kind::FIELD.into_iter().filter(|k| k.is_leader()) {
        let mut m = Demon::new(0., 0., 100, 0);
        m.kind = kind;
        for direction in 0..8 {
            m.face = Vec2::from_angle(TAU * direction as f32 / 8.);
            let mut previous = None;
            for (health, wind, hit, flash, fallen) in [
                (100, 0, 0, 0, 0),
                (100, m.charge() / 2, 0, 0, 0),
                (49, 0, 10, 0, 0),
                (49, 0, 0, 8, 0),
                (0, 0, 0, 0, 9),
            ] {
                m.hp = health;
                m.windup = wind;
                m.slash = hit;
                m.flash = flash;
                m.fallen = fallen;
                let yaw = Quat::from_rotation_y((-m.face.y).atan2(m.face.x));
                let frame = PARTS.map(|part| {
                    let transform = pose(&m, part, 0., 0.);
                    assert!(
                        (yaw * transform.rotation).is_normalized()
                            && (yaw * transform.translation).is_finite()
                    );
                    transform
                });
                assert_ne!(previous, Some(frame), "{kind:?} direction {direction}");
                previous = Some(frame);
            }
        }
    }
}

// Exercise the same pool and animation system as a first encounter. Changing
// phase must not pop the attack pose, rebuild limbs or allocate new assets.
#[test]
fn all_leader_parts_are_prebuilt_and_keep_their_pose_on_half_life() {
    use crate::{
        scene::{Region, Scene},
        wild,
    };
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Time<Fixed>>()
        .init_resource::<Arenas>()
        .add_plugins(Models);
    let scene = Scene::Field(Region::Chama);
    app.world_mut().spawn((
        LocalPlayer,
        Visit { scene, ..default() },
        Hero::field(Region::Chama, wild::STATION),
    ));
    *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = default();
    app.update();
    let totals = |app: &App| {
        (
            app.world().resource::<Assets<Mesh>>().len(),
            app.world().resource::<Assets<StandardMaterial>>().len(),
        )
    };
    let before = totals(&app);
    let mut room = wild::capacity(Region::ALL.len());
    for (m, r) in room.mobs.iter_mut().zip(Region::ALL) {
        m.kind = r.leader().0;
        m.windup = m.charge() / 2;
    }
    *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = room;
    app.update();
    let pieces = |app: &mut App| {
        let world = app.world_mut();
        let mut roots = world.query::<(&crate::demon::Guard, &Children, &Visibility)>();
        let mut actors = vec![];
        for (guard, children, vis) in roots.iter(world) {
            if *vis != Visibility::Visible {
                continue;
            }
            let mut parts = vec![];
            for e in children.iter() {
                parts.push((
                    *world.get::<Transform>(e).unwrap(),
                    world.get::<Mesh3d>(e).unwrap().0.id(),
                ));
            }
            actors.push((guard.0, parts));
        }
        actors.sort_by_key(|(slot, _)| *slot);
        actors
    };
    let first = pieces(&mut app);
    assert_eq!(first.len(), Region::ALL.len());
    for m in &mut app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs {
        m.hp = m.max / 2;
    }
    app.update();
    let second = pieces(&mut app);
    assert_eq!(totals(&app), before);
    assert_eq!(second.len(), first.len());
    for ((slot, a), (other, b)) in first.iter().zip(second.iter()) {
        assert_eq!(slot, other);
        assert_eq!(a.len(), 5);
        assert_eq!(a[0].0, b[0].0);
        assert_ne!(a[0].1, b[0].1);
        assert_eq!(a[1..], b[1..]);
    }
}
