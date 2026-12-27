//! Action-bar miniatures on a 64-unit square. Draw the same silhouettes for
//! both HUD and skill sheets, keeping the thin light edges at twice resolution.
mod navigation;
use crate::inventory::Item;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
pub(crate) use navigation::online_icon;

// 这些图标在上传 GPU 前即为 RGBA8，生成灰色版本后切换状态只需替换句柄。
pub(crate) fn inactive_icon(mut icon: Image) -> Image {
    if let Some(data) = icon.data.as_mut() {
        for pixel in data.as_chunks_mut::<4>().0 {
            let gray =
                (u16::from(pixel[0]) * 3 + u16::from(pixel[1]) * 6 + u16::from(pixel[2])) / 14;
            pixel[..3].fill(gray as u8);
        }
    }
    icon
}
pub(super) use navigation::{character_icon, pickup, shortcut};

const SIDE: usize = 128;
const JADE_GLAZE: u32 = 0x075d5c;
const INK: u32 = 0x071827;
const WHITE: u32 = 0xf3ffff;
const JADE: u32 = 0x41e7cc;
const ICE: u32 = 0xabfff4;
const BLUE: u32 = 0x65caff;
const GOLD: u32 = 0xffb534;
const SUN: u32 = 0xfff3b5;
const FIRE: u32 = 0xfd5425;
const LILAC: u32 = 0xb89aff;

type Point = (i32, i32);
struct Tile(Vec<u8>);

impl Tile {
    fn new(glaze: u32) -> Self {
        let [_, r, g, b] = glaze.to_be_bytes();
        let mut pixels = vec![0; SIDE * SIDE * 4];
        for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (i % SIDE) as f32 * 0.5 - 31.75;
            let y = (i / SIDE) as f32 * 0.5 - 31.75;
            let radius = (x * x + y * y).sqrt();
            let value = (1. - radius / 43.).max(0.);
            let mut edge = 0.;
            if (radius - 29.).abs() < 0.46 && x.abs().min(y.abs()) > 5. {
                edge = 43.;
            }
            let tint = |channel: u8, base: f32| (base + edge + channel as f32 * value) as u8;
            *p = [tint(r, 6.), tint(g, 15.), tint(b, 26.), 255];
        }
        Self(pixels)
    }

    // Convert convex and concave facets to horizontal runs. Coordinates
    // beyond the square are intentional for the tails of the wind strokes.
    fn fill(&mut self, color: u32, path: &[Point]) {
        let [_, r, g, blue] = color.to_be_bytes();
        let mut cuts = [0_usize; 32];
        let lo = path.iter().map(|p| p.1).min().unwrap().max(0);
        let hi = path.iter().map(|p| p.1).max().unwrap().min(SIDE as i32);
        for y in lo..hi {
            let (mut a, mut b) = path[path.len() - 1];
            let mut n = 0;
            for &(u, v) in path {
                if (b <= y) != (v <= y) {
                    let x =
                        a as f32 + (y as f32 + 0.5 - b as f32) * (u - a) as f32 / (v - b) as f32;
                    cuts[n] = (x.round() as usize).min(SIDE);
                    n += 1;
                }
                (a, b) = (u, v);
            }
            cuts[..n].sort_unstable();
            for &[x, end] in cuts[..n].as_chunks::<2>().0 {
                let row = y as usize * SIDE;
                self.0[(row + x) * 4..(row + end) * 4]
                    .as_chunks_mut::<4>()
                    .0
                    .fill([r, g, blue, 255]);
            }
        }
    }
    fn facet<const N: usize>(&mut self, c: u32, p: [Point; N]) {
        self.fill(c, &p.map(|(x, y)| (2 * x, 2 * y)));
    }
    // Two quadratic edges share the tips. Displace the control point to
    // taper the blade from the illuminated side toward its trailing edge.
    fn arc(&mut self, c: u32, [(x, y), (u, v), (a, b)]: [Point; 3], width: f32) {
        let (dx, dy) = ((a - x) as f32, (b - y) as f32);
        let k = 2. * width / dx.hypot(dy);
        let p: [Point; 32] = std::array::from_fn(|i| {
            let t = if i < 16 { i } else { 32 - i } as f32 / 16.;
            let s = 1. - t;
            let q = if i < 16 { 0. } else { k };
            let point = |l: i32, m: i32, n: i32, d: f32| {
                (2. * (s * s * l as f32 + 2. * s * t * (m as f32 + d * q) + t * t * n as f32))
                    .round() as i32
            };
            (point(x, u, a, -dy), point(y, v, b, dx))
        });
        self.fill(c, &p);
    }
    fn sweep(&mut self, path: [Point; 3], w: f32, colors: [u32; 3]) {
        for (c, f) in colors.into_iter().zip([1., 0.65, 0.23]) {
            self.arc(c, path, w * f);
        }
    }
    fn glint(&mut self, x: i32, y: i32, r: i32, c: u32) {
        let d = (r / 4).max(1);
        self.facet(
            c,
            [
                (x, y - r),
                (x + d, y - d),
                (x + r, y),
                (x + d, y + d),
                (x, y + r),
                (x - d, y + d),
                (x - r, y),
                (x - d, y - d),
            ],
        );
    }
    fn halo(&mut self, x: i32, y: i32, rx: i32, ry: i32, c: u32) {
        let rim = |i: usize| {
            let (s, a) = (i as f32 * std::f32::consts::TAU / 24.).sin_cos();
            (
                (2. * (x as f32 + a * rx as f32)).round() as i32,
                (2. * (y as f32 + s * ry as f32)).round() as i32,
            )
        };
        let points: [Point; 24] = std::array::from_fn(rim);
        self.fill(c, &points);
    }
    fn finish(mut self) -> Image {
        // Soft spill from the brightest facets. Scatter into a quarter-size
        // buffer, then bilinearly sample it without blurring the ink outlines.
        const D: usize = SIDE / 4;
        let mut glow = [[[0u16; 3]; D]; D];
        for (i, p) in self.0.as_chunks::<4>().0.iter().enumerate() {
            if p[0].max(p[1]).max(p[2]) < 206 {
                continue;
            }
            let (x, y) = (i % SIDE / 4, i / SIDE / 4);
            for (j, row) in glow
                .iter_mut()
                .enumerate()
                .take((y + 2).min(D))
                .skip(y.saturating_sub(1))
            {
                for (k, dst) in row
                    .iter_mut()
                    .enumerate()
                    .take((x + 2).min(D))
                    .skip(x.saturating_sub(1))
                {
                    let weight = if x == k || y == j { 2 } else { 1 };
                    for channel in 0..3 {
                        dst[channel] += (p[channel] as u16 / 2) * weight;
                    }
                }
            }
        }
        for (i, p) in self.0.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (i % SIDE).min(SIDE - 1 - i % SIDE);
            let y = (i / SIDE).min(SIDE - 1 - i / SIDE);
            if x + y < 11 {
                *p = [0; 4];
                continue;
            }
            let u = (i % SIDE).saturating_sub(2).min(SIDE - 5);
            let v = (i / SIDE).saturating_sub(2).min(SIDE - 5);
            let (ix, iy) = (u / 4, v / 4);
            let (fx, fy) = ((u % 4) as u32, (v % 4) as u32);
            for (c, channel) in p[..3].iter_mut().enumerate() {
                let row =
                    |j: usize| glow[j][ix][c] as u32 * (4 - fx) + glow[j][ix + 1][c] as u32 * fx;
                let h = (row(iy) * (4 - fy) + row(iy + 1) * fy) / 8192;
                *channel = channel.saturating_add(h as u8);
            }
        }
        Image::new(
            Extent3d {
                width: SIDE as u32,
                height: SIDE as u32,
                ..default()
            },
            TextureDimension::D2,
            self.0,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        )
    }
}

