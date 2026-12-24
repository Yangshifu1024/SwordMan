//! Isolated HUD and map captures. The actor and boss use the ordinary
//! encounter, camera and input systems; no local character is loaded.
use crate::{
    character::LocalPlayer,
    movement::Hero,
    progression::Progress,
    save::Profile,
    scene::{Arenas, Region, Scene},
    town::Visit,
    waypoints::{Discovery, Travel},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};

pub(crate) fn install(app: &mut App) {
    let mut travel = Travel::for_tour();
    travel.restore(&Profile {
        progress: Progress {
            level: crate::progression::MAX_LEVEL,
            ..default()
        },
        discovery: Discovery::tour(),
        quests: crate::quests::Quests::tour(),
        ..default()
    });
    app.insert_resource(travel)
        .insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .init_resource::<crate::demo::Recording>()
        .add_systems(
            PreUpdate,
            show.after(bevy::input::InputSystems)
                .before(super::navigate)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}

fn show(
    mut frame: Local<usize>,
    mut cmd: Commands,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut arenas: ResMut<Arenas>,
    local: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(region) = Region::ALL
        .into_iter()
        .filter(|r| r.expanded())
        .nth(*frame / 48)
    else {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    };
    let (mut hero, mut visit, mut progress) = local.into_inner();
    let n = *frame % 48;
    *frame += 1;
    keys.reset_all();
    let scene = Scene::Field(region);
    let m = arenas
        .get_mut(scene)
        .mobs
        .iter_mut()
        .find(|m| m.kind.is_leader())
        .unwrap();
    match n {
        0 => {
            let den = m.home.unwrap().pos;
            let feet = (0..16)
                .map(|i| {
                    den + Vec2::Y.rotate(Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.))
                        * 2.8
                })
                .find(|&p| {
                    region.walkable(p)
                        && region.clear_line(p, den)
                        && crate::terrain::same_bank(region, den, p)
                })
                .unwrap();
            *visit = Visit { scene, ..default() };
            *progress = Progress {
                level: m.level,
                ..default()
            };
            hero.reset_to(Hero::field(region, feet));
            hero.combat.life = progress.stats().max_life;
            m.hp = m.max * 45 / 100;
        }
        31 => keys.press(KeyCode::KeyM),
        39 => {
            // Reproduce an existing cooldown while both charts are paused.
            m.hp = 0;
            m.home.as_mut().unwrap().wait = 193 * 60;
            keys.press(KeyCode::Tab);
        }
        _ => {}
    }
    if let Some(label) = match n {
        24 => Some("duel"),
        36 => Some("area"),
        44 => Some("world"),
        _ => None,
    } {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/leader-{region:?}-{label}.png"
            )));
    }
}
