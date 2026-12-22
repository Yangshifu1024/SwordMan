//! Isolated quality and timing check. Reset the encounter for each starting
//! life threshold, then capture the real telegraphed strike and recovery.
use super::Pattern;
use crate::{
    character::LocalPlayer,
    enemy::Arena,
    movement::Hero,
    progression::Progress,
    scene::{
        Arenas,
        Region::{Gorge, Sun},
        Scene,
    },
    settings::{Aa, Quality, Settings, Shadows},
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
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}

#[derive(Default)]
struct Take {
    cut: usize,
    frames: usize,
    warned: bool,
    landed: bool,
    tail: usize,
}

fn advance(
    mut take: Local<Take>,
    mut cmd: Commands,
    mut settings: ResMut<Settings>,
    mut arenas: ResMut<Arenas>,
    local: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    if take.cut == 12 {
        take.tail += 1;
        if take.tail == 1 {
            local.into_inner().0.combat.life = 0;
        }
        if take.tail == 4 {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/king-defeat.png"));
        }
        if take.tail > 10 && pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    let (mut h, mut v, mut p) = local.into_inner();
    let low = take.cut >= 6;
    let phase = take.cut % 3;
    let (region, name, shots) = if take.cut % 6 < 3 {
        (
            Gorge,
            "king",
            [
                (30, 100, Pattern::Split),
                (40, 61, Pattern::Tide),
                (50, 27, Pattern::Finish),
            ],
        )
    } else {
        (
            Sun,
            "sun-lord",
            [
                (80, 100, Pattern::Gate),
                (90, 61, Pattern::Wave),
                (100, 27, Pattern::Seal),
            ],
        )
    };
    let (level, hp, pattern) = shots[phase];
    if take.frames == 0 {
        if take.cut == 6 {
            settings.quality = Quality {
                aa: Aa::Off,
                shadows: Shadows::Off,
            };
        }
        v.scene = Scene::Field(region);
        *p = Progress { level, ..default() };
        h.reset_to(Hero::field(
            region,
            region.boss_home().unwrap() + vec2(-0.5, 2.35),
        ));
        h.combat.life = p.stats().max_life;
        let mut arena = Arena::wild(region);
        let king = arena.mobs.iter_mut().find(|m| m.kind.is_boss()).unwrap();
        king.hp = king.max * hp / 100;
        *arenas.get_mut(v.scene) = arena;
    }
    take.frames += 1;
    assert!(
        take.frames < 450,
        "boss never resolved the requested pattern"
    );
    let king = arenas
        .get(v.scene)
        .mobs
        .iter()
        .find(|m| m.kind.is_boss())
        .unwrap();
    if king.sequence.pattern != pattern {
        return;
    }
    let mut shot = None;
    if !take.warned && king.windup > 0 && king.windup <= king.charge() / 2 {
        take.warned = true;
        shot = Some("warning");
    } else if !take.landed && king.slash > 0 {
        assert!(take.warned);
        take.landed = true;
        shot = Some("impact");
    } else if take.landed && king.slash == 0 {
        *take = Take {
            cut: take.cut + 1,
            ..default()
        };
    }
    if let Some(label) = shot {
        let q = if low { "low" } else { "high" };
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/{name}-{level}-{q}-{label}.png"
            )));
    }
}