// Handguard, ridged blade and pommel in weapon-local space.
fn sword(t: &mut Tile, hilt: Point, tip: Point, heavy: bool) {
    let (dx, dy) = ((tip.0 - hilt.0) as f32 / 50., (tip.1 - hilt.1) as f32 / 50.);
    let at = |x: i32, y: i32| {
        let x = x as f32 * if heavy { 1. } else { 0.58 };
        let y = y as f32;
        (
            hilt.0 + (dy * x + dx * y).round() as i32,
            hilt.1 + (dy * y - dx * x).round() as i32,
        )
    };
    let (rim, side, spine, bright) = if heavy {
        (0xffdd75, 0xe27e22, 0x8a361f, SUN)
    } else {
        (ICE, 0x1cacc6, 0x104869, WHITE)
    };
    t.facet(
        INK,
        [at(-8, 10), at(8, 10), at(7, 42), at(0, 52), at(-7, 42)],
    );
    t.facet(
        rim,
        [at(-7, 11), at(7, 11), at(6, 41), at(0, 50), at(-6, 41)],
    );
    t.facet(side, [at(0, 13), at(6, 12), at(5, 40), at(0, 50)]);
    t.facet(
        bright,
        [at(-7, 12), at(-4, 17), at(-4, 39), at(0, 50), at(-6, 41)],
    );
    t.facet(spine, [at(0, 11), at(3, 16), at(0, 39), at(-2, 16)]);
    t.facet(0x652237, [at(-2, 0), at(2, 0), at(2, 12), at(-2, 12)]);
    for k in [0, 5] {
        t.facet(GOLD, [at(-3, k), at(3, k), at(2, k + 2), at(-2, k + 2)]);
    }
    t.facet(
        INK,
        [
            at(-14, 7),
            at(0, 10),
            at(14, 7),
            at(10, 14),
            at(0, 19),
            at(-10, 14),
        ],
    );
    t.facet(
        GOLD,
        [
            at(-13, 7),
            at(0, 11),
            at(13, 7),
            at(9, 12),
            at(0, 16),
            at(-9, 12),
        ],
    );
    t.facet(SUN, [at(-13, 7), at(0, 11), at(0, 14), at(-9, 11)]);
    t.facet(INK, [at(0, 7), at(5, 12), at(0, 17), at(-5, 12)]);
    t.facet(JADE, [at(0, 9), at(3, 12), at(0, 15), at(-3, 12)]);
}

