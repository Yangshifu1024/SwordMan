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
        Region::{self, Gorge, Palace, Sun},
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

// Keep the original king and sun-lord filenames. Capture paired attacks in
// the same encounter so the real recovery gap determines the next wind-up.
struct Encounter {
    region: Region,
    level: u16,
    hp: i32,
    attacks: &'static [(Pattern, &'static str)],
}

const fn encounter(
    region: Region,
    level: u16,
    hp: i32,
    attacks: &'static [(Pattern, &'static str)],
) -> Encounter {
    Encounter {
        region,
        level,
        hp,
        attacks,
    }
}

const ENCOUNTERS: &[Encounter] = &[
    encounter(Gorge, 30, 100, &[(Pattern::Split, "king")]),
    encounter(Gorge, 40, 61, &[(Pattern::Tide, "king")]),
    encounter(Gorge, 50, 27, &[(Pattern::Finish, "king")]),
    encounter(Palace, 140, 100, &[(Pattern::FlagLine, "puppeteer-flag")]),
    encounter(
        Palace,
        145,
        61,
        &[
            (Pattern::BellLeft, "puppeteer-left"),
            (Pattern::BellRight, "puppeteer-right"),
        ],
    ),
    encounter(
        Palace,
        150,
        27,
        &[
            (Pattern::Wheel, "puppeteer-wheel"),
            (Pattern::Outside, "puppeteer-outside"),
        ],
    ),
    // End in the Sun ruins to preserve the original defeat capture.
    encounter(Sun, 80, 100, &[(Pattern::Gate, "sun-lord")]),
    encounter(Sun, 90, 61, &[(Pattern::Wave, "sun-lord")]),
    encounter(Sun, 100, 27, &[(Pattern::Seal, "sun-lord")]),
];

#[derive(Default)]
struct Take {
    cut: usize,
    frames: usize,
    attack: usize,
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
    if take.cut == 2 * ENCOUNTERS.len() {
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
    let low = take.cut >= ENCOUNTERS.len();
    let encounter = &ENCOUNTERS[take.cut % ENCOUNTERS.len()];
    let (region, level, hp) = (encounter.region, encounter.level, encounter.hp);
    let (pattern, name) = encounter.attacks[take.attack];
    if take.frames == 0 {
        if take.cut == 0 {
            settings.quality = Quality {
                aa: Aa::Msaa4,
                shadows: Shadows::High,
            };
        } else if take.cut == ENCOUNTERS.len() {
            settings.quality = Quality {
                aa: Aa::Off,
                shadows: Shadows::Off,
            };
        }
        v.scene = Scene::Field(region);
        *p = Progress { level, ..default() };
        h.reset_to(Hero::field(
            region,
            region.boss_home().unwrap()
                + if region == Palace {
                    vec2(-1.3, 2.28)
                } else {
                    vec2(-0.5, 2.35)
                },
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
        "boss never resolved {pattern:?} at {region:?}, Lv.{level}"
    );
    let king = arenas
        .get(v.scene)
        .mobs
        .iter()
        .find(|m| m.kind.is_boss())
        .unwrap();
    // Legacy finishers follow a setup move. Both northern pairs must
    // chain in order, with no additional opener between commands.
    if region == Palace && king.windup > 0 {
        assert_eq!(king.sequence.pattern, pattern);
    }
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
        assert!(king.rest > 0, "{pattern:?} lost its recovery window");
        shot = Some("recovery");
        let next = take.attack + 1;
        if next < encounter.attacks.len() {
            take.attack = next;
            take.warned = false;
            take.landed = false;
        } else {
            *take = Take {
                cut: take.cut + 1,
                ..default()
            };
        }
    }
    if let Some(label) = shot {
        let q = if low { "low" } else { "high" };
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/{name}-{level}-{q}-{label}.png"
            )));
    }
}
