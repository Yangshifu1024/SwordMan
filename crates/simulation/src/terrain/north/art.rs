//! Tall silhouettes are always individual Lot meshes. Only low details,
//! tracks and painted stonework are batched into the ground.
use crate::{
    terrain::{Kind::*, Lot, Region, Stonework, at, polar, y},
    town::buildings::{lamp, roof},
};
use bevy::prelude::*;
use std::f32::consts::TAU;

const GOLD: u32 = 0xe7b365;
const BRONZE: u32 = 0x997044;
const INK: u32 = 0x1f3048;
const SNOW: u32 = 0xe2eef1;
const FIR: u32 = 0x1a4851;
const BEAM: u32 = 0x533538;

fn winter_pine(s: &mut Stonework, p: Vec3, h: f32) {
    s.taper(p - y(0.08), p + y(h * 0.93), 0.38, 0.09, 6, BEAM);
    for (i, (t, span)) in [(0.22, 0.32), (0.45, 0.26), (0.67, 0.19)]
        .into_iter()
        .enumerate()
    {
        let base = p + y(h * t);
        let tip = base + y(h * 0.34) + at(h * 0.033, 0.);
        let ring = |k: usize| {
            let angle = (k % 7) as f32 * TAU / 7. + i as f32 * 1.7;
            base + polar(angle) * span * h + y(0.19 * (3. * angle).sin())
        };
        for k in 0..7 {
            let a = ring(k);
            let b = ring(k + 1);
            s.up([a, tip, b], [FIR, 0x204151, 0x1d3e48][(k + i) % 3]);
            let frost = |v: Vec3, t| v.lerp(tip, t) + y(0.033);
            let edge = frost(a.lerp(b, 0.36), if k % 2 == 0 { 0.12 } else { 0.23 });
            let cap = tip + y(0.033);
            let color = [SNOW, 0xb5cfdf, 0xc9dde3][(k + i) % 3];
            s.up([frost(a, 0.33), edge, cap], color);
            s.up([edge, frost(b, 0.33), cap], color);
        }
    }
}

fn obelisk(s: &mut Stonework, p: Vec3, w: f32, h: f32, stone: bool) {
    if stone {
        for (dy, span, color) in [
            (0.13, w, INK),
            (0.33, w * 0.93, BRONZE),
            (0.52, w * 0.8, INK),
        ] {
            s.block(p + y(dy), vec3(span, 0.22, span), color);
        }
    }
    for i in 0..4 {
        let dir = polar(TAU * i as f32 / 3. + 0.42);
        let base = if i == 0 { p } else { p + dir * w * 0.31 };
        let tip = if i == 0 {
            p + y(h)
        } else {
            base + dir * w * 0.27 + y(h * (0.25 + 0.11 * i as f32))
        };
        let rim = |j: usize| polar(j as f32 * TAU / 5.) * w * if i == 0 { 0.23 } else { 0.14 };
        for j in 0..5 {
            let (a, b) = (rim(j), rim(j + 1));
            let knee = base.lerp(tip, 0.68);
            let col = [0x6ea3ca, 0x3d719b, 0x79c6dc, 0x689aac, 0x4a8bab][j];
            s.quad(
                [base + a - y(0.09), knee + a, knee + b, base + b - y(0.09)],
                1.,
                col,
            );
            s.up(
                [knee + a, tip, knee + b],
                [0x79bacf, 0x88e7e2, 0xaedee5, SNOW, 0xa1d0ee][j],
            );
        }
    }
}

fn brazier(s: &mut Stonework, p: Vec3, h: f32) {
    for (z, depth, r, r2, c) in [
        (0., 0.25, 0.56, 0.45, INK),
        (0.24, 0.39, 0.24, 0.19, BRONZE),
        (0.6, 0.28, 0.3, 0.62, INK),
        (0.86, 0.09, 0.65, 0.65, GOLD),
        (0.95, 0.12, 0.57, 0.4, 0xf77b2f),
    ] {
        s.taper(
            p + y(h * 0.67 * z),
            p + y(h * 0.67 * (z + depth)),
            r,
            r2,
            8,
            c,
        );
    }
    for k in 0..5 {
        let foot = p + polar(TAU * k as f32 / 5.) * 0.19 + y(h * 0.71);
        let tip = foot + at(0.19, 0.) + y(h * (0.23 + 0.1 * (k % 2) as f32));
        s.taper(foot, tip, 0.14, 0.013, 5, 0xffc45b);
    }
}