fn slash(t: &mut Tile, tier: usize, air: bool) {
    let aqua = [0x097e91, JADE, WHITE];
    let sky = [0x265c9f, BLUE, WHITE];
    let glow = [0xc76b2c, GOLD, SUN];
    // The early cuts overlap like willow leaves. The upper tiers circle
    // back, cross and finally collapse into a whirlpool.
    match tier {
        0 => t.sweep([(3, 46), (18, 10), (54, 7)], 6., sky),
        1 => {
            for i in 0..2 {
                t.sweep(
                    [
                        (2 + 8 * i, 44 + 9 * i),
                        (8 + 10 * i, 8 + 10 * i),
                        (52 + 5 * i, 6 + 9 * i),
                    ],
                    6.,
                    aqua,
                );
            }
        }
        2 => {
            t.sweep([(11, 6), (77, 12), (50, 56)], 9., sky);
            t.sweep([(58, 48), (-7, 52), (10, 14)], 7., aqua);
        }
        3 => {
            t.sweep([(10, 56), (63, 58), (55, 8)], -10., sky);
            t.sweep([(51, 59), (-11, 34), (30, 4)], 9., glow);
            t.facet(
                ICE,
                [
                    (27, 16),
                    (18, 23),
                    (21, 12),
                    (39, 3),
                    (32, 12),
                    (42, 13),
                    (29, 18),
                ],
            );
        }
        4 => {
            t.sweep([(6, 42), (23, -21), (59, 29)], 9., sky);
            t.sweep([(57, 22), (51, 78), (7, 47)], 9., aqua);
            t.sweep([(15, 56), (-4, 12), (49, 5)], 6., aqua);
        }
        5 => {
            for i in 0..3 {
                t.sweep(
                    [(7 + 15 * i, 0), (40 + 12 * i, 24), (2 + 17 * i, 61)],
                    -7.,
                    if i == 1 { glow } else { sky },
                );
            }
        }
        _ => {
            for (a, b, c) in [
                ((2, 33), (14, -14), (57, 14)),
                ((35, 2), (79, 17), (48, 57)),
                ((62, 36), (45, 79), (9, 48)),
                ((26, 62), (-15, 41), (18, 6)),
            ] {
                t.sweep([a, b, c], 10., aqua);
            }
            t.glint(34, 31, 22, GOLD);
        }
    }
    if air {
        let x = [38, 22, 44, 32, 46, 20, 34][tier];
        t.sweep([(4, 29), (28, 65), (60, 20)], -10., sky);
        sword(t, (64 - x, 57), (x, 4), false);
        t.sweep([(6, 16), (32, 49), (55, 12)], -5., glow);
        t.glint(x, 7, 7, WHITE);
    } else {
        let (x, y) = [
            (55, 10),
            (58, 25),
            (47, 5),
            (40, 5),
            (57, 19),
            (46, 7),
            (52, 12),
        ][tier];
        let stroke = [(4, 47), (28, 78), (60, 14)];
        t.sweep(stroke, -8., aqua);
        t.arc(ICE, [(12, 60), (46, 55), (59, 27)], -2.);
        sword(t, (64 - x, 64 - y), (x, y), false);
        t.glint(x - 2, y + 2, 7, WHITE);
    }
    for (x, y) in [(11, 24), (40, 54), (47, 46)] {
        t.facet(
            SUN,
            [(x - 2, y + 2), (x, y - 2), (x + 4, y - 4), (x + 1, y + 1)],
        );
    }
}

