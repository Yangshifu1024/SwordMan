//! Small faceted inventory illustrations. Rasterize once so the grid can
//! share the same textures as the larger detail view.
use super::ITEMS;
use crate::inventory::Item;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::collections::BTreeMap;

#[derive(Resource)]
pub(crate) struct Icons(pub BTreeMap<Option<Item>, Handle<Image>>);

pub(super) fn load(mut cmd: Commands, mut images: ResMut<Assets<Image>>) {
    cmd.insert_resource(Icons(
        ITEMS
            .into_iter()
            .map(Some)
            .chain([None])
            .map(|item| (item, images.add(paint(item))))
            .collect(),
    ));
}

const SIDE: usize = 96;
const GOLD: u32 = 0xe5a648;
const LIGHT: u32 = 0xffdf92;
const INK: u32 = 0x17263d;
const JADE: u32 = 0x44d5bb;

struct Canvas(Vec<u8>);

impl Canvas {
    // Convex polygons on a 48-unit square. Coordinates progress clockwise.
    fn facet(&mut self, color: u32, points: &[(i32, i32)]) {
        let [_, r, g, b] = color.to_be_bytes();
        for (i, pixel) in self.0.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = 2 * (i % SIDE) as i32 + 1;
            let y = 2 * (i / SIDE) as i32 + 1;
            let mut last = points[points.len() - 1];
            if points.iter().all(|&(u, v)| {
                let (a, b) = last;
                last = (u, v);
                (u - a) * (y - 4 * b) >= (v - b) * (x - 4 * a)
            }) {
                pixel.copy_from_slice(&[r, g, b, 255]);
            }
        }
    }

    fn diamond(&mut self, color: u32, x: i32, y: i32, r: i32) {
        self.facet(color, &[(x, y - r), (x + r, y), (x, y + r), (x - r, y)]);
    }
}