fn hoist(s: &mut Stonework, p: Vec3, h: f32) {
    for side in [-1., 1.] {
        let foot = p + at(side * 1.9, 0.);
        for d in [-1., 1.] {
            s.taper(
                foot + at(0., 1.65 * d),
                foot + y(h - 0.4),
                0.25,
                0.18,
                6,
                BEAM,
            );
            s.block(
                foot + at(0., 1.65 * d) + y(0.17),
                vec3(0.8, 0.46, 0.8),
                0x5a6381,
            );
        }
        s.block(foot + y(h - 0.3), vec3(0.65, 0.12, 0.56), GOLD);
        lamp(s, foot + y(h - 1.2), 1.);
    }
    s.block(p + y(h - 0.5), vec3(5.06, 0.4, 0.39), BEAM);
    // A pivoted wheel over a suspended ore wagon.
    let hub = p + y(h - 1.7);
    let radius = |i| Quat::from_rotation_z(i as f32 * TAU / 12.) * Vec3::X;
    let face = |u: Vec3, v: Vec3, w: f32| {
        [
            hub + u - v * w + Vec3::Z * w,
            hub + u + v * w + Vec3::Z * w,
            hub + u + v * w - Vec3::Z * w,
            hub + u - v * w - Vec3::Z * w,
        ]
    };
    for i in 0..12 {
        let dir = radius(i);
        let a = face(dir * 1.15, dir, 0.115);
        let b = face(radius((i + 1) % 12) * 1.15, radius((i + 1) % 12), 0.115);
        for j in 0..4 {
            let k = (j + 1) % 4;
            s.quad([a[j], a[k], b[k], b[j]], 1., BRONZE);
        }
        if i % 2 == 0 {
            let normal = Vec3::Z.cross(dir);
            let a = face(Vec3::ZERO, normal, 0.083);
            let b = face(dir * 1.15, normal, 0.083);
            for j in 0..4 {
                let k = (j + 1) % 4;
                s.quad([a[j], a[k], b[k], b[j]], -1., GOLD);
            }
        }
    }
    s.block(hub, vec3(0.37, 0.37, 0.51), INK);
    for side in [-1., 1.] {
        let d = at(1.15 * side, 0.);
        s.taper(p + d + y(1.64), hub + d, 0.036, 0.036, 4, 0xaa9371);
    }
    for k in 0..4 {
        s.block(
            p + y(0.62 + k as f32 * 0.3),
            vec3(2.37, 0.27, 1.84),
            if k == 1 { INK } else { 0x8b5c41 },
        );
    }
    s.crown(p + y(1.66), 0.83, [INK, 0x466972, 0x82b8b0]);
}

fn chimes(s: &mut Stonework, p: Vec3, h: f32) {
    s.block(p + y(0.13), vec3(1.94, 0.36, 1.94), INK);
    s.block(p + y(0.36), vec3(1.62, 0.11, 1.62), BRONZE);
    for d in [-1., 1.] {
        let q = p + at(d * 0.73, 0.);
        s.block(q + y(0.49 * h), vec3(0.21, 0.87 * h, 0.45), INK);
        for z in [0.62, h - 0.87] {
            s.block(q + y(z), vec3(0.26, 0.17, 0.52), GOLD);
        }
    }
    let top = p + y(h - 0.6);
    s.block(top, vec3(2.12, 0.26, 0.66), BRONZE);
    roof(s, top + y(0.13), 2.54, 1.61, 0.44, INK);
    for (z, d, r, r2, c) in [
        (0., 0.43, 0.07, 0.08, GOLD),
        (0.42, 0.16, 0.31, 0.1, GOLD),
        (0.58, 0.94, 0.41, 0.31, 0x498887),
        (1.16, 0.08, 0.42, 0.42, BRONZE),
        (1.48, 0.16, 0.51, 0.42, GOLD),
        (1.7, 0.23, 0.12, 0.11, BRONZE),
    ] {
        s.taper(top - y(z + d), top - y(z), r, r2, 8, c);
    }
    let delta = p.xz() - super::PALACE[7];
    let count = if delta.x.abs() == 6. {
        if delta.y < 0. {
            1
        } else if delta.y > 0. {
            3
        } else {
            2
        }
    } else {
        1
    };
    // Flat inlaid panel on the front of the bell.
    let face = top + vec3(0., -0.902, 0.364);
    s.block(face, vec3(0.579, 0.49, 0.08), FIR);
    feathers(s, face + at(0., 0.049), y(0.408), 0.49, count);
}