fn cleave(t: &mut Tile, tier: usize, air: bool) {
    let sun = [0xb52e17, 0xff8422, SUN];
    let x = if air {
        32
    } else {
        [46, 43, 17, 40, 23, 48, 34][tier]
    };
    let hilt = if air {
        ([32, 19, 41, 28, 36, 24, 32][tier], 4)
    } else {
        [
            (10, 9),
            (20, 5),
            (53, 7),
            (29, 3),
            (42, 4),
            (9, 16),
            (28, 2),
        ][tier]
    };
    let y = if air { 44 } else { 50 };
    let side = if x < 32 { -1 } else { 1 };
    if !air {
        t.sweep(
            [(hilt.0, hilt.1 + 4), (32 + 28 * side, 3), (x, y)],
            10. * side as f32,
            sun,
        );
    }
    match tier {
        0 => t.arc(GOLD, [(4, 24), (18, 53), (x, 51)], -3.),
        1 => {
            for i in [0, 1] {
                t.facet(
                    0xd44f22,
                    [(x, y), (3 + i * 6, 35 - i * 19), (13 + i * 8, 33 - i * 11)],
                );
                t.facet(
                    SUN,
                    [(x, y), (4 + i * 6, 35 - i * 19), (8 + i * 7, 35 - i * 16)],
                );
            }
        }
        2 => {
            for i in [0, 1, 2] {
                t.facet(
                    0xa6412e,
                    [(5 + 21 * i, 4), (12 + 21 * i, 9), (16 + 21 * i, 41)],
                );
                t.arc(
                    GOLD,
                    [(4 + 21 * i, 3), (7 + 21 * i, 24), (16 + 21 * i, 49)],
                    -3.,
                );
            }
        }
        3 => {
            t.sweep([(5, 4), (0, 46), (38, 59)], -9., sun);
            t.sweep([(59, 3), (68, 49), (34, 58)], 8., sun);
        }
        4 => {
            for i in [-1, 1] {
                let a = |d| 32 + d * i;
                t.facet(
                    FIRE,
                    [
                        (a(5), 50),
                        (a(27), 10),
                        (a(20), 39),
                        (a(31), 30),
                        (a(20), 51),
                    ],
                );
                t.facet(GOLD, [(a(8), 49), (a(25), 16), (a(16), 41), (a(27), 36)]);
            }
        }
        5 => {
            for i in [-1, 1] {
                let a = |d| 32 + d * i;
                t.facet(
                    FIRE,
                    [
                        (x, 51),
                        (a(30), 16),
                        (a(24), 22),
                        (a(16), 4),
                        (a(15), 30),
                        (a(22), 28),
                    ],
                );
                t.facet(
                    SUN,
                    [
                        (x, 51),
                        (a(27), 21),
                        (a(20), 26),
                        (a(16), 6),
                        (a(17), 29),
                        (a(22), 26),
                    ],
                );
            }
        }
        _ => {
            t.halo(32, 29, 24, 24, 0xbe4425);
            t.halo(32, 29, 22, 22, 0xff9321);
            t.halo(32, 29, 19, 19, 0x782237);
            for d in [-26, -16, 16, 26] {
                t.facet(GOLD, [(32, 48), (32 + d, 8), (36 + d, 25)]);
            }
        }
    }
    if air {
        t.halo(32, 45, 31, 13, 0xf75824);
        t.halo(32, 44, 26, 10, SUN);
        t.halo(32, 43, 21, 7, 0x913034);
    }
    sword(t, hilt, (x, y), true);
    for s in [-1, 1] {
        let a = |d| x + s * d;
        t.facet(
            FIRE,
            [
                (x, y),
                (a(15), y - 17),
                (a(10), y - 4),
                (a(22), y - 8),
                (a(11), y + 4),
            ],
        );
        t.facet(
            SUN,
            [(x, y), (a(11), y - 12), (a(6), y - 2), (a(23), y - 5)],
        );
        for (d, h, r) in [(12, 20, 3), (21, 13, 4), (17, -6, 3)] {
            let (u, v) = (a(d), y - h);
            t.facet(
                0xc35b34,
                [(u, v - r), (u + r, v), (u + 1, v + r), (u - r, v + 1)],
            );
            t.facet(SUN, [(u, v - r), (u + r, v), (u - r, v + 1)]);
        }
    }
    t.glint(x, y, 11, WHITE);
    if air {
        t.arc(SUN, [(3, 48), (30, 77), (61, 48)], -3.);
    } else {
        t.facet(
            GOLD,
            [
                (x, y),
                (x - 20, 57),
                (x - 13, 58),
                (x - 32, 63),
                (x - 5, 58),
                (x - 12, 56),
            ],
        );
    }
}
fn dash(t: &mut Tile, tier: usize) {
    let wind = [0x6545b7, LILAC, WHITE];
    let lightning = [0x3152b6, BLUE, WHITE];
    let flash = [0xd26036, GOLD, SUN];
    match tier {
        0 => t.sweep([(3, 15), (32, 15), (61, 9)], 8., wind),
        1 => {
            t.sweep([(2, 38), (26, -8), (61, 17)], 9., lightning);
            t.sweep([(1, 23), (17, -1), (47, 10)], 5., wind);
        }
        2 => {
            for n in [0, 14, 31] {
                t.facet(
                    0x4881ba,
                    [(4 + n, 52), (16 + n, 4), (24 + n, 1), (8 + n, 42)],
                );
                t.facet(0xa9f7fe, [(6 + n, 48), (16 + n, 4), (18 + n, 3)]);
                t.facet(JADE, [(12 + n, 19), (1 + n, 7), (8 + n, 10)]);
            }
        }
        3 => {
            t.sweep([(35, 38), (2, 36), (9, 3)], 8., wind);
            t.sweep([(33, 32), (26, 7), (61, 1)], 9., lightning);
            t.sweep([(0, 47), (28, 63), (63, 39)], -6., lightning);
        }
        4 | 5 => {
            for i in 0..tier - 3 {
                let n = i as i32 * 14;
                t.facet(
                    0x7346d4,
                    [
                        (0, 22 + n),
                        (23, 6 + n),
                        (21, 14 + n),
                        (56, 3 + n),
                        (9, 27 + n),
                        (12, 17 + n),
                    ],
                );
                t.facet(
                    WHITE,
                    [
                        (0, 21 + n),
                        (20, 10 + n),
                        (19, 16 + n),
                        (55, 4 + n),
                        (13, 23 + n),
                        (16, 14 + n),
                    ],
                );
            }
            if tier == 5 {
                t.sweep([(42, 60), (82, 28), (42, 4)], -6., flash);
            }
        }
        _ => {
            t.halo(44, 22, 19, 19, 0xff9058);
            t.halo(44, 22, 16, 16, SUN);
            t.sweep([(0, 34), (6, 7), (60, 13)], 5., wind);
            t.sweep([(3, 46), (46, 76), (63, 13)], -7., flash);
        }
    }
    t.sweep([(1, 59), (36, 52), (63, 25)], -10., lightning);
    let (dx, dy) = [(0, 0), (-5, 7), (1, 0), (-3, 5), (1, 0), (-6, 7), (1, 3)][tier];
    let mut accent = |c, path: &[Point]| {
        let mut shifted = [(0, 0); 8];
        for (&(x, y), p) in path.iter().zip(shifted.iter_mut()) {
            *p = (2 * (x + dx), 2 * (y + dy));
        }
        t.fill(c, &shifted[..path.len()]);
    };
    accent(0xabb8ff, &[(0, 37), (42, 26), (11, 42), (22, 38)]);
    // The swordsman's lacquered hat and flying scarf anchor the silhouette.
    accent(
        INK,
        &[
            (5, 54),
            (28, 31),
            (33, 23),
            (47, 20),
            (47, 31),
            (34, 37),
            (30, 49),
            (25, 44),
        ],
    );
    accent(0x55369b, &[(8, 52), (28, 30), (35, 28), (27, 40)]);
    accent(BLUE, &[(3, 54), (29, 29), (36, 27), (23, 40)]);
    accent(
        0x9e2450,
        &[(39, 25), (20, 20), (3, 24), (21, 24), (5, 32), (35, 31)],
    );
    accent(
        0xff5836,
        &[(40, 26), (19, 27), (6, 32), (22, 23), (6, 22), (22, 20)],
    );
    accent(WHITE, &[(28, 22), (37, 13), (48, 14), (56, 24)]);
    accent(0x224086, &[(24, 26), (42, 13), (55, 24)]);
    accent(0x799ef5, &[(24, 26), (42, 13), (39, 24)]);
    accent(INK, &[(25, 25), (55, 22), (52, 27), (32, 29)]);
    accent(SUN, &[(22, 25), (56, 22), (54, 24), (26, 27)]);
    accent(ICE, &[(40, 28), (47, 26), (46, 29)]);
    match tier {
        1 | 3 | 5 => {
            t.sweep(
                [(0, 55), (41, 49), (62, 28)],
                6.,
                if tier == 5 { flash } else { wind },
            );
            t.glint(49, 41, 7, WHITE);
        }
        _ => {
            t.facet(LILAC, [(18, 62), (45, 34), (50, 34), (58, 31), (49, 41)]);
            t.facet(WHITE, [(14, 62), (57, 32), (47, 42)]);
            t.glint(52, 36, 8, WHITE);
        }
    }
    t.arc(WHITE, [(8, 61), (44, 54), (62, 37)], -2.);
}