fn paint(item: Option<Item>) -> Image {
    use Item::*;
    let mut c = Canvas(vec![0; SIDE * SIDE * 4]);
    match item {
        None => {
            c.facet(
                0x924b25,
                &[(7, 15), (40, 15), (44, 36), (37, 42), (11, 42), (4, 36)],
            );
            c.facet(GOLD, &[(7, 15), (40, 15), (35, 25), (24, 32), (11, 25)]);
            c.facet(0x713423, &[(9, 15), (40, 15), (24, 28)]);
            c.facet(0xd77c39, &[(13, 4), (34, 4), (29, 15), (18, 15)]);
            c.facet(LIGHT, &[(11, 12), (36, 12), (36, 16), (11, 16)]);
            c.diamond(LIGHT, 24, 28, 9);
            c.diamond(INK, 24, 28, 6);
            c.diamond(JADE, 24, 28, 3);
        }
        Some(Cake) => {
            c.facet(0x479771, &[(2, 26), (24, 17), (46, 26), (35, 41), (15, 41)]);
            c.facet(0xc78746, &[(7, 16), (41, 16), (41, 30), (24, 38), (7, 30)]);
            c.facet(LIGHT, &[(7, 16), (24, 24), (24, 38), (7, 30)]);
            c.facet(0xfff1c9, &[(7, 16), (24, 8), (41, 16), (24, 24)]);
            for (x, y) in [(21, 16), (26, 14), (28, 18)] {
                c.diamond(0xe17223, x, y, 2);
            }
        }
        Some(Sand) => {
            for (x, y, w, h) in [(14, 18, 10, 20), (34, 11, 8, 27), (24, 3, 10, 40)] {
                c.facet(
                    0x188bab,
                    &[
                        (x, y),
                        (x + w, y + 8),
                        (x + w - 2, y + h - 4),
                        (x, y + h),
                        (x - w, y + h - 6),
                        (x - w, y + 8),
                    ],
                );
                c.facet(
                    0x70e5ec,
                    &[(x, y), (x, y + h), (x - w, y + h - 6), (x - w, y + 8)],
                );
                c.facet(
                    0xe2ffff,
                    &[(x, y), (x + w, y + 8), (x, y + 12), (x - w, y + 8)],
                );
            }
            for (x, y) in [(5, 15), (37, 39), (44, 7), (12, 43)] {
                c.diamond(LIGHT, x, y, 3);
            }
        }
        Some(Fang) => {
            c.facet(
                0xceab79,
                &[(7, 4), (32, 6), (34, 21), (29, 34), (15, 45), (19, 26)],
            );
            c.facet(0xffefd4, &[(7, 4), (24, 7), (27, 26), (19, 26)]);
            c.facet(0xffefd4, &[(19, 26), (27, 26), (15, 45)]);
            c.facet(0x996048, &[(6, 7), (31, 5), (32, 11), (8, 14)]);
        }
        Some(Arrow) => {
            c.facet(0xc78c55, &[(4, 39), (30, 13), (35, 19), (10, 45)]);
            c.facet(0x7795a6, &[(12, 18), (43, 4), (30, 36)]);
            c.facet(0xdaf9fd, &[(12, 18), (43, 4), (24, 23)]);
            c.facet(0xc54439, &[(9, 30), (12, 27), (22, 36), (19, 40)]);
        }
        Some(Buckle | Gold) => {
            c.diamond(0xb16737, 24, 25, 21);
            c.diamond(LIGHT, 24, 22, 19);
            c.diamond(GOLD, 24, 23, 15);
            c.diamond(INK, 24, 24, 8);
            if item == Some(Buckle) {
                c.facet(LIGHT, &[(21, 21), (36, 21), (36, 26), (21, 26)]);
            }
        }
        Some(RareGear) => {
            c.facet(0x268182, &[(8, 6), (40, 6), (36, 42), (12, 42)]);
            c.facet(JADE, &[(8, 6), (24, 6), (24, 42), (12, 42)]);
            for y in [6, 36] {
                c.facet(GOLD, &[(7, y), (41, y), (40, y + 6), (8, y + 6)]);
                c.facet(LIGHT, &[(7, y), (41, y), (40, y + 2), (8, y + 2)]);
            }
            c.diamond(INK, 24, 24, 10);
            c.diamond(LIGHT, 24, 24, 7);
            c.diamond(0x159791, 24, 24, 4);
        }
        Some(Quest) => {
            c.facet(LIGHT, &[(7, 5), (34, 5), (41, 43), (14, 43)]);
            for y in [4, 39] {
                c.facet(0xb7733b, &[(4, y), (39, y), (40, y + 5), (5, y + 5)]);
            }
            c.facet(0x724a39, &[(14, 14), (30, 14), (31, 17), (15, 17)]);
            c.facet(0x724a39, &[(15, 20), (26, 20), (27, 23), (16, 23)]);
            c.diamond(0xb63b35, 29, 31, 6);
        }
        Some(medicine) => {
            let (dark, light) = match medicine {
                Jinchuang => (0xb33032, 0xfa7456),
                SmallPill => (0x147475, 0x49dbc0),
                LargePill => (0x504188, 0xb88fea),
                JadePill => (0x3978ac, 0x9edeff),
                _ => (0xb36724, 0xffce54),
            };
            c.facet(dark, &[(18, 8), (30, 8), (30, 20), (18, 20)]);
            c.facet(
                dark,
                &[
                    (18, 16),
                    (30, 16),
                    (40, 25),
                    (40, 36),
                    (33, 44),
                    (15, 44),
                    (8, 36),
                    (8, 25),
                ],
            );
            c.facet(light, &[(18, 16), (26, 16), (22, 37), (8, 36), (8, 25)]);
            c.facet(0xf9e7ce, &[(11, 25), (18, 19), (15, 26), (11, 31)]);
            c.facet(GOLD, &[(15, 4), (33, 4), (32, 10), (16, 10)]);
            c.facet(LIGHT, &[(15, 4), (33, 4), (32, 6), (16, 6)]);
            c.facet(GOLD, &[(14, 13), (34, 13), (34, 17), (14, 17)]);
            c.diamond(LIGHT, 25, 30, 10);
            c.diamond(dark, 25, 30, 6);
            c.diamond(0xfff9e2, 25, 30, 3);
        }
    }
    Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            ..default()
        },
        TextureDimension::D2,
        c.0,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Reuse inventory facets for the six action slots. J and K have airborne variants.