fn watchtower(s: &mut Stonework, p: Vec3, h: f32) {
    for (z, span, c) in [
        (0., 4.8, INK),
        (0.36, 4.4, 0x62748a),
        (h - 2.35, 4., BRONZE),
    ] {
        s.block(p + y(z + 0.13), vec3(span, 0.35, span), c);
    }
    s.taper(p + y(0.4), p + y(h - 2.3), 2.78, 2.12, 8, 0x47566d);
    for i in 0..8 {
        let q = p + polar(i as f32 * TAU / 8.) * 1.82;
        s.block(q + y(h - 1.76), vec3(0.75, 0.73, 0.75), 0x587487);
        s.block(q + y(h - 1.37), vec3(0.77, 0.09, 0.77), SNOW);
    }
    brazier(s, p + y(h - 2.2), 2.36);
}

pub(in crate::terrain) fn draw(s: &mut Stonework, lot: Lot, region: Region) {
    let p = at(lot.center.x, lot.center.y);
    match lot.kind {
        SnowFir => winter_pine(s, p, lot.height),
        IceShard => obelisk(s, p, lot.size.x, lot.height, region == Region::Palace),
        Watchtower => watchtower(s, p, lot.height),
        MineLift => hoist(s, p, lot.height),
        BronzeBells => chimes(s, p, lot.height),
        Brazier => brazier(s, p, lot.height),
        _ => unreachable!(),
    }
}

// Timber decking on the west crossing, cracked pale ice at the shallows.
// All navigable surfaces are flush with the original collision plane.
fn crossing(s: &mut Stonework) {
    let c = super::MELT;
    for ((x, w), ice) in [(c.bridge, false), (c.ford, true)] {
        let d = c.south - c.north;
        for k in 0..32 {
            let p = at(x, c.north + (k as f32 + 0.5) * d / 32.);
            let tints = if ice {
                [0x99dfe4, 0xaecddb, 0xafe9ed]
            } else {
                [0x785349, 0x805b53, 0x95755e]
            };
            s.block(p - y(0.09), vec3(w, 0.16, d / 32. - 0.012), tints[k % 3]);
        }
        for side in [-1., 1.] {
            let bank = at(x + side * (w * 0.5 + 0.49), (c.north + c.south) * 0.5);
            if ice {
                for i in 0..11 {
                    let a = bank + at(0., i as f32 * 1.4 - 7.);
                    s.crown(a, 0.45, [0x568eb3, 0x8cc2d8, SNOW]);
                }
            } else {
                s.block(bank + y(0.63), vec3(0.21, 0.13, d), BEAM);
                for i in -4..=4 {
                    let q = bank + at(0., i as f32 * 2.);
                    s.block(q + y(0.38), vec3(0.28, 1., 0.31), BEAM);
                    s.block(q + y(0.9), vec3(0.36, 0.09, 0.37), GOLD);
                }
            }
        }
    }
}