fn jump(t: &mut Tile) {
    // A boot pushing off the last curl of a cloud.
    t.sweep([(7, 3), (0, 41), (28, 55)], -8., [0x1e886a, JADE, ICE]);
    t.sweep([(59, 12), (63, 44), (25, 61)], 8., [0x197ca0, BLUE, ICE]);
    t.facet(
        0x166770,
        [(5, 26), (26, 6), (37, 9), (26, 25), (39, 19), (23, 36)],
    );
    t.facet(ICE, [(5, 26), (26, 6), (12, 28)]);
    t.facet(
        INK,
        [
            (14, 43),
            (25, 26),
            (32, 6),
            (54, 13),
            (43, 36),
            (37, 40),
            (28, 38),
            (20, 49),
        ],
    );
    t.facet(
        0x376778,
        [(17, 44), (27, 27), (34, 8), (51, 13), (40, 30), (30, 35)],
    );
    t.facet(JADE, [(17, 44), (27, 27), (34, 8), (40, 10), (30, 31)]);
    t.facet(GOLD, [(28, 15), (54, 21), (51, 26), (26, 19)]);
    t.facet(SUN, [(28, 15), (51, 21), (27, 17)]);
    t.facet(
        SUN,
        [(18, 45), (33, 32), (42, 35), (39, 40), (32, 37), (21, 49)],
    );
    for (x, y, r) in [(14, 53, 9), (27, 56, 12), (44, 54, 7)] {
        t.halo(x, y, r, r / 2 + 1, 0x208b96);
        t.halo(x, y - 2, r - 1, r / 2, ICE);
    }
    t.glint(27, 50, 11, WHITE);
    t.glint(13, 33, 5, SUN);
}