pub(crate) fn emblem(index: usize, tier: usize) -> Image {
    let mut c = Canvas(vec![0; SIDE * SIDE * 4]);
    let ice = 0xc5ffff;
    let teal = 0x34899b;
    match index {
        0 | 6 => {
            c.facet(ice, &[(3, 36), (21, 16), (44, 6), (25, 22)]);
            c.facet(JADE, &[(3, 36), (25, 22), (44, 6), (27, 26)]);
            c.facet(teal, &[(11, 43), (28, 30), (44, 16), (31, 33)]);
            if index == 6 {
                c.facet(GOLD, &[(6, 23), (12, 5), (23, 3)]);
            }
        }
        1 | 7 => {
            c.facet(GOLD, &[(5, 8), (10, 4), (39, 33), (35, 37)]);
            c.facet(LIGHT, &[(16, 24), (25, 15), (44, 32), (32, 42)]);
            c.facet(0xce7132, &[(16, 24), (25, 15), (31, 21), (22, 30)]);
            if index == 7 {
                c.facet(ice, &[(4, 33), (29, 44), (10, 43)]);
                c.diamond(ice, 39, 9, 5);
            }
        }
        2 => {
            for n in [0, 15] {
                c.facet(JADE, &[(5 + n, 7), (27 + n, 24), (14 + n, 24)]);
                c.facet(ice, &[(14 + n, 24), (27 + n, 24), (5 + n, 41)]);
            }
        }
        3 => {
            for n in [0, 14] {
                c.facet(ice, &[(24, 3 + n), (42, 21 + n), (24, 14 + n)]);
                c.facet(JADE, &[(6, 21 + n), (24, 3 + n), (24, 14 + n)]);
            }
        }
        _ => {
            c.facet(ice, &[(2, 6), (26, 19), (22, 26)]);
            c.facet(JADE, &[(22, 24), (46, 7), (30, 29)]);
            c.facet(teal, &[(23, 22), (28, 28), (10, 42)]);
            c.facet(JADE, &[(25, 20), (31, 45), (21, 26)]);
            c.diamond(LIGHT, 25, 17, 5);
        }
    }
    // The three attacks gain one gold notch per breakthrough. Leave the
    // airborne silhouette and the key label untouched.
    for n in 0..tier as i32 {
        let x = 24 + 7 * n - ((tier as i32 - 1) * 7) / 2;
        c.diamond(INK, x, 44, 4);
        c.diamond(LIGHT, x, 44, 3);
    }
    Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            ..default()
        },
        TextureDimension::D2,
        c.0,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Name-card seals. Opposing fish are cut out of round cinnabar; the pine,
