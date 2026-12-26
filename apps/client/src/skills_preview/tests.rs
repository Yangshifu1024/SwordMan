use super::*;

#[test]
fn preview_uses_the_live_input_path_at_every_grade_and_heading() {
    let mut app = crate::tests::simulation();
    app.add_plugins(crate::input::LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Sequence>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .add_systems(PreUpdate, advance);
    app.finish();
    app.cleanup();
    let mut captured = 0;
    for _ in 0..END {
        app.update();
        let world = app.world_mut();
        let actor = world.resource_entity::<LocalPlayer>().unwrap();
        world.resource_scope(|world, mut route: Mut<Sequence>| {
            let hero = world.get::<Hero>(actor).unwrap();
            let progress = world.get::<Progress>(actor).unwrap();
            if let Some(name) = route.sample(hero, progress) {
                captured += 1;
                if name == Strike::Dash.data().clip {
                    let i = (route.frame - 1) / SPAN;
                    let dir = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                    assert!(hero.combat.face.dot(dir) > 0.999);
                }
            }
        });
    }
    assert_eq!(
        captured,
        LEVELS.len() * Strike::ALL.len() + LEVELS.len() - 1
    );
}