fn swallow(t: &mut Tile) {
    t.halo(34, 27, 20, 20, GOLD);
    t.halo(31, 25, 19, 19, 0x0b4047);
    t.arc(JADE, [(6, 59), (8, 35), (53, 21)], 5.);
    t.arc(ICE, [(18, 62), (25, 39), (62, 34)], 4.);
    t.facet(
        INK,
        [
            (37, 20),
            (28, 13),
            (11, 9),
            (3, 5),
            (12, 29),
            (24, 34),
            (4, 51),
            (23, 46),
            (19, 61),
            (38, 40),
            (49, 40),
            (62, 26),
            (60, 16),
            (46, 23),
            (42, 21),
        ],
    );
    t.facet(
        0x0a7487,
        [(33, 37), (15, 29), (3, 5), (15, 11), (29, 16), (40, 30)],
    );
    t.facet(JADE, [(34, 31), (19, 26), (3, 5), (15, 11), (31, 16)]);
    t.facet(ICE, [(29, 16), (16, 15), (3, 5), (16, 11)]);
    t.facet(WHITE, [(37, 32), (27, 15), (33, 17), (40, 28)]);
    t.facet(0x0d657e, [(32, 36), (46, 25), (62, 15), (54, 32), (44, 40)]);
    t.facet(JADE, [(32, 36), (47, 25), (62, 15), (51, 30)]);
    t.facet(ICE, [(36, 32), (50, 22), (62, 15), (55, 23)]);
    t.facet(
        JADE,
        [
            (39, 18),
            (46, 16),
            (47, 24),
            (36, 38),
            (20, 61),
            (25, 41),
            (4, 50),
            (26, 33),
        ],
    );
    t.facet(
        ICE,
        [(40, 19), (46, 16), (42, 27), (30, 38), (4, 50), (24, 36)],
    );
    t.facet(WHITE, [(46, 16), (42, 28), (26, 42), (37, 23)]);
    t.facet(INK, [(40, 21), (45, 19), (43, 22)]);
    t.glint(14, 38, 6, SUN);
    t.glint(51, 48, 5, ICE);
}

fn cake(t: &mut Tile) {
    t.facet(
        0x427944,
        [
            (1, 31),
            (10, 15),
            (33, 6),
            (61, 24),
            (55, 46),
            (34, 57),
            (7, 47),
        ],
    );
    t.facet(
        0x8bc74c,
        [
            (2, 30),
            (9, 17),
            (35, 7),
            (21, 30),
            (60, 22),
            (53, 43),
            (31, 51),
            (13, 41),
        ],
    );
    t.facet(
        0xb65b25,
        [(10, 27), (29, 15), (54, 23), (53, 42), (31, 52), (10, 43)],
    );
    t.facet(0xffc368, [(10, 27), (31, 36), (31, 52), (10, 43)]);
    t.facet(
        0xffeaaa,
        [(10, 27), (31, 15), (54, 23), (53, 29), (31, 41), (10, 33)],
    );
    t.facet(0xfff9dc, [(10, 27), (31, 14), (54, 23), (31, 36)]);
    for (x, y) in [(27, 23), (36, 26), (32, 19), (21, 27), (41, 22)] {
        t.facet(
            0xdf6921,
            [
                (x - 3, y - 1),
                (x + 2, y - 2),
                (x + 1, y + 2),
                (x - 2, y + 2),
            ],
        );
        t.glint(x - 1, y - 1, 2, GOLD);
    }
    t.glint(12, 28, 5, WHITE);
}

