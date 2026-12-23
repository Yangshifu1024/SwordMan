//! Layered cliffs, lumber and raised paths shared by field layouts.
use super::{Kind::*, Lot, Region, Stonework, at, y};
use bevy::prelude::*;

const BEAM: u32 = 0x593634;
const BRASS: u32 = 0xd79f50;

pub(super) fn cliff(s: &mut Stonework, p: Vec3, w: f32, d: f32, h: f32, region: Region) {
    // Keep the foot close to the rectangular collision footprint. Split the
    // upper ledges into offset facets with sunlit edges and tufts of lichen.
    let rim = [
        (-1., -0.81),
        (-0.76, -1.),
        (0.84, -1.),
        (1., -0.74),
        (1., 0.81),
        (0.69, 1.),
        (-0.82, 1.),
        (-1., 0.69),
    ];
    let section = |height, radius: f32, offset| {
        rim.map(|(x, z)| {
            let skew = (p.x * 0.38 + p.z * 0.79 + x * 6.8 + z * 1.55).sin();
            p + vec3(
                x * w * 0.5 * radius + offset,
                height * (1. + skew * 0.085),
                z * d * 0.5 * radius,
            )
        })
    };
    let palette = match region {
        Region::Frost | Region::Lake | Region::Ridge => [
            [0x364960, 0x2a394e, 0x32485d],
            [0x517282, 0x5c748b, 0x436378],
            [0x455771, 0x526986, 0x576c84],
            [0x687c91, 0x577087, 0x708ca1],
            [0xbdcfd6, 0xc5dce5, 0xb0c6da],
            [0xdbebf1, 0xd5e6f1, 0xcadce5],
        ],
        Region::Mine | Region::Palace => [
            [0x191a32, 0x272233, 0x242336],
            [0x416472, 0x648b8d, 0x437682],
            [0x454256, 0x505362, 0x51566c],
            [0x575871, 0x5d6378, 0x626179],
            [0x55758b, 0x769099, 0x7598a1],
            [0x516479, 0x526c80, 0x68809a],
        ],
        Region::Canyon => [
            [0x873c29, 0x7b3424, 0x994025],
            [0xdd7a42, 0xe0904c, 0xc6603d],
            [0xb24d2e, 0xb65334, 0xa0452c],
            [0xce7546, 0xd37c4d, 0xcd673d],
            [0xf3ad63, 0xd98644, 0xe9a358],
            [0xc87848, 0xe39658, 0xd8894b],
        ],
        Region::Sun => [
            [0x644538, 0x674d3f, 0x634436],
            [0x659e86, 0x628376, 0x467568],
            [0x846a57, 0x816353, 0x886957],
            [0x9d8165, 0x997c62, 0xa48567],
            [0xb9a581, 0xc3a47e, 0xb8a37d],
            [0xb0916c, 0xb79975, 0xb58b64],
        ],
        Region::Gorge => [
            [0x23213b, 0x302c49, 0x292940],
            [0x44898e, 0x406383, 0x376676],
            [0x3e405c, 0x4a5169, 0x494560],
            [0x5c6884, 0x68647d, 0x636986],
            [0x788e9c, 0x8487a4, 0x7897ae],
            [0x485768, 0x596f7b, 0x5b677e],
        ],
        _ => [
            [0x364446, 0x404e50, 0x455457],
            [0x90a17c, 0x919579, 0x717e6a],
            [0x516061, 0x596a6c, 0x4b575d],
            [0x666b67, 0x586564, 0x636e69],
            [0xa7a381, 0x8c9775, 0x73865a],
            [0x718249, 0x576e45, 0x607857],
        ],
    };
    let mut last = section(-0.16, 1., 0.);
    for ((height, radius, offset), colors) in [
        (0.34, 0.97, 0.10),
        (0.39, 0.88, -0.13),
        (0.74, 0.91, -0.23),
        (0.96, 0.79, 0.06),
        (1., 0.70, 0.12),
    ]
    .into_iter()
    .zip(palette)
    {
        let next = section(height * h, radius, offset);
        for i in 0..8 {
            let j = (i + 1) % 8;
            s.quad(
                [last[i], next[i], next[j], last[j]],
                1.,
                colors[(i + (p.z as usize / 7)) % 3],
            );
        }
        last = next;
    }
    for i in 0..8 {
        let a = last[i];
        s.up([a, last[(i + 1) % 8], p + y(h)], palette[5][i % 3]);
        if matches!(region, Region::Chama | Region::Pine | Region::Reed) && i % 3 == 0 {
            s.crown(a, 0.84, [0x334b44, 0x587052, 0x819151]);
        }
    }
}

