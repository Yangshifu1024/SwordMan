use super::*;
use std::time::Duration;

fn harness() -> (App, Entity) {
    let mut app = App::new();
    app.init_resource::<Time>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<Depth>>()
        .add_systems(PreStartup, prepare)
        .add_systems(PostUpdate, reveal);
    let hero = app
        .world_mut()
        .spawn((LocalPlayer, Hero::in_town(vec2(8., 0.)), Visit::start()))
        .id();
    app.update();
    (app, hero)
}

fn spawn(app: &mut App, cover: Cover) -> Entity {
    let solid = app
        .world()
        .resource::<Finishes>()
        .solid(cover.scene)
        .clone();
    app.world_mut()
        .spawn((cover, Mesh3d::default(), MeshMaterial3d(solid)))
        .id()
}

fn advance(app: &mut App, millis: u64) {
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(millis));
    app.update();
}

fn material(app: &App, id: Entity) -> &StandardMaterial {
    let w = app.world();
    let handle = &w.get::<MeshMaterial3d<StandardMaterial>>(id).unwrap().0;
    w.resource::<Assets<StandardMaterial>>()
        .get(handle)
        .unwrap()
}

#[test]
fn occlusion_blends_one_lit_surface_without_repainting_neighbours() {
    let (mut app, hero) = harness();
    let inn = spawn(&mut app, Cover::town(vec3(0., 0., 4.), Vec3::splat(2.)));
    let neighbour = spawn(&mut app, Cover::town(vec3(-8., 0., 4.), Vec3::splat(2.)));
    let count = app.world().resource::<Assets<StandardMaterial>>().len();
    *app.world_mut().get_mut::<Hero>(hero).unwrap() = Hero::in_town(Vec2::ZERO);
    advance(&mut app, 70);
    let middle = material(&app, inn).base_color.alpha();
    assert!((0.60..0.70).contains(&middle));
    let mask = app.world().get::<Cover>(inn).unwrap().depth.unwrap();
    assert_eq!(app.world().get::<ChildOf>(mask).unwrap().parent(), inn);
    assert!(app.world().get::<MeshMaterial3d<Depth>>(mask).is_some());
    advance(&mut app, 90);
    let faded = material(&app, inn);
    assert_eq!(faded.alpha_mode, AlphaMode::Blend);
    assert!(!faded.unlit);
    assert!(app.world().get::<NotShadowCaster>(inn).is_some());
    assert!(app.world().get::<NotShadowCaster>(neighbour).is_none());
    assert!((0.25..=0.38).contains(&faded.base_color.alpha()));
    assert_eq!(app.world().get::<Cover>(inn).unwrap().depth, Some(mask));
    assert_eq!(material(&app, neighbour).alpha_mode, AlphaMode::Opaque);
    *app.world_mut().get_mut::<Hero>(hero).unwrap() = Hero::in_town(vec2(0., 8.));
    advance(&mut app, 110);
    assert!((material(&app, inn).base_color.alpha() - middle).abs() < 0.01);
    advance(&mut app, 130);
    assert_eq!(material(&app, inn).alpha_mode, AlphaMode::Opaque);
    assert!(app.world().get_entity(mask).is_err());
    assert!(app.world().get::<NotShadowCaster>(inn).is_none());
    assert_eq!(
        app.world().resource::<Assets<StandardMaterial>>().len(),
        count
    );
}

#[test]
fn occlusion_resets_on_maps_and_switches_at_camera_cuts() {
    let (mut app, hero) = harness();
    let inn = spawn(&mut app, Cover::town(vec3(8., 0., 4.), Vec3::splat(2.)));
    let r = Region::Chama;
    let shed = spawn(
        &mut app,
        Cover::field(r, vec3(22., 1.5, 92.), vec3(2.4, 1.5, 2.)),
    );
    app.world_mut().entity_mut(shed).insert(FieldTriangles(42));
    advance(&mut app, 180);
    assert_eq!(material(&app, inn).alpha_mode, AlphaMode::Blend);
    app.world_mut().get_mut::<Visit>(hero).unwrap().scene = Scene::Field(r);
    app.world_mut()
        .get_mut::<Hero>(hero)
        .unwrap()
        .reset_to(Hero::field(r, vec2(22., 89.)));
    advance(&mut app, 0);
    assert_eq!(material(&app, inn).alpha_mode, AlphaMode::Opaque);
    assert!((material(&app, shed).base_color.alpha() - OPACITY).abs() < 0.01);
    let mask = app.world().get::<Cover>(shed).unwrap().depth.unwrap();
    assert_eq!(app.world().get::<FieldTriangles>(mask).unwrap().0, 42);
    for map in [true, false, true, false] {
        app.world_mut().get_mut::<Visit>(hero).unwrap().map = map;
        advance(&mut app, 0);
        assert_eq!(app.world().get::<Cover>(shed).unwrap().depth.is_none(), map);
        assert_eq!(material(&app, shed).alpha_mode == AlphaMode::Opaque, map);
    }
    app.world_mut().get_mut::<Visit>(hero).unwrap().scene = Scene::Court(0);
    advance(&mut app, 0);
    assert_eq!(material(&app, shed).alpha_mode, AlphaMode::Opaque);
}
