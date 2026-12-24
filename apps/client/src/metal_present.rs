//! Let Metal present with the render thread's Core Animation transaction.
//! wgpu-hal 30 reads this flag at drawable acquisition and waits until the
//! present command buffer is scheduled before calling drawable.present().
use bevy::{
    ecs::system::NonSendMarker,
    prelude::*,
    render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems},
    window::{Monitor, PresentMode, PrimaryWindow, RawHandleWrapper},
    winit::WINIT_WINDOWS,
};
use objc2::{MainThreadMarker, class, msg_send, rc::Retained, runtime::AnyObject};
use objc2_quartz_core::{CALayer, CAMetalLayer};
use raw_window_handle::RawWindowHandle;
use std::time::{Duration, Instant};

#[derive(Resource, Default)]
struct Transaction(bool);

pub(crate) fn install(app: &mut App) {
    app.sub_app_mut(RenderApp)
        .init_resource::<Transaction>()
        .add_systems(ExtractSchedule, configure)
        .add_systems(Render, flush.in_set(RenderSystems::Cleanup));
}

fn eligible(window: &Window, refresh: Option<u32>) -> bool {
    window.visible
        && window.present_mode == PresentMode::Fifo
        && refresh.is_some_and(|rate| rate >= 120_000)
}

#[derive(Default)]
struct Refresh {
    previous: Option<(Instant, Entity, bool)>,
    rate: Option<u32>,
}

impl Refresh {
    fn current(
        &mut self,
        now: Instant,
        entity: Entity,
        focused: bool,
        read: impl FnOnce() -> Option<u32>,
    ) -> Option<u32> {
        // Bevy keeps the same Monitor component when the mode of an existing
        // display changes. Avoid querying CoreGraphics on every frame.
        if self.previous.is_none_or(|(last, id, active)| {
            id != entity || active != focused || now.duration_since(last) >= Duration::from_secs(1)
        }) {
            self.rate = read();
            self.previous = Some((now, entity, focused));
        }
        self.rate
    }
}

type PrimaryHandle<'a> = (Entity, &'a Window, Ref<'a, RawHandleWrapper>);

// Extraction runs between render frames. No outstanding frame can be partway
// through reading the flag, even when the player toggles VSync or changes focus.
fn configure(
    _: NonSendMarker,
    mut transaction: ResMut<Transaction>,
    windows: Extract<Query<PrimaryHandle<'_>, With<PrimaryWindow>>>,
    mut refresh: Local<Refresh>,
    monitors: Extract<Query<&Monitor>>,
) {
    let Ok((id, window, handle)) = windows.single() else {
        transaction.0 = false;
        return;
    };
    let refresh = monitors.single().ok().and_then(|_| {
        refresh.current(Instant::now(), id, window.focused, || {
            WINIT_WINDOWS.with(|windows| {
                windows
                    .try_borrow()
                    .ok()?
                    .get_window(id)?
                    .current_monitor()?
                    .refresh_rate_millihertz()
            })
        })
    });
    // Configure the layer as soon as wgpu installs it. Switching between
    // presentation queues at the last frame of warmup can strand drawables.
    // Never switch just because the app lost focus.
    let enable = eligible(window, refresh) && (window.focused || transaction.0);
    if enable == transaction.0 && (!enable || !handle.is_changed()) {
        return;
    }
    let Some(marker) = MainThreadMarker::new() else {
        return;
    };
    let Some(layer) = metal_layer(&handle, marker) else {
        return;
    };
    // During extraction displaySyncEnabled still describes the last frame.
    // Use the requested mode. wgpu applies it before the next acquisition.
    // Leave both display sync and the drawable count to the backend.
    if layer.presentsWithTransaction() != enable {
        layer.setPresentsWithTransaction(enable);
        debug!("Metal transaction presentation: {enable}");
    }
    transaction.0 = enable;
}

fn metal_layer(handle: &RawHandleWrapper, _: MainThreadMarker) -> Option<Retained<CAMetalLayer>> {
    let RawWindowHandle::AppKit(handle) = handle.get_window_handle() else {
        return None;
    };
    // SAFETY: the live Bevy wrapper owns the AppKit window, the NSView is
    // borrowed only on the main thread, and -layer is a nullable CALayer.
    let root: Retained<CALayer> = unsafe {
        let view = handle.ns_view.cast::<AnyObject>().as_ref();
        let layer: Option<Retained<CALayer>> = msg_send![view, layer];
        layer?
    };
    // raw-window-metal reuses a CAMetalLayer or installs a direct sublayer.
    // Never create a second layer or guess among multiple Metal surfaces.
    let root = match root.downcast::<CAMetalLayer>() {
        Ok(layer) => return Some(layer),
        Err(root) => root,
    };
    // SAFETY: read the layer hierarchy on the main thread during extraction.
    let children = unsafe { root.sublayers() }?;
    let mut layers = children
        .iter()
        .filter_map(|layer| layer.downcast::<CAMetalLayer>().ok());
    let one = layers.next()?;
    layers.next().is_none().then_some(one)
}

// Like Bevy's render_system this must be exclusive. A normal parallel system
// could run on another worker and flush that thread's unrelated transaction.
fn flush(world: &mut World) {
    if world.resource::<Transaction>().0 {
        // SAFETY: +[CATransaction flush] has no arguments or return value.
        // The render thread has no AppKit event loop to do this for us.
        unsafe {
            let _: () = msg_send![class!(CATransaction), flush];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_follows_mode_changes_and_rechecks_on_focus() {
        let mut cache = Refresh::default();
        let id = Entity::PLACEHOLDER;
        let t = Instant::now();
        assert_eq!(cache.current(t, id, true, || Some(144_000)), Some(144_000));
        assert_eq!(cache.current(t, id, true, || unreachable!()), Some(144_000));
        let next = t + Duration::from_secs(1);
        assert_eq!(cache.current(next, id, true, || Some(60_000)), Some(60_000));
        assert_eq!(cache.current(next, id, false, || None), None);
        assert_eq!(
            cache.current(next, id, true, || Some(144_000)),
            Some(144_000)
        );
    }

    #[test]
    fn only_visible_fast_fifo_windows() {
        let mut window = Window {
            present_mode: PresentMode::Fifo,
            focused: true,
            visible: true,
            ..default()
        };
        assert!(eligible(&window, Some(144_000)));
        assert!(!eligible(&window, None));
        assert!(!eligible(&window, Some(60_000)));
        window.visible = false;
        assert!(!eligible(&window, Some(144_000)));
        window.visible = true;
        window.present_mode = PresentMode::AutoNoVsync;
        assert!(!eligible(&window, Some(144_000)));
    }
}
