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
mod tests;