/// ridgeline and river are printed in positive relief on a square of paper.
pub(crate) fn seal(product: crate::inventory::Product) -> Image {
    use crate::inventory::Product;
    const PAPER: u32 = 0xffe6b3;
    const PALE: u32 = 0xfff4cf;
    const RED: u32 = 0xc83a29;
    const SHADE: u32 = 0x922c27;
    const SUN: u32 = 0xf96b3c;
    let mut c = Canvas(vec![0; SIDE * SIDE * 4]);
    match product {
        Product::FishSeal => {
            for (radius, color) in [(23, PALE), (22, SHADE), (20, PAPER), (19, RED)] {
                let ring = std::array::from_fn::<_, 12, _>(|i| {
                    let angle = (i as f32 + 0.5) * std::f32::consts::TAU / 12.;
                    let (y, x) = angle.sin_cos();
                    (
                        24 + (x * radius as f32).round() as i32,
                        24 + (y * radius as f32).round() as i32,
                    )
                });
                c.facet(color, &ring);
            }
            for side in [-1, 1] {
                let mut cut = |color, points: &[(i32, i32)]| {
                    let points: Vec<_> = points
                        .iter()
                        .map(|&(x, y)| (24 + side * (x - 24), 24 + side * (y - 24)))
                        .collect();
                    c.facet(color, &points);
                };
                cut(
                    PAPER,
                    &[(9, 19), (15, 14), (23, 12), (32, 17), (21, 22), (12, 22)],
                );
                cut(PALE, &[(9, 19), (15, 14), (23, 12), (19, 18)]);
                cut(0xf7b477, &[(18, 18), (25, 18), (23, 22), (17, 24)]);
                cut(PAPER, &[(27, 17), (34, 12), (34, 18)]);
                cut(PAPER, &[(29, 17), (35, 16), (39, 22)]);
                cut(SHADE, &[(14, 16), (16, 18), (14, 20), (12, 18)]);
            }
        }
        Product::PineSeal => {
            for (lo, color) in [(2, PALE), (3, RED), (5, PAPER)] {
                let hi = 48 - lo;
                c.facet(
                    color,
                    &[
                        (lo + 2, lo),
                        (hi - 2, lo),
                        (hi, lo + 2),
                        (hi, hi - 2),
                        (hi - 2, hi),
                        (lo + 2, hi),
                        (lo, hi - 2),
                        (lo, lo + 2),
                    ],
                );
            }
            // Round sun, overlapping crags and their shadow planes.
            c.facet(
                SUN,
                &[
                    (33, 8),
                    (37, 8),
                    (39, 10),
                    (39, 14),
                    (37, 16),
                    (33, 16),
                    (31, 14),
                    (31, 10),
                ],
            );
            c.facet(SUN, &[(9, 30), (23, 10), (37, 30)]);
            c.facet(RED, &[(23, 10), (37, 30), (27, 30)]);
            c.facet(PAPER, &[(23, 15), (26, 23), (23, 20)]);
            c.facet(PAPER, &[(23, 15), (23, 20), (18, 22)]);
            c.facet(RED, &[(20, 30), (34, 18), (41, 30)]);
            c.facet(SHADE, &[(34, 18), (41, 30), (32, 30)]);
            // One tiered pine near the left bank.
            c.facet(SHADE, &[(12, 15), (14, 15), (16, 34), (12, 34)]);
            for (y, w) in [(10, 5), (15, 6), (20, 7)] {
                c.facet(SHADE, &[(13, y), (13 + w, y + 8), (13 - w, y + 8)]);
            }
            c.facet(RED, &[(7, 31), (20, 31), (29, 34), (7, 34)]);
            c.facet(RED, &[(34, 32), (41, 32), (41, 39), (23, 39)]);
            c.facet(RED, &[(8, 36), (24, 36), (16, 39), (8, 39)]);
        }
        _ => unreachable!("only the two ink-shop seals have a name-card imprint"),
    }
    Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            ..default()
        },
        TextureDimension::D2,
        c.0,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[test]
fn impressions_have_distinct_silhouettes_and_interior_cuts() {
    use crate::inventory::Product;
    let fish = seal(Product::FishSeal).data.unwrap();
    let pine = seal(Product::PineSeal).data.unwrap();
    let at = |pixels: &[u8], x: usize, y: usize| {
        let offset = 4 * (2 * y * SIDE + 2 * x);
        <[u8; 4]>::try_from(&pixels[offset..offset + 4]).unwrap()
    };
    // Round corners versus squared paper and matching dark eyes across the centre.
    assert_eq!(at(&fish, 5, 5)[3], 0);
    assert_eq!(at(&pine, 5, 5)[3], 255);
    assert_eq!(at(&fish, 14, 18), [0x92, 0x2c, 0x27, 255]);
    assert_eq!(at(&fish, 34, 30), [0x92, 0x2c, 0x27, 255]);
    assert_eq!(at(&pine, 35, 12), [0xf9, 0x6b, 0x3c, 255]);
    assert_ne!(at(&fish, 24, 24), at(&pine, 24, 24));
}
