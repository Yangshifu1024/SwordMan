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
use std::time::Duration;
use web_time::{Instant, SystemTime};

pub fn install(app: &mut App) {
    app.init_non_send::<SleepInhibitor>()
        .add_systems(First, pace.before(TimeSystems));
}

#[derive(Default)]
struct SleepInhibitor(Option<SleepGuard>);

#[cfg(target_os = "windows")]
unsafe extern "system" {
    fn SetThreadExecutionState(esFlags: u32) -> u32;
}

#[cfg(target_os = "windows")]
struct SleepGuard;

#[cfg(target_os = "windows")]
impl SleepGuard {
    fn acquire() -> Self {
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
        // SAFETY: Thread-local Win32 power flag with no pointer operands; NonSend keeps acquire/drop on main thread.
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        }
        Self
    }
}

#[cfg(target_os = "windows")]
impl Drop for SleepGuard {
    fn drop(&mut self) {
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        // SAFETY: Restores default idle sleep behavior on the same main thread.
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

#[cfg(target_os = "macos")]
struct SleepGuard(Option<objc2::rc::Retained<objc2::runtime::AnyObject>>);

#[cfg(target_os = "macos")]
impl SleepGuard {
    fn acquire() -> Self {
        use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
        // NSActivityIdleSystemSleepDisabled | NSActivityUserInitiatedAllowingIdleDisplaySleep
        const OPTIONS: u64 = (1 << 20) | 0x00EF_FFFF;
        // SAFETY: Foundation NSProcessInfo activity assertion with valid UTF-8 C string.
        let token = unsafe {
            let info: Option<Retained<AnyObject>> = msg_send![class!(NSProcessInfo), processInfo];
            let reason: Option<Retained<AnyObject>> = msg_send![
                class!(NSString),
                stringWithUTF8String: c"SwordMan Auto Hunt".as_ptr()
            ];
            match (info, reason) {
                (Some(info), Some(reason)) => msg_send![
                    &*info,
                    beginActivityWithOptions: OPTIONS,
                    reason: &*reason
                ],
                _ => None,
            }
        };
        Self(token)
    }
}

#[cfg(target_os = "macos")]
impl Drop for SleepGuard {
    fn drop(&mut self) {
        use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
        if let Some(token) = self.0.take() {
            // SAFETY: Ends the NSProcessInfo activity token acquired in SleepGuard::acquire.
            unsafe {
                let info: Option<Retained<AnyObject>> =
                    msg_send![class!(NSProcessInfo), processInfo];
                if let Some(info) = info {
                    let _: () = msg_send![&*info, endActivity: &*token];
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
struct SleepGuard(Option<std::process::Child>);

#[cfg(target_os = "linux")]
impl SleepGuard {
    fn acquire() -> Self {
        use std::process::{Command, Stdio};
        let child = Command::new("systemd-inhibit")
            .args([
                "--what=idle:sleep",
                "--who=青墨行",
                "--why=自动挂机或托管巡猎中",
                "--mode=block",
                "cat",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok();
        Self(child)
    }
}

#[cfg(target_os = "linux")]
impl Drop for SleepGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            drop(child.stdin.take());
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
struct SleepGuard;

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
impl SleepGuard {
    fn acquire() -> Self {
        Self
    }
}

// Instant can exclude machine sleep on macOS. This clock only vetoes
// catch-up. Never use it to advance simulation, rewards or session time.
#[derive(Resource, Default)]
pub(crate) struct WakeGuard(pub Option<SystemTime>);

/// Run after the wall clock update, before Bevy banks the virtual delta
/// for FixedUpdate. Sleeping must not award even a clamped catch-up tick.
pub(crate) fn skip_sleep(
    wall: Res<Time<Real>>,
    strategy: Res<TimeUpdateStrategy>,
    mut guard: ResMut<WakeGuard>,
    mut clock: ResMut<Time<Virtual>>,
    mut pilot: Query<&mut Pilot, With<LocalPlayer>>,
    halt: Option<ResMut<Halt>>,
) {
    const LIMIT: Duration = Duration::from_secs(1);
    let suspended = if matches!(*strategy, TimeUpdateStrategy::ManualDuration(_)) {
        // Fixed-duration replays are independent of host time.
        guard.0 = None;
        false
    } else {
        let now = SystemTime::now();
        guard
            .0
            .replace(now)
            .is_some_and(|previous| now.duration_since(previous).is_ok_and(|d| d > LIMIT))
    };
    if !suspended && wall.delta() <= LIMIT {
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
    (pilot, net): (
        Query<&Pilot, With<LocalPlayer>>,
        Option<Res<crate::multiplayer::Network>>,
    ),
    mut inhibitor: NonSendMut<SleepInhibitor>,
    mut previous: Local<Option<UpdateMode>>,
) {
    let active_afk = pilot.single().is_ok_and(Pilot::enabled)
        || net
            .as_deref()
            .is_some_and(crate::multiplayer::Network::hosting);
    // The 60 Hz simulation keeps its own clock. Group about four fixed
    // steps per redraw while unfocused and restore the original winit mode.
    if active_afk {
        if previous.is_none() {
            *previous = Some(settings.unfocused_mode);
            settings.unfocused_mode =
                UpdateMode::reactive_low_power(Duration::from_secs_f64(1. / 15.));
        }
    } else if let Some(mode) = previous.take() {
        settings.unfocused_mode = mode;
    }
    let prevent_sleep = active_afk && !matches!(*clock, TimeUpdateStrategy::ManualDuration(_));
    if prevent_sleep {
        if inhibitor.0.is_none() {
            inhibitor.0 = Some(SleepGuard::acquire());
        }
    } else {
        inhibitor.0 = None;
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
