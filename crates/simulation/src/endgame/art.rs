//! Faceted terraces and mechanic cues use the same local coordinates as the simulation.
use super::{arena::*, *};
use crate::{
    character::LocalPlayer,
    court::geometry::{Stonework, polar},
    scene::{Arenas, Scene},
    town::Visit,
};
use avian3d::prelude::{Collider, RigidBody};
use std::f32::consts::{FRAC_PI_4, TAU};

pub fn colliders(mut cmd: Commands) {
    for t in Trial::ALL {
        let r = t.radius();
        let mut block = |p: Vec3, s: Vec3| {
            cmd.spawn((
                RigidBody::Static,
                Collider::cuboid(s.x, s.y, s.z),
                Transform::from_translation(p + t.origin()),
            ));
        };
        block(vec3(0., -0.5, 0.), vec3(2. * r, 1., 2. * r));
        for sign in [-1., 1.] {
            block(vec3(sign * (r + 0.5), 4., 0.), vec3(1., 12., 2. * r + 2.));
            block(vec3(0., 4., sign * (r + 0.5)), vec3(2. * r, 12., 1.));
        }
    }
}
#[cfg(not(headless))]
include!("art_desktop.rs");
