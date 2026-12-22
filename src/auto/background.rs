//! Real-window check. Leave the caller's focus alone, including at shutdown.
//! Read the native window on the event-loop thread. A request to minimize
//! (or an occluded notification) is not proof that the window was minimized.
use super::Pilot;
use crate::{
    character::LocalPlayer,
    input::InputQueue,
    inventory::{Bag, Item, Stack},
    movement::Hero,
    progression::Progress,
    scene::{Arenas, Region, Scene},
    town::Visit,
};
use bevy::{
    ecs::system::NonSendMarker,
    prelude::*,
    window::PrimaryWindow,
    winit::{UpdateMode, WINIT_WINDOWS, WinitSettings},
};
use std::time::{Duration, Instant};

pub(crate) fn install(app: &mut App) {
    let launch = Instant::now();
    app.add_systems(Update, move |mut exit: MessageWriter<AppExit>| {
        if launch.elapsed() > Duration::from_secs(45) {
            eprintln!("auto background FAIL timeout during warmup or sampling");
            exit.write(AppExit::error());
        }
    })
    .add_systems(
        PostUpdate,
        sample.run_if(not(resource_exists::<crate::loading::Loading>)),
    );
}

#[derive(Debug, Clone, Copy)]
enum Phase {
    Manual,
    Hunting,
    Minimized,
    Stopped,
}

struct Trial {
    phase: Phase,
    started: Instant,
    idle: UpdateMode,
    baseline: Option<Reading>,
    frames: u32,
}

#[derive(Clone, Copy)]
struct Reading {
    at: Instant,
    focused: bool,
    fixed: u64,
    combat: u64,
    ticks: u64,
}

fn sample(
    _main_thread: NonSendMarker,
    mut trial: Local<Option<Trial>>,
    primary: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    settings: Res<WinitSettings>,
    clock: Res<Time<Fixed>>,
    input: Res<InputQueue>,
    mut arenas: ResMut<Arenas>,
    actor: Single<(&mut Hero, &mut Visit, &mut Bag, &mut Progress, &mut Pilot), With<LocalPlayer>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (mut hero, mut visit, mut bag, mut progress, mut pilot) = actor.into_inner();
    let (id, mut window) = primary.into_inner();
    let Some(test) = trial.as_mut() else {
        visit.scene = Scene::Field(Region::Chama);
        arenas.get_mut(visit.scene);
        *progress = Progress {
            level: 5,
            ..default()
        };
        hero.reset_to(Hero::field(Region::Chama, vec2(-17., 38.)));
        hero.combat.life = progress.stats().max_life;
        *bag = Bag {
            quick: Item::Jinchuang,
            auto: 40,
            ..default()
        };
        bag.grant(45, &[Stack::new(Item::Jinchuang, 12)]).unwrap();
        *trial = Some(Trial {
            phase: Phase::Manual,
            started: Instant::now(),
            idle: settings.unfocused_mode,
            baseline: None,
            frames: 0,
        });
        return;
    };

    let Some((focused, minimized)) = WINIT_WINDOWS.with_borrow(|windows| {
        let native = windows.get_window(id)?;
        Some((native.has_focus(), native.is_minimized()?))
    }) else {
        eprintln!("auto background FAIL native window or minimization state unavailable");
        exit.write(AppExit::error());
        return;
    };
    let phase = test.phase;
    let automatic = matches!(phase, Phase::Hunting | Phase::Minimized);
    let expect_minimized = matches!(phase, Phase::Minimized | Phase::Stopped);
    if test.started.elapsed() > Duration::from_secs(18) || pilot.enabled() != automatic {
        eprintln!(
            "auto background FAIL {phase:?} native_focus={focused} bevy_focus={} minimized={minimized} paused={} status={}",
            window.focused,
            input.paused,
            pilot.status()
        );
        exit.write(AppExit::error());
        return;
    }
    // Window notifications are asynchronous. Only count uninterrupted
    // intervals with matching native and Bevy focus states.
    if window.focused != focused || expect_minimized != minimized || minimized && focused {
        test.baseline = None;
        return;
    }
    let now = Reading {
        at: Instant::now(),
        focused,
        fixed: (clock.elapsed().as_nanos() / clock.timestep().as_nanos()) as u64,
        combat: hero.combat.tick,
        ticks: pilot.stats.ticks,
    };
    if test.baseline.is_none_or(|r| r.focused != focused) {
        eprintln!(
            "auto background begin {phase:?} focused={focused} minimized={minimized} mode={:?}",
            settings.unfocused_mode
        );
        test.baseline = Some(now);
        test.frames = 0;
        return;
    }
    test.frames += 1;
    let start = test.baseline.unwrap();
    let seconds = (now.at - start.at).as_secs_f64();
    if seconds < if automatic { 3. } else { 1. } {
        return;
    }
    let fixed = now.fixed - start.fixed;
    let combat = now.combat - start.combat;
    let ticks = now.ticks - start.ticks;
    let paused = !automatic && !focused;
    let hz = fixed as f64 / seconds;
    let ok = input.paused == paused
        && fixed > 0
        && (combat == 0) == paused
        && if automatic {
            ticks == fixed && (50.0..=66.0).contains(&hz)
        } else {
            ticks == 0 && settings.unfocused_mode == test.idle
        };
    eprintln!(
        "auto background {phase:?} ok={ok} focused={focused} minimized={minimized} paused={} wall_s={seconds:.3} fps={:.1} fixed={fixed} hz={hz:.2} combat={combat} auto={ticks} kills={} xp={} status={}",
        input.paused,
        f64::from(test.frames) / seconds,
        pilot.stats.kills,
        pilot.stats.xp,
        pilot.status()
    );
    if !ok {
        exit.write(AppExit::error());
        return;
    }
    test.baseline = None;
    test.phase = match phase {
        Phase::Manual => {
            pilot.toggle();
            Phase::Hunting
        }
        Phase::Hunting => {
            window.set_minimized(true);
            Phase::Minimized
        }
        Phase::Minimized => {
            pilot.toggle();
            // Include the first fixed step after the stop request.
            test.baseline = Some(now);
            test.frames = 0;
            Phase::Stopped
        }
        Phase::Stopped => {
            eprintln!(
                "auto background PASS wall_s={:.3}",
                test.started.elapsed().as_secs_f64()
            );
            exit.write(AppExit::Success);
            return;
        }
    };
}