pub(super) fn timber(s: &mut Stonework, p: Vec3, w: f32, d: f32, h: f32) {
    let step = d / 5.;
    for row in 0..4 {
        for col in 0..(5 - row) {
            let center = p + vec3(
                0.,
                (row as f32 + 0.5) * h / 4.,
                (col as f32 - (4 - row) as f32 * 0.5) * step,
            );
            let length = w * (0.86 + s.random() * 0.14);
            s.block(
                center,
                vec3(length, h * 0.24, step * 0.96),
                [0x774331, 0x583730, 0x8e5e40][(row + col) % 3],
            );
            for side in [-1., 1.] {
                let end = center + Vec3::X * side * length * 0.5;
                s.block(end, vec3(0.035, h * 0.2, step * 0.88), 0xe1a361);
                s.block(
                    end + Vec3::X * side * 0.02,
                    vec3(0.018, h * 0.09, step * 0.55),
                    0x9d6034,
                );
            }
        }
    }
    for side in [-1., 1.] {
        let top = p + vec3(side * w * 0.3, h, 0.);
        s.block(top, vec3(0.09, 0.049, step * 2.), 0xb49659);
        for sign in [-1., 1.] {
            s.taper(
                top + at(0., sign * step),
                p + at(side * w * 0.3, sign * d * 0.55),
                0.055,
                0.055,
                5,
                0xb49659,
            );
        }
    }
}

// Use the same endpoints as the continuous Avian ramp. Board tops and
// exposed edges follow the incline, without a chain of physical steps.
pub(super) fn walkway(s: &mut Stonework, p: Vec3, lot: Lot) {
    let (w, d, h) = (lot.size.x, lot.size.y, lot.height);
    let surface = |t: f32| {
        let fraction = match lot.kind {
            RampUp => t,
            RampDown => 1. - t,
            _ => 1.,
        };
        p + vec3(0., h * fraction, (t - 0.5) * d)
    };
    let count = (d / 0.48).ceil() as usize;
    let edge = Vec3::X * (w * 0.5);
    for i in 0..count {
        let a = surface(i as f32 / count as f32);
        let b = surface((i as f32 + 0.97) / count as f32);
        let top = [a - edge, b - edge, b + edge, a + edge];
        s.quad(top, 1., [0xa1643f, 0xb57a4c, 0x97563a, 0xad6b44][i % 4]);
        for k in 0..4 {
            let (a, b) = (top[k], top[(k + 1) % 4]);
            s.quad([a, a - y(0.17), b - y(0.17), b], 1., BEAM);
        }
        for side in [-1., 1.] {
            let nail = (a + b) * 0.5 + edge * (side * 0.76);
            s.block(nail, vec3(0.092, 0.029, 0.092), 0x413234);
        }
    }
    for side in [-1., 1.] {
        let offset = edge * (side * 0.84);
        let n = (d / 3.).ceil() as usize;
        for i in 0..n {
            let a = surface(i as f32 / n as f32) + offset;
            let b = surface((i + 1) as f32 / n as f32) + offset;
            for (start, end) in [(a, b), (b, a)] {
                let foot = start.with_y(-0.1);
                if start.y > 0.3 {
                    s.taper(foot, start - y(0.11), 0.23, 0.18, 6, BEAM);
                    s.taper(foot, foot + y(0.43), 0.34, 0.31, 6, 0x545858);
                }
                if end.y > 1. {
                    s.taper(foot + y(0.22), end - y(0.18), 0.125, 0.125, 5, 0x78452e);
                }
            }
        }
    }
}

pub(super) fn rail(s: &mut Stonework, p: Vec3, d: f32, h: f32) {
    let count = (d / 3.).ceil() as usize;
    let point = |i: usize| p + vec3(0., h, d * (i as f32 / count as f32 - 0.5));
    s.block(p + y(h - 0.8), vec3(0.19, 0.17, d), BEAM);
    for i in 0..=count {
        let q = point(i);
        s.taper(q - y(1.16), q, 0.128, 0.102, 6, BEAM);
        s.taper(q - y(0.1), q + y(0.024), 0.13, 0.136, 6, BRASS);
        if i < count {
            let mid = (q + point(i + 1)) * 0.5;
            for post in [q, point(i + 1)] {
                s.taper(mid - y(0.32), post - y(0.17), 0.046, 0.046, 5, 0xe9ba75);
            }
        }
    }
}
