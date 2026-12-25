use avian3d::prelude::*;
#[cfg(not(headless))]
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

const SIDES: f32 = 9.;
const NORTH: f32 = -6.2;
const SOUTH: f32 = 7.8;
const DECKS: [(f32, f32); 2] = [(-5.35, 1.), (5.35, 2.15)];
const WIDTH: f32 = 4.4;
const DEPTH: f32 = 4.;
const Z: f32 = NORTH + DEPTH * 0.5;

pub fn colliders(mut cmd: Commands) {
    let mut block = |x, y, z, w, h, d| {
        cmd.spawn((
            RigidBody::Static,
            Collider::cuboid(w, h, d),
            Transform::from_xyz(x, y, z),
        ));
    };
    block(0., -0.5, 0.8, 18., 1., 14.);
    for x in [-SIDES - 0.5, SIDES + 0.5] {
        block(x, 4., 0.8, 1., 10., 16.);
    }
    for z in [NORTH - 0.5, SOUTH + 0.5] {
        block(0., 4., z, 18., 10., 1.);
    }
    for (x, h) in DECKS {
        block(x, h * 0.5, Z, WIDTH, h, DEPTH);
    }
}

pub(crate) fn height(p: Vec2) -> f32 {
    DECKS
        .iter()
        .find(|(x, _)| (p.x - x).abs() <= WIDTH / 2. && (p.y - Z).abs() <= DEPTH / 2.)
        .map_or(0., |&(_, h)| h)
}

pub(crate) mod geometry;
use geometry::{Stonework, polar};
use std::f32::consts::{FRAC_PI_2, TAU};

const INK: u32 = 0x233348;
const BLUE: u32 = 0x37566b;
const BRASS: u32 = 0xe5aa56;
const WOOD: u32 = 0x6e332d;
const RED: u32 = 0xbb4830;
const JADE: u32 = 0x36777a;

#[cfg(not(headless))]
include!("court_desktop.rs");
