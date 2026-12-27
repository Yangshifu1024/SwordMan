use super::*;
use crate::{
    character::{Character, CharacterId, WeaponId},
    input::{InputQueue, PlayerCommand},
};
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

#[test]
fn wall_slides_match_independent_colliders_in_all_four_cities() {
    // 基线按单个方块建碰撞体。同一平台逐步对照，避免依赖不同架构的浮点舍入。
    fn reference(mut cmd: Commands) {
        for (scene, town) in [
            (Scene::Town, Town::landscape()),
            (Scene::Chixia, chixia::layout()),
            (Scene::Beiming, beiming::layout()),
            (Scene::Tianque, tianque::layout()),
        ] {
            for (p, size, yaw) in town.blocks {
                cmd.spawn((
                    RigidBody::Static,
                    Collider::cuboid(size.x, size.y, size.z),
                    Transform::from_translation(scene.origin() + p)
                        .with_rotation(Quat::from_rotation_y(yaw)),
                ));
            }
        }
    }

    let cases = [
        (Scene::Town, vec2(10., 31.05), Vec2::ONE),
        (Scene::Chixia, vec2(-42., 26.86), Vec2::ONE),
        (Scene::Beiming, vec2(-73., -1.8), -Vec2::ONE),
        (Scene::Tianque, vec2(20.05, -51.), vec2(-1., 1.)),
    ];
    let replay = |colliders: fn(Commands)| {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            PhysicsPlugins::default(),
            crate::simulation::Simulation,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / f64::from(game_core::TICK_HZ),
        )))
        .add_systems(
            Startup,
            (
                crate::court::colliders,
                colliders,
                crate::terrain::colliders,
            ),
        );
        app.finish();
        app.cleanup();
        for _ in 0..4 {
            app.update();
        }
        let mut actors = Vec::new();
        for (scene, start, direction) in cases {
            assert!(arrivals_clear(scene, start));
            let actor = CharacterId(actors.len() as u64 + 1);
            let entity = app
                .world_mut()
                .spawn((
                    Character::swordsman(actor, "剑客", WeaponId(1)),
                    Visit::in_city(scene.home()),
                    Hero::in_city(scene, start),
                ))
                .id();
            actors.push((actor, entity, direction));
        }
        let mut path = Vec::new();
        for sequence in 1..=60 {
            for &(actor, _, direction) in &actors {
                app.world_mut()
                    .resource_mut::<InputQueue>()
                    .submit(PlayerCommand {
                        actor,
                        sequence,
                        actions: Actions {
                            direction,
                            ..default()
                        },
                    });
            }
            app.update();
            for &(_, entity, _) in &actors {
                let hero = app.world().get::<Hero>(entity).unwrap();
                path.push((hero.feet(1.), hero.grounded));
            }
        }
        path
    };
    let expected = replay(reference);
    let actual = replay(simulation_colliders);
    for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
        let scene = cases[i % cases.len()].0;
        let tick = i / cases.len() + 1;
        assert_eq!(*a, b, "{scene:?} 第 {tick} 步");
    }
}
