//! Local yaw for the character sheet. Never rotate the hero in the world.
use super::{Page, Panels};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use std::f32::consts::TAU;

#[derive(Component)]
#[require(RelativeCursorPosition)]
pub(super) struct SpinArea;

#[derive(Resource, Default, PartialEq)]
pub(super) struct Spin {
    pub radians: f32,
}

pub(super) fn drag(
    panels: Res<Panels>,
    window: Single<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    area: Query<(Entity, &RelativeCursorPosition), With<SpinArea>>,
    mut previous: Local<Option<(Entity, f32)>>,
    mut spin: ResMut<Spin>,
) {
    let last = previous.take();
    if panels.page != Some(Page::Character) {
        spin.set_if_neq(Spin::default());
        return;
    }
    let held = mouse.pressed(MouseButton::Left);
    if !window.focused || !(held || mouse.just_released(MouseButton::Left)) {
        return;
    }
    let Ok((entity, cursor)) = area.single() else {
        return;
    };
    let Some(pos) = cursor.normalized else {
        return;
    };
    // Only the initial press must be inside. One panel width turns the model
    // once, even when the pointer moves beyond its edge or the DPI differs.
    if mouse.just_pressed(MouseButton::Left) {
        if !cursor.cursor_over {
            return;
        }
    } else {
        let Some((id, x)) = last else { return };
        if id != entity {
            return; // Layout changed during the drag.
        }
        if x != pos.x {
            spin.radians = (spin.radians + (pos.x - x) * TAU).rem_euclid(TAU);
        }
    }
    if held {
        *previous = Some((entity, pos.x));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<Spin>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(Panels {
                page: Some(Page::Character),
                ..default()
            })
            .add_systems(PreUpdate, drag);
        app.world_mut().spawn(Window::default());
        app.world_mut().spawn(SpinArea);
        app
    }

    fn sample(app: &mut App, cursor: Option<Vec2>, held: bool, turns: f32) {
        let world = app.world_mut();
        *world
            .query::<&mut RelativeCursorPosition>()
            .single_mut(world)
            .unwrap() = RelativeCursorPosition {
            normalized: cursor,
            cursor_over: cursor.is_some_and(|p| p.abs().max_element() <= 0.5),
        };
        let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        if held {
            mouse.press(MouseButton::Left);
        } else {
            mouse.release(MouseButton::Left);
        }
        app.update();
        assert!((app.world().resource::<Spin>().radians - turns * TAU).abs() < 1e-5);
    }

    #[test]
    fn drag_starts_inside_tracks_horizontal_motion_and_holds_on_release() {
        let mut app = app();
        sample(&mut app, Some(vec2(-0.6, 0.)), true, 0.);
        sample(&mut app, Some(Vec2::ZERO), true, 0.);
        sample(&mut app, Some(Vec2::ZERO), false, 0.);
        sample(&mut app, Some(vec2(0.25, 0.)), true, 0.);
        sample(&mut app, Some(vec2(0.25, 0.4)), true, 0.);
        sample(&mut app, Some(vec2(0.75, 0.4)), true, 0.5);
        sample(&mut app, Some(vec2(0.5, 0.)), false, 0.25);
        sample(&mut app, Some(Vec2::ZERO), false, 0.25);
        sample(&mut app, Some(Vec2::ZERO), true, 0.25);
        sample(&mut app, Some(vec2(-0.5, 0.)), true, 0.75);
    }

    #[test]
    fn lost_cursor_focus_and_page_switch_cancel_capture() {
        let mut app = app();
        sample(&mut app, Some(Vec2::ZERO), true, 0.);
        sample(&mut app, None, true, 0.);
        sample(&mut app, Some(vec2(0.25, 0.)), true, 0.);
        sample(&mut app, Some(Vec2::ZERO), false, 0.);
        sample(&mut app, Some(Vec2::ZERO), true, 0.);
        sample(&mut app, Some(vec2(0.25, 0.)), true, 0.25);
        let world = app.world_mut();
        let old = world
            .query_filtered::<Entity, With<SpinArea>>()
            .single(world)
            .unwrap();
        world.despawn(old);
        world.spawn(SpinArea);
        sample(&mut app, Some(Vec2::ZERO), true, 0.25);
        sample(&mut app, Some(Vec2::ZERO), false, 0.25);
        sample(&mut app, Some(vec2(0.25, 0.)), true, 0.25);
        for focused in [false, true] {
            let w = app.world_mut();
            w.query::<&mut Window>().single_mut(w).unwrap().focused = focused;
            sample(&mut app, Some(Vec2::ZERO), true, 0.25);
        }
        app.world_mut().resource_mut::<Panels>().page = Some(Page::Skills);
        sample(&mut app, Some(Vec2::ZERO), true, 0.);
        app.world_mut().resource_mut::<Panels>().page = Some(Page::Character);
        sample(&mut app, Some(vec2(0.25, 0.)), true, 0.);
    }
}
