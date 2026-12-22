//! Isolated real-render field regression. Every camera cut resets interpolation.
use crate::{
    character::LocalPlayer,
    movement::Hero,
    progression::Progress,
    scene::{Arenas, Region::*, Scene},
    town::Visit,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
pub fn install(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .init_resource::<crate::demo::Recording>()
        .add_systems(
            PreUpdate,
            advance
                .after(bevy::input::InputSystems)
                .before(crate::panels::input)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}
fn advance(
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut cmd: Commands,
    mut arenas: ResMut<Arenas>,
    local: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (mut h, mut v, mut p) = local.into_inner();
    *frame += 1;
    let n = *frame;
    keys.reset_all();
    let route = [
        (1, Chama, -20., 49., 1),
        (41, Chama, -25., 134., 10),
        (60, Chama, 4., 205., 15),
        (80, Pine, -6., 37., 20),
        (100, Reed, 22., 60., 30),
        (120, Gorge, 6., 219., 50),
        (150, Chama, 5., 193., 200),
        // See the same tea shed between the camera and the hero, then behind them.
        (180, Chama, 22., 89., 10),
        (192, Chama, 22., 95., 10),
    ];
    for (start, r, x, z, level) in route {
        if n == start {
            v.scene = Scene::Field(r);
            v.map = false;
            let arena = arenas.get_mut(v.scene);
            if arena.wild.is_none() {
                *arena = crate::enemy::Arena::wild(r);
            }
            *p = Progress {
                level,
                enhancement: (level / 2) as u8,
                ..default()
            };
            h.reset_to(Hero::field(r, vec2(x, z)));
            h.combat.life = p.stats().max_life;
        }
    }
    if n == 26 || n == 33 {
        keys.press(KeyCode::KeyM);
    }
    if (7..=20).contains(&n) || (134..=142).contains(&n) {
        keys.press(KeyCode::KeyJ);
    }
    if n == 151 {
        keys.press(KeyCode::KeyK);
    }
    if matches!(
        n,
        5 | 17 | 30 | 48 | 68 | 87 | 109 | 130 | 158 | 172 | 187 | 199
    ) {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/field-{n}.png")));
    }
    if n >= 208 && pending.is_empty() {
        exit.write(AppExit::Success);
    }
}