// The same stamp appears on the seals, bell fronts and floor plaques.
// Two upright motifs and a reversed third set can be read with sound off.
fn feathers(s: &mut Stonework, center: Vec3, up: Vec3, width: f32, count: usize) {
    let sign = if count == 3 { -1. } else { 1. };
    let along = up * sign;
    let pitch = width / count as f32;
    // Preserve the winding on both vertical bell faces and inverted stamps.
    let right_axis = along.cross(Vec3::Y + Vec3::Z).normalize();
    let across = right_axis * (pitch * 0.42).min(up.length() * 0.27);
    for i in 0..count {
        let c = center + Vec3::X * ((i as f32 + 0.5) * pitch - width * 0.5);
        let tip = c + along * 0.5;
        let root = c - along * 0.5;
        let left = c - across + along * 0.106;
        let right = c + across + along * 0.106;
        s.quad(
            [root, left - across * 0.13 - along * 0.244, left, tip],
            -1.,
            0xffdf91,
        );
        s.quad(
            [root, right + across * 0.13 - along * 0.244, right, tip],
            1.,
            0xd69841,
        );
    }
}

// Low details use only the ground mesh. Each is anchored to a named stop
// within the investigation radius with room to stand in front of it.
fn axle(s: &mut Stonework, p: Vec3) {
    let hub = p + at(-1.58, -0.54);
    s.block(hub + vec3(0.91, 0.035, 0.), vec3(2.15, 0.12, 0.19), BEAM);
    for x in [0.91, 1.75] {
        s.block(hub + vec3(x, 0.04, 0.), vec3(0.124, 0.144, 0.23), GOLD);
    }
    for i in 0..6 {
        let dir = polar(i as f32 * TAU / 6.);
        let w = at(-dir.z, dir.x) * 0.048;
        let a = hub + y(0.101);
        s.up([a, a + dir * 0.724 + w, a + dir * 0.724 - w], BRONZE);
    }
    s.ring(hub + y(0.107), 0.792, 0.147, 14, BEAM);
    s.ring(hub + y(0.111), 0.747, 0.039, 14, GOLD);
    s.taper(hub, hub + y(0.164), 0.17, 0.13, 7, GOLD);
}

fn ice_seal(s: &mut Stonework, p: Vec3) {
    let o = p + at(-1.51, -0.72);
    for i in 0..8 {
        let arm =
            |k: usize| polar(k as f32 * TAU / 8.) * if k.is_multiple_of(2) { 1.13 } else { 0.81 };
        let a = arm(i);
        let b = arm(i + 1);
        s.up([o - y(0.013), o + a - y(0.013), o + b - y(0.013)], 0x28536a);
        s.up(
            [o + (a + b) * 0.14, o + a, o + b * 0.92 + a * 0.056],
            if i.is_multiple_of(2) {
                0x7bd5e4
            } else {
                0xc2eff4
            },
        );
    }
    s.block(o + y(0.036), vec3(0.81, 0.097, 0.91), BRONZE);
    s.block(o + y(0.103), vec3(0.75, 0.054, 0.85), GOLD);
    s.block(o + y(0.137), vec3(0.631, 0.022, 0.731), FIR);
    feathers(s, o + y(0.157), Vec3::Z * 0.62, 0.5, 1);
}

fn ledger(s: &mut Stonework, p: Vec3) {
    let o = p + at(-1.47, -0.62);
    s.block(o + y(0.02), vec3(1.7, 0.092, 1.26), INK);
    for d in [-1., 1.] {
        let page = o + at(0.389 * d, 0.);
        s.block(page + y(0.091), vec3(0.737, 0.109, 1.12), 0xffe7ae);
        for i in -1..=1 {
            s.block(
                page + vec3(i as f32 * 0.163, 0.15, -0.083),
                vec3(0.059, 0.015, 0.711 - i as f32 * 0.102),
                BEAM,
            );
        }
    }
    s.block(
        o + vec3(0.56, 0.158, 0.393),
        vec3(0.191, 0.021, 0.191),
        0xb23c27,
    );
    s.block(
        o + vec3(-0.128, 0.161, 0.234),
        vec3(0.099, 0.03, 0.76),
        0x9e472b,
    );
}

