//! Both towns are prewarmed. Keep their static colliders alive, but submit
//! only the current town's visual tree and resume only its live street props.
use super::*;
use crate::residents::Resident;
use bevy::camera::visibility::VisibilitySystems;

#[derive(Component)]
pub(super) struct CityLayer(pub(super) Scene);

pub(super) fn install(app: &mut App) {
    app.add_systems(
        PostUpdate,
        show.before(VisibilitySystems::VisibilityPropagate),
    );
}

fn show(
    visit: Single<&Visit, With<LocalPlayer>>,
    mut previous: Local<Option<Scene>>,
    mut cities: Query<(&CityLayer, &mut Visibility)>,
    mut residents: Query<(&Resident, &mut Visibility), Without<CityLayer>>,
) {
    if previous.replace(visit.scene) == Some(visit.scene) {
        return;
    }
    let active = |scene| {
        if visit.scene == scene {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for (layer, mut v) in &mut cities {
        v.set_if_neq(active(layer.0));
    }
    for (person, mut v) in &mut residents {
        v.set_if_neq(active(person.scene));
    }
}

#[test]
fn switching_towns_freezes_idle_street_props_and_hides_their_city() {
    let mut app = App::new();
    app.init_resource::<Time>().add_systems(Update, animate);
    install(&mut app);
    let player = app.world_mut().spawn((LocalPlayer, Visit::start())).id();
    let cities = [Scene::Town, Scene::Chixia].map(|scene| {
        let root = app
            .world_mut()
            .spawn((CityLayer(scene), Visibility::Hidden, Transform::default()))
            .id();
        let prop = app
            .world_mut()
            .spawn((
                Moving {
                    scene,
                    anim: Motion::Pulse(0.),
                    base: scene.origin(),
                },
                Transform::default(),
                ChildOf(root),
            ))
            .id();
        (root, prop)
    });
    let [(a, x), (b, y)] = cities;
    app.update();
    let active =
        |app: &App, root| *app.world().get::<Visibility>(root).unwrap() != Visibility::Hidden;
    let size = |app: &App, prop| app.world().get::<Transform>(prop).unwrap().scale.y;
    assert!(active(&app, a) && !active(&app, b));
    assert_ne!(size(&app, x), 1.);
    assert_eq!(size(&app, y), 1.);
    app.world_mut()
        .entity_mut(player)
        .insert(Visit::in_city(City::Chixia));
    app.world_mut().get_mut::<Transform>(x).unwrap().scale = Vec3::ONE;
    app.update();
    assert!(!active(&app, a) && active(&app, b));
    assert_eq!(size(&app, x), 1.);
    assert_ne!(size(&app, y), 1.);
    app.world_mut().entity_mut(player).insert(Visit::default());
    app.update();
    assert!(!active(&app, a) && !active(&app, b));
}
