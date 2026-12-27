use super::*;
use crate::{
    character::CharacterId, multiplayer::Other, progression::Progress, tests::explore_frustum,
};

#[test]
fn widening_viewport_resumes_visible_remote_animation_beyond_24_metres() {
    let mut app = App::new();
    app.init_resource::<Time>()
        .init_resource::<Time<Fixed>>()
        .add_systems(Update, pose);
    let world = app.world_mut();
    world.spawn((
        LocalPlayer,
        Hero::default(),
        Progress::default(),
        Visit::start(),
    ));
    let camera = world.spawn((WorldCamera, explore_frustum(1600.))).id();
    let owner = world
        .spawn((
            Kestrel {
                kind: AvatarKind::Kestrel,
            },
            Transform::default(),
            Other {
                id: CharacterId(2),
                hero: Hero::at(Scene::default(), vec2(25., 0.)),
                progress: default(),
                tassel: false,
                ornament: None,
                timeline: default(),
            },
        ))
        .id();
    let layers = [1, 2].map(|index| Layer {
        clips: [AnimationNodeIndex::new(index)].into(),
        weights: vec![1.],
        current: 0,
    });
    let rig = world
        .spawn((
            Rig {
                owner,
                kind: AvatarKind::Kestrel,
                layers,
            },
            AnimationPlayer::default(),
        ))
        .id();
    for (width, expected) in [(1600., 0), (3200., 2)] {
        app.world_mut()
            .entity_mut(camera)
            .insert(explore_frustum(width));
        app.update();
        let player = app.world().get::<AnimationPlayer>(rig).unwrap();
        assert_eq!(player.playing_animations().count(), expected);
    }
}
