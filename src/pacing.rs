//! Pace game updates through winit, preserving independent fixed physics ticks.
use crate::{
    auto::{Halt, Pilot},
    character::LocalPlayer,
    settings::Settings,
};
use bevy::{
    prelude::*,
    time::{TimeSystems, TimeUpdateStrategy},
    winit::{UpdateMode, WinitSettings},
};
use std::time::{Duration, Instant};

pub fn install(app: &mut App) {
    app.add_systems(First, pace.before(TimeSystems));
}

/// Run after the wall clock update, before Bevy banks the virtual delta
/// for FixedUpdate. Sleeping must not award even a clamped catch-up tick.
pub(crate) fn skip_sleep(
    wall: Res<Time<Real>>,
    mut clock: ResMut<Time<Virtual>>,
    mut pilot: Query<&mut Pilot, With<LocalPlayer>>,
    halt: Option<ResMut<Halt>>,
) {
    if wall.delta() <= Duration::from_secs(1) {
        return;
    }
    if let Ok(mut pilot) = pilot.single_mut()
        && pilot.enabled()
    {
        clock.advance_by(Duration::ZERO);
        pilot.stop("游戏挂起，自动挂机已暂停");
        if let Some(mut halt) = halt {
            halt.0 = true;
        }
    }
}

fn pace(
    options: Res<Settings>,
    mut settings: ResMut<WinitSettings>,
    mut clock: ResMut<TimeUpdateStrategy>,
    pilot: Query<&Pilot, With<LocalPlayer>>,
    mut previous: Local<Option<UpdateMode>>,
) {
    // The 60 Hz simulation keeps its own clock. Group about four fixed
    // steps per redraw while unfocused and restore the original winit mode.
    if pilot.single().is_ok_and(Pilot::enabled) {
        if previous.is_none() {
            *previous = Some(settings.unfocused_mode);
            settings.unfocused_mode =
                UpdateMode::reactive_low_power(Duration::from_secs_f64(1. / 15.));
        }
    } else if let Some(mode) = previous.take() {
        settings.unfocused_mode = mode;
    }
    if options.is_changed() {
        settings.focused_mode = UpdateMode::Reactive {
            wait: Duration::from_secs_f64(1. / f64::from(options.fps_limit)),
            react_to_device_events: false,
            react_to_user_events: false,
            react_to_window_events: false,
        };
    }
    if matches!(
        *clock,
        TimeUpdateStrategy::Automatic | TimeUpdateStrategy::ManualInstant(_)
    ) {
        *clock = TimeUpdateStrategy::ManualInstant(Instant::now());
    }
}