fn bottle(t: &mut Tile, item: Item) {
    use Item::*;
    let [shade, main, bright] = match item {
        SmallPill => [0x0a4359, 0x009e91, 0x58f6c4],
        LargePill => [0x3d2261, 0x9752cf, 0xdb9fff],
        JadePill => [0x1b4386, 0x3588da, 0xacf4ff],
        RevivePill => [0x86272e, 0xf37b16, 0xffd768],
        _ => [0x7d1430, 0xeb3430, 0xff8655],
    };
    t.facet(
        shade,
        [
            (23, 11),
            (41, 11),
            (42, 21),
            (54, 32),
            (53, 47),
            (44, 58),
            (20, 58),
            (10, 47),
            (10, 32),
            (22, 21),
        ],
    );
    t.facet(
        main,
        [
            (23, 11),
            (34, 12),
            (40, 24),
            (50, 31),
            (48, 46),
            (34, 54),
            (16, 50),
            (10, 34),
            (22, 21),
        ],
    );
    t.facet(
        bright,
        [
            (22, 20),
            (38, 22),
            (24, 30),
            (14, 40),
            (19, 50),
            (10, 44),
            (10, 32),
        ],
    );
    t.facet(WHITE, [(14, 32), (23, 23), (20, 32), (13, 37)]);
    t.facet(GOLD, [(22, 5), (42, 5), (40, 13), (24, 13)]);
    t.facet(SUN, [(22, 5), (42, 5), (41, 8), (22, 8)]);
    t.facet(GOLD, [(19, 16), (45, 16), (43, 22), (20, 22)]);
    t.facet(SUN, [(19, 16), (32, 16), (28, 20), (20, 20)]);
    t.facet(0xff6c38, [(40, 18), (56, 11), (50, 21), (62, 22), (55, 27)]);
    t.facet(SUN, [(39, 17), (57, 11), (47, 19)]);
    t.halo(34, 38, 11, 12, SUN);
    t.halo(34, 38, 9, 10, shade);
    match item {
        SmallPill => t.facet(SUN, [(29, 43), (29, 36), (40, 30), (38, 40)]),
        LargePill => {
            t.halo(34, 38, 6, 6, SUN);
            t.halo(32, 36, 5, 5, shade);
        }
        JadePill => t.facet(ICE, [(34, 30), (40, 39), (37, 44), (31, 44), (28, 39)]),
        RevivePill => {
            t.facet(
                SUN,
                [
                    (26, 35),
                    (31, 37),
                    (34, 30),
                    (37, 37),
                    (42, 35),
                    (37, 43),
                    (31, 43),
                ],
            );
        }
        _ => t.glint(34, 38, 8, SUN),
    }
    t.glint(19, 22, 6, WHITE);
}

pub(super) fn medicine(item: Item) -> Image {
    let mut tile = Tile::new(0x605126);
    if item == Item::Cake {
        cake(&mut tile)
    } else {
        bottle(&mut tile, item)
    }
    tile.finish()
}
fn moonshot(index: usize, tier: usize) -> Image {
    let slot = (index - 8) % 3;
    let air = index >= 11;
    let mut t = Tile::new([0x0b6265, 0x26325c, 0x642431][slot]);
    let hue = [JADE, BLUE, ICE, 0xff9357, 0x99ccff, LILAC, GOLD][tier];
    let y = if air { 11 } else { 0 };
    t.halo(32, 32, 24, 24, 0x143669);
    t.arc(GOLD, [(11, 7), (60, 19), (49, 54)], 4.);
    t.arc(WHITE, [(11, 7), (60, 19), (49, 54)], 1.2);
    t.arc(ICE, [(11, 7), (10, 51), (49, 54)], 1.4);
    if air {
        t.arc(hue, [(6, 14), (26, 3), (55, 7)], 3.);
    }
    let count = if slot == 0 { 3 } else { 1 };
    for i in 0..count {
        let x = if slot == 0 { (i - 1) * 8 } else { 0 };
        let tip = (51 + x, 12 + y + x);
        let tail = (11 + x, 51 - y + x);
        t.arc(INK, [tail, (32 + x, 31 + x), tip], 6.);
        t.arc(hue, [tail, (32 + x, 31 + x), tip], 4.);
        t.arc(WHITE, [tail, (32 + x, 31 + x), tip], 1.4);
        t.facet(
            SUN,
            [
                tip,
                (tip.0 - 12, tip.1 + 3),
                (tip.0 - 4, tip.1 + 5),
                (tip.0 - 3, tip.1 + 11),
            ],
        );
    }
    match slot {
        1 => {
            t.arc(ICE, [(6, 53), (46, 58), (53, 6)], 2.5);
            t.glint(50, 13 + y, 9, WHITE);
        }
        2 => {
            for x in [4, 14] {
                t.facet(GOLD, [(x, 42), (x + 10, 35), (x + 7, 42), (x + 10, 49)]);
            }
        }
        _ => {}
    }
    for n in 0..=tier as i32 {
        t.glint(11 + n * 7, 57, 2, hue);
    }
    t.finish()
}
// Close-up of the silver shuttle and high bun. Draw in the same 2× grid as the bar.
fn embroiderer_shortcut() -> Image {
    let mut t = Tile::new(0x36878b);
    let ink = 0x181d38;
    let gold = 0xf2cd83;
    t.halo(32, 33, 30, 30, 0x6bafaf);
    t.halo(29, 31, 26, 26, 0xffdfad);
    t.facet(
        ink,
        [
            (2, 60),
            (7, 51),
            (22, 42),
            (41, 40),
            (56, 51),
            (64, 66),
            (0, 66),
        ],
    );
    t.facet(
        0x106072,
        [
            (2, 64),
            (11, 50),
            (24, 43),
            (37, 53),
            (43, 43),
            (57, 50),
            (61, 64),
        ],
    );
    t.facet(0xffe3bc, [(24, 35), (41, 35), (41, 45), (34, 55), (24, 44)]);
    t.facet(0xfff6df, [(15, 48), (23, 43), (41, 64), (30, 65)]);
    t.facet(0xd6eee1, [(44, 43), (50, 47), (35, 65), (26, 65)]);
    t.halo(29, 14, 10, 9, ink);
    t.halo(31, 29, 18, 17, ink);
    t.facet(0x373553, [(17, 21), (22, 15), (36, 14), (24, 18), (14, 31)]);
    t.facet(
        0xe89d79,
        [(21, 32), (26, 19), (45, 24), (46, 36), (37, 46), (28, 42)],
    );
    t.facet(
        0xffdab0,
        [
            (24, 34),
            (34, 21),
            (43, 24),
            (46, 35),
            (40, 43),
            (35, 44),
            (28, 40),
        ],
    );
    t.facet(
        ink,
        [
            (33, 16),
            (35, 22),
            (29, 29),
            (23, 32),
            (22, 48),
            (16, 56),
            (18, 39),
            (13, 33),
        ],
    );
    t.facet(
        ink,
        [
            (33, 17),
            (46, 19),
            (49, 30),
            (41, 27),
            (35, 22),
            (36, 27),
            (29, 30),
        ],
    );
    t.facet(ink, [(27, 31), (36, 32), (34, 35), (31, 35)]);
    t.facet(ink, [(40, 32), (46, 31), (43, 35), (41, 35)]);
    t.arc(0x963e53, [(35, 39), (38, 40), (40, 39)], 0.78);
    t.arc(0xfffbe3, [(6, 22), (31, 16), (57, 10)], 1.1);
    t.arc(gold, [(15, 20), (15, 31), (17, 37)], 0.72);
    t.halo(17, 39, 2, 3, 0xacfff3);
    for (x, y) in [(11, 19), (14, 15), (18, 18), (17, 22), (13, 23)] {
        t.halo(x, y, 3, 3, 0xc04462);
    }
    t.halo(15, 19, 2, 2, gold);
    t.glint(52, 11, 4, 0xfffede);
    t.finish()
}

