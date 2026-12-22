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
pub(super) struct Icons(pub BTreeMap<Option<Item>, Handle<Image>>);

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
        for (i, pixel) in self.0.chunks_exact_mut(4).enumerate() {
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
