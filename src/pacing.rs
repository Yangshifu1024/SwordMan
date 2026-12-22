//! Pace game updates through winit, preserving independent fixed physics ticks.
use crate::settings::Settings;
use bevy::{
    prelude::*,
    time::{TimeSystems, TimeUpdateStrategy},
    winit::{UpdateMode, WinitSettings},
};
use std::time::{Duration, Instant};

pub fn install(app: &mut App) {
    app.add_systems(First, pace.before(TimeSystems));
}

fn pace(
    options: Res<Settings>,
    mut settings: ResMut<WinitSettings>,
    mut clock: ResMut<TimeUpdateStrategy>,
) {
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