fn shutter(s: &mut Stonework, p: Vec3, count: usize) {
    let o = p + at(-1.49, -0.75);
    s.block(o + y(0.024), vec3(1.81, 0.105, 1.28), INK);
    for d in [-1., 1.] {
        s.block(
            o + vec3(d * 0.71, 0.09, 0.),
            vec3(0.115, 0.065, 1.38),
            BRONZE,
        );
        for z in [-0.46, 0.46] {
            s.taper(
                o + at(d * 0.71, z),
                o + at(d * 0.71, z) + y(0.156),
                0.082,
                0.069,
                6,
                GOLD,
            );
        }
    }
    for i in 0..count {
        let x = (i as f32 + 0.5 - count as f32 * 0.5) * 0.342;
        s.block(o + vec3(x, 0.093, 0.), vec3(0.157, 0.04, 0.848), GOLD);
    }
}

fn order(s: &mut Stonework, p: Vec3) {
    let o = p + at(-1.46, -0.402);
    s.block(o + y(0.032), vec3(1.26, 0.105, 1.524), BEAM);
    s.block(o + y(0.091), vec3(1.159, 0.024, 1.39), 0xffe7ae);
    for side in [-1., 1.] {
        s.block(
            o + vec3(0.543 * side, 0.121, 0.),
            vec3(0.117, 0.11, 1.611),
            BRONZE,
        );
    }
    s.block(o + y(0.108), vec3(0.752, 0.026, 1.067), 0x963f38);
    feathers(s, o + y(0.133), Vec3::Z * 0.883, 0.621, 1);
}

fn bell_tiles(s: &mut Stonework, p: Vec3) {
    for i in 0..3 {
        let o = p + at((i as f32 - 1.) * 1.54, -0.777);
        s.block(o + y(0.004), vec3(1.446, 0.067, 1.777), BRONZE);
        s.block(o + y(0.043), vec3(1.32, 0.036, 1.608), INK);
        feathers(s, o + y(0.073), Vec3::NEG_Z * 1.34, 1.149, i + 1);
    }
}

pub(in crate::terrain) fn ground(s: &mut Stonework, region: Region) {
    for &(name, point) in crate::terrain::stops(region) {
        let p = at(point.x, point.y);
        match name {
            "雪辙坡" => axle(s, p),
            "冰眼浅滩" => ice_seal(s, p),
            "旧磅房" => ledger(s, p),
            "一烽台" => shutter(s, p, 1),
            "二烽台" => shutter(s, p, 2),
            "三烽台" => shutter(s, p, 3),
            "断旗校尉" => order(s, p),
            "铜羽廊" => bell_tiles(s, p),
            _ => {}
        }
    }
    match region {
        Region::Frost | Region::Ridge => {}
        Region::Lake => crossing(s),
        Region::Mine => {
            // Raised timber bents and iron rails lie on opposite sides of the shaft.
            for i in 0..40 {
                let p = at(-31.4 - i as f32 * 0.56, 148.);
                s.block(p - y(0.024), vec3(0.24, 0.065, 2.47), BEAM);
            }
            for d in [-1., 1.] {
                let p = at(-42.2, 148. + 0.86 * d);
                s.block(p + y(0.022), vec3(22., 0.044, 0.1), 0x8996ae);
            }
        }
        Region::Palace => {
            let center = super::PALACE_HOME;
            for i in -9..=9 {
                for j in -9..=9 {
                    if i * i + j * j > 81 {
                        continue;
                    }
                    let p = at(center.x + i as f32 * 1.8, center.y + j as f32 * 1.8);
                    s.block(
                        p - y(0.112),
                        vec3(1.786, 0.19, 1.786),
                        [0x4a5a75, 0x485974, 0x445972][((i + j + 18) % 3) as usize],
                    );
                }
            }
            let p = at(center.x, center.y) - y(0.011);
            for radius in [6.15, 6.45, 13.1, 13.47] {
                s.ring(p, radius, 0.094, 48, 0x988163);
            }
            for i in 0..16 {
                let dir = polar(i as f32 * TAU / 16.);
                let b = p + dir * 12.66;
                let t = at(-dir.z, dir.x) * 1.28;
                s.up([b, b + t, b - dir * 2.4], 0x677e8c);
                s.up([b - t, b, b - dir * 2.4], 0x577389);
            }
        }
        _ => unreachable!(),
    }
}