pub(super) fn emblem(index: usize, tier: usize) -> Image {
    if index >= 20 {
        let hue = [JADE, BLUE, ICE, 0x89efcd, 0x99ccff, LILAC, GOLD][tier];
        let mut t = Tile::new(0x21405c);
        t.halo(32, 32, 25, 25, 0x107a79);
        match (index - 20) % 3 {
            0 => {
                t.arc(GOLD, [(6, 34), (14, 61), (37, 47)], 2.);
                for n in 0..3 {
                    let x = 10 + n * 9;
                    t.facet(WHITE, [(x, 49), (x + 24, 9 + n * 5), (x + 4, 50)]);
                    t.glint(x + 24, 9 + n * 5, 4, hue);
                }
            }
            1 => {
                for n in [0, 9] {
                    t.arc(hue, [(6, 38 + n), (38, 11 + n), (55, 32 + n)], 4.);
                }
                t.facet(SUN, [(53, 45), (43, 24), (58, 17), (52, 32)]);
                t.glint(15, 26, 6, WHITE);
            }
            _ => {
                for (x, y) in [(13, 13), (51, 51), (51, 13), (13, 51)] {
                    t.arc(hue, [(32, 32), (x, 32), (x, y)], 3.);
                    t.arc(SUN, [(32, 32), (32, y), (x, y)], 2.);
                }
                t.glint(32, 32, 9, GOLD);
            }
        }
        if index >= 23 {
            t.arc(WHITE, [(6, 14), (32, 0), (58, 14)], 2.);
        }
        for n in 0..=tier as i32 {
            t.glint(11 + n * 7, 57, 2, hue);
        }
        return t.finish();
    }
    if index >= 14 {
        let slot = (index - 14) % 3;
        let hue = [JADE, BLUE, ICE, 0x89efcd, 0x99ccff, LILAC, GOLD][tier];
        let mut t = Tile::new([0x104654, 0x17335a, 0x244466][slot]);
        t.halo(32, 32, 25, 25, 0x137582);
        if index >= 17 {
            t.arc(WHITE, [(8, 13), (30, 1), (53, 9)], 2.);
        }
        t.arc(GOLD, [(32, 13), (32, 54), (23, 52)], 3.);
        for x in [7, 19, 32, 45, 57] {
            t.arc(hue, [(32, 14), ((32 + x) / 2, 16), (x, 34)], 4.);
        }
        t.arc(WHITE, [(7, 34), (32, -4), (57, 34)], 3.);
        for i in 0..=slot as i32 {
            let y = 38 + i * 6;
            t.arc(hue, [(8, y), (30, y + 10), (57, y - 4)], 2.);
        }
        return t.finish();
    }
    if index >= 8 {
        return moonshot(index, tier);
    }
    if index == 4 {
        return medicine(Item::Jinchuang);
    }
    let mut tile = Tile::new(match index {
        1 | 7 => 0x81241d,
        2 => 0x362c72,
        _ => JADE_GLAZE,
    });
    match index {
        0 | 6 => slash(&mut tile, tier, index == 6),
        1 | 7 => cleave(&mut tile, tier, index == 7),
        2 => dash(&mut tile, tier),
        3 => jump(&mut tile),
        _ => swallow(&mut tile),
    }
    tile.finish()
}

#[cfg(test)]
mod tests;
