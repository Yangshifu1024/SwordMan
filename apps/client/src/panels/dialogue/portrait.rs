//! Ink-coloured, faceted portraits. The clothing, headwear and tools follow
//! the physical residents. Draw once at 2× and reuse for every conversation.
use crate::{quests::Npc, scene::City};
mod winter;
use Npc::*;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const W: usize = 512;
const H: usize = 540;
type Point = (i32, i32);
struct Print(Vec<u8>);

impl Print {
    // Fill horizontal spans with a half-open edge convention. Concave ridges
    // and the narrow rim of a hat share the same antialiasing at 2×.
    fn facet(&mut self, colour: u32, path: &[Point]) {
        let [_, r, g, b] = colour.to_be_bytes();
        let min = path.iter().map(|v| v.1 * 2).min().unwrap().max(0);
        let max = path.iter().map(|v| v.1 * 2).max().unwrap().min(H as i32);
        let mut cuts = Vec::with_capacity(path.len());
        for y in min..max {
            let mut prev = path[path.len() - 1];
            cuts.clear();
            for &(x1, y1) in path {
                let (x0, y0) = prev;
                prev = (x1, y1);
                if (2 * y0 <= y) != (2 * y1 <= y) {
                    let x = 2. * x0 as f32
                        + (y as f32 + 0.5 - 2. * y0 as f32) * (x1 - x0) as f32 / (y1 - y0) as f32;
                    cuts.push((x.round() as usize).min(W));
                }
            }
            cuts.sort_unstable();
            for &[a, bound] in cuts.as_chunks::<2>().0 {
                let row = y as usize * W;
                self.0[4 * (row + a)..4 * (row + bound)]
                    .as_chunks_mut::<4>()
                    .0
                    .fill([r, g, b, 255]);
            }
        }
    }

    fn disc(&mut self, col: u32, x: i32, y: i32, r: i32) {
        let ring: [Point; 16] = std::array::from_fn(|i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 16.).sin_cos();
            (
                x + (c * r as f32).round() as i32,
                y + (s * r as f32).round() as i32,
            )
        });
        self.facet(col, &ring);
    }

    fn stroke(&mut self, col: u32, (x, y): Point, (u, v): Point, width: i32) {
        let (a, b) = if (x - u).abs() > (y - v).abs() {
            (0, width)
        } else {
            (width, 0)
        };
        self.facet(
            col,
            &[
                (x - a, y - b),
                (x + a, y + b),
                (u + a, v + b),
                (u - a, v - b),
            ],
        );
    }
}

const INK: u32 = 0x1c2031;
const GOLD: u32 = 0xf7bb59;
const SUN: u32 = 0xffecae;
const PAPER: u32 = 0xffe5c4;
const WOOD: u32 = 0x77472e;
const RED: u32 = 0xa43e2b;

fn shade(col: u32) -> u32 {
    ((col & 0xfefefe) >> 1) + ((col & 0xfcfcfc) >> 2)
}

fn horizon(c: &mut Print, npc: Npc) {
    let dusk = match npc {
        Smith | Inn | Driver => [160., 86., 85.],
        Granny | Herbalist | Keeper => [51., 127., 107.],
        Ink | Clerk => [67., 82., 135.],
        _ => [59., 127., 145.],
    };
    for (i, row) in c.0.as_chunks_mut::<{ W * 4 }>().0.iter_mut().enumerate() {
        let t = (i as f32 / 345.).min(1.);
        let channel = |a: f32, b: f32| (a + (b - a) * t) as u8;
        let colour = [
            channel(dusk[0], 236.),
            channel(dusk[1], 208.),
            channel(dusk[2], 158.),
            255,
        ];
        row.as_chunks_mut::<4>().0.fill(colour);
    }
    c.disc(0xfac779, 187, 75, 49);
    c.disc(SUN, 187, 75, 45);
    c.facet(0xf9daad, &[(133, 64), (252, 64), (209, 69), (157, 68)]);
    c.facet(
        0xbad2bd,
        &[(0, 87), (36, 84), (90, 89), (109, 89), (50, 94), (0, 94)],
    );
    c.facet(
        0x8dada1,
        &[
            (0, 113),
            (39, 104),
            (61, 69),
            (108, 111),
            (170, 156),
            (199, 119),
            (221, 104),
            (256, 60),
            (256, 270),
            (0, 270),
        ],
    );
    c.facet(
        0x507f82,
        &[
            (0, 162),
            (34, 116),
            (48, 135),
            (91, 152),
            (176, 164),
            (216, 125),
            (256, 112),
            (256, 270),
            (0, 270),
        ],
    );
    c.facet(
        0x2c5765,
        &[
            (0, 154),
            (33, 184),
            (49, 170),
            (138, 210),
            (193, 171),
            (232, 150),
            (256, 121),
            (256, 270),
            (0, 270),
        ],
    );
    c.facet(
        0x1c4052,
        &[
            (0, 172),
            (45, 195),
            (163, 232),
            (223, 191),
            (256, 163),
            (256, 270),
            (0, 270),
        ],
    );
    for (x, y, r) in [(13, 126, 13), (32, 155, 11), (239, 127, 9), (252, 91, 13)] {
        for i in 0..4 {
            let w = r * (4 + i) / 7;
            let v = y + r * i;
            c.facet(
                0x26505a,
                &[
                    (x, v),
                    (x + w, v + r * 2),
                    (x, v + r * 2 - 3),
                    (x - w, v + r * 2),
                ],
            );
        }
    }
    for (x, y) in [(78, 42), (210, 17), (228, 33)] {
        c.facet(
            0x2a545d,
            &[
                (x - 10, y - 3),
                (x, y),
                (x + 8, y - 6),
                (x + 2, y),
                (x, y + 4),
                (x - 3, y),
            ],
        );
    }
}

fn clothing(c: &mut Print, npc: Npc, coat: u32, trim: u32) {
    if npc == Herbalist {
        c.facet(0x844728, &[(6, 162), (94, 156), (81, 246), (10, 247)]);
        for i in 0..4 {
            c.stroke(0xd49549, (7, 164 + i * 16), (85, 161 + i * 16), 3);
        }
        for (x, y) in [
            (18, 119),
            (52, 82),
            (27, 101),
            (11, 143),
            (63, 111),
            (38, 121),
        ] {
            c.facet(
                0x286140,
                &[(54, 171), (x + 8, y + 24), (x, y), (x - 7, y + 23)],
            );
            c.facet(0x8fb945, &[(54, 171), (x, y), (x - 7, y + 23)]);
        }
        for (x, y) in [(24, 114), (48, 134), (13, 143)] {
            c.disc(PAPER, x, y, 8);
            c.disc(GOLD, x, y, 4);
        }
    }
    if npc == Trader {
        c.stroke(WOOD, (0, 180), (256, 158), 7);
        c.stroke(0xde9f50, (0, 175), (256, 153), 1);
        for x in [13, 240] {
            c.stroke(GOLD, (x, 178 - x / 12), (x, 250), 2);
        }
    }
    let sleeve = if matches!(npc, Coach | Smith | Ink) {
        PAPER
    } else {
        coat
    };
    let edge = if matches!(npc, Coach | Smith | Trader) {
        1
    } else {
        21
    };
    c.facet(
        shade(sleeve),
        &[
            (edge, 270),
            (edge + 19, 211),
            (72, 183),
            (111, 161),
            (148, 161),
            (182, 179),
            (234, 206),
            (256 - edge, 270),
        ],
    );
    c.facet(
        sleeve,
        &[
            (edge + 10, 270),
            (edge + 18, 213),
            (74, 185),
            (49, 221),
            (54, 270),
        ],
    );
    c.facet(
        sleeve,
        &[(183, 181), (234, 206), (256 - edge, 270), (225, 270)],
    );
    c.facet(
        shade(coat),
        &[
            (42, 270),
            (76, 184),
            (111, 154),
            (155, 161),
            (198, 194),
            (225, 270),
        ],
    );
    c.facet(
        coat,
        &[(58, 270), (80, 185), (112, 155), (178, 230), (132, 270)],
    );
    c.facet(coat, &[(184, 187), (203, 193), (218, 270), (177, 243)]);
    c.facet(
        0xb46947,
        &[(99, 132), (153, 141), (162, 171), (143, 214), (91, 171)],
    );
    c.facet(
        0xe6a16c,
        &[(144, 171), (157, 154), (162, 171), (144, 209), (117, 173)],
    );
    c.facet(
        shade(trim),
        &[(159, 159), (180, 181), (149, 237), (137, 212)],
    );
    c.facet(trim, &[(163, 163), (174, 172), (144, 224), (141, 213)]);
    c.facet(
        trim,
        &[
            (83, 171),
            (95, 156),
            (152, 225),
            (168, 270),
            (151, 270),
            (133, 229),
        ],
    );
    c.facet(
        shade(trim),
        &[(84, 169), (145, 230), (151, 270), (125, 232), (68, 184)],
    );
    if matches!(npc, Smith | Ink) {
        for x in [83, 174] {
            c.stroke(0x3e2524, (x, 177), (x + 5, 219), 5);
        }
        c.facet(
            if npc == Smith { 0x4a2924 } else { 0x182835 },
            &[(53, 270), (78, 213), (181, 208), (204, 270)],
        );
        for x in [88, 175] {
            c.disc(GOLD, x, 220, 4);
        }
        c.stroke(shade(trim), (73, 235), (190, 230), 1);
    }
    if npc == Keeper {
        for i in 0..10 {
            let x = 54 + 17 * i;
            c.facet(
                if i % 2 == 0 { 0xc98e41 } else { 0xeebc68 },
                &[
                    (x, 179),
                    (x + 14, 167),
                    (x + 2 * i - 11, 241 + (i % 3) * 8),
                    (x + 2 * i - 27, 232),
                ],
            );
        }
    }
}

fn features(c: &mut Print, npc: Npc, hair: u32, trim: u32) {
    let soft = matches!(npc, Inn | Granny | Herbalist);
    let dark = matches!(npc, Smith | Boatman | Driver | Keeper);
    let skin = if soft {
        0xffc093
    } else if dark {
        0xcb8351
    } else {
        0xf0a96c
    };
    let light = if soft {
        0xffdbb4
    } else if dark {
        0xefa568
    } else {
        0xffc589
    };
    let cheek = if soft { 0xdf8a68 } else { 0xac5b3a };
    if !matches!(npc, Boatman | Keeper | Clerk | Smith | Trader) {
        c.disc(shade(hair), 110, 45, 30);
        c.facet(hair, &[(82, 45), (94, 20), (114, 14), (132, 29), (136, 48)]);
        c.stroke(trim, (76, 54), (149, 40), 3);
        c.disc(GOLD, 148, 40, 7);
        c.disc(SUN, 150, 38, 3);
    }
    c.facet(
        shade(hair),
        &[
            (60, 90),
            (78, 59),
            (109, 44),
            (149, 45),
            (175, 58),
            (192, 89),
            (182, 157),
            (84, 170),
            (66, 145),
        ],
    );
    c.facet(
        cheek,
        &[
            (77, 107),
            (103, 72),
            (162, 65),
            (186, 90),
            (184, 142),
            (161, 172),
            (137, 179),
            (98, 158),
        ],
    );
    c.facet(
        skin,
        &[
            (98, 105),
            (109, 74),
            (173, 74),
            (186, 97),
            (182, 141),
            (161, 168),
            (137, 175),
            (108, 157),
        ],
    );
    c.facet(
        light,
        &[
            (114, 96),
            (167, 79),
            (178, 91),
            (182, 116),
            (165, 137),
            (141, 133),
            (131, 150),
            (113, 145),
        ],
    );
    c.facet(light, &[(132, 159), (162, 157), (152, 172), (141, 174)]);
    c.facet(cheek, &[(148, 118), (146, 143), (156, 140)]);
    c.facet(SUN, &[(147, 122), (157, 138), (151, 139)]);
    c.facet(
        skin,
        &[(75, 115), (91, 123), (93, 146), (78, 142), (69, 128)],
    );
    c.facet(cheek, &[(75, 121), (86, 127), (84, 138), (78, 129)]);
    if soft {
        c.disc(GOLD, 83, 146, 4);
        c.disc(trim, 83, 155, 3);
    }
    c.facet(
        hair,
        &[
            (60, 90),
            (87, 53),
            (139, 43),
            (175, 58),
            (192, 89),
            (160, 83),
            (146, 75),
            (133, 91),
            (110, 98),
            (95, 128),
            (85, 113),
            (66, 118),
        ],
    );
    c.facet(
        shade(hair),
        &[
            (79, 88),
            (115, 61),
            (152, 52),
            (138, 82),
            (106, 97),
            (94, 131),
            (86, 120),
        ],
    );
    c.facet(hair, &[(87, 119), (106, 91), (104, 139), (97, 153)]);
    c.facet(cheek, &[(133, 150), (161, 150), (153, 155), (144, 155)]);
    let smile = matches!(npc, Inn | Granny | Herbalist | Trader);
    let mouth = if soft { 0x963e37 } else { 0x602d2b };
    let corner = if smile { 147 } else { 151 };
    c.stroke(mouth, (135, corner), (145, 152), 1);
    c.stroke(mouth, (145, 152), (160, corner), 1);
    if matches!(npc, Keeper | Smith | Coach | Boatman) {
        let tip = match npc {
            Keeper => 218,
            Boatman => 198,
            _ => 187,
        };
        c.facet(
            hair,
            &[
                (108, 142),
                (133, 162),
                (164, 163),
                (180, 144),
                (173, 170),
                (147, tip),
                (119, 169),
            ],
        );
        c.facet(
            shade(hair),
            &[(114, 152), (142, 168), (147, tip), (121, 174)],
        );
    }
    if matches!(npc, Keeper | Coach | Trader | Boatman) {
        c.facet(hair, &[(149, 143), (132, 143), (116, 157), (146, 150)]);
        c.facet(hair, &[(150, 143), (162, 143), (174, 155), (154, 150)]);
    }
    let high = match npc {
        Coach | Smith => 5,
        Granny | Driver => -4,
        Inn | Herbalist | Trader => -2,
        _ => 1,
    };
    for (x, dir) in [(140, -1), (158, 1)] {
        let w = if dir == -1 { 28 } else { 21 };
        c.stroke(
            if npc == Granny { 0x897461 } else { hair },
            (x, 110 + high),
            (x + dir * w, 106 - high),
            2,
        );
        if matches!(npc, Granny | Trader) {
            let mid = (x + dir * w / 2, 120);
            c.stroke(INK, (x, 125), mid, 2);
            c.stroke(INK, mid, (x + dir * w, 125), 2);
            c.stroke(cheek, (x + dir * 12, 131), (x + dir * w, 129), 1);
            continue;
        }
        let down = if smile { 2 } else { -3 };
        let eye = if matches!(npc, Herbalist | Inn | Driver) {
            6
        } else {
            4
        };
        let lid = 126 - eye;
        c.facet(
            INK,
            &[
                (x, lid),
                (x + dir * w, lid + down),
                (x + dir * w * 2 / 3, lid + 4),
                (x + dir * 4, lid + 4),
            ],
        );
        c.disc(INK, x + dir * 10, 126, eye);
        c.disc(PAPER, x + dir * 10 + 1, 124, 1);
    }
    match npc {
        Clerk => {
            c.facet(INK, &[(70, 87), (65, 19), (154, 11), (177, 25), (187, 90)]);
            c.facet(0x303047, &[(65, 19), (101, 33), (177, 25), (154, 11)]);
            c.facet(0x30364e, &[(101, 33), (177, 25), (187, 90), (108, 92)]);
            c.stroke(0x42798e, (63, 84), (193, 78), 7);
            c.disc(GOLD, 144, 79, 7);
        }
        Boatman | Trader => {
            let brim = if npc == Trader { (52, 203) } else { (20, 238) };
            c.facet(
                if npc == Trader { WOOD } else { 0xc38739 },
                &[
                    (brim.0, 84),
                    (98, 32),
                    (153, 32),
                    (brim.1, 84),
                    (162, 95),
                    (73, 96),
                ],
            );
            c.facet(GOLD, &[(brim.0, 84), (96, 31), (134, 32), (125, 86)]);
            c.facet(0xffde83, &[(brim.0, 84), (96, 31), (112, 32), (68, 86)]);
            c.stroke(shade(GOLD), (brim.0, 84), (brim.1, 84), 2);
            c.stroke(trim, (86, 86), (99, 158), 1);
        }
        Smith | Driver | Coach => {
            let band = if npc == Smith { RED } else { trim };
            c.facet(
                band,
                &[
                    (61, 74),
                    (121, 74),
                    (188, 66),
                    (191, 83),
                    (117, 91),
                    (58, 88),
                ],
            );
            c.facet(
                shade(band),
                &[(65, 73), (29, 102), (53, 95), (21, 139), (75, 105)],
            );
            c.stroke(
                if npc == Smith { 0xef6946 } else { PAPER },
                (64, 74),
                (184, 70),
                1,
            );
        }
        _ => {}
    }
}

fn tools(c: &mut Print, npc: Npc) {
    match npc {
        Smith => {
            c.stroke(WOOD, (212, 136), (241, 273), 8);
            c.facet(
                0x2d3547,
                &[
                    (181, 137),
                    (221, 120),
                    (246, 129),
                    (253, 174),
                    (205, 192),
                    (187, 179),
                ],
            );
            c.facet(0x667887, &[(181, 137), (221, 120), (246, 129), (202, 149)]);
            c.facet(0x99b3be, &[(181, 137), (202, 149), (205, 192), (187, 179)]);
            c.stroke(0xd2e1cf, (182, 137), (202, 149), 2);
            c.stroke(GOLD, (221, 140), (229, 182), 2);
        }
        Herbalist => {
            c.stroke(WOOD, (191, 209), (199, 270), 3);
            c.stroke(GOLD, (139, 205), (246, 192), 3);
            for x in [151, 233] {
                let y = if x == 151 { 204 } else { 194 };
                c.stroke(GOLD, (x, y), (x - 19, y + 37), 1);
                c.stroke(GOLD, (x, y), (x + 19, y + 37), 1);
                c.facet(
                    0xc7914f,
                    &[
                        (x - 19, y + 37),
                        (x + 19, y + 37),
                        (x + 11, y + 47),
                        (x - 8, y + 47),
                    ],
                );
                c.stroke(SUN, (x - 19, y + 37), (x + 19, y + 37), 2);
            }
        }
        Clerk => {
            for i in 0..3 {
                let x = 18 + 20 * i;
                let y = 133 + 13 * i;
                c.stroke(0xb57339, (x, y), (x + 23, 270), 10);
                c.stroke(PAPER, (x, y), (x + 23, 270), 8);
                c.stroke(RED, (x + 14, 208), (x + 15, 217), 10);
                c.disc(WOOD, x, y, 7);
                c.disc(SUN, x, y, 4);
            }
        }
        Keeper | Boatman => {
            c.stroke(WOOD, (239, 61), (197, 268), 6);
            c.stroke(0xecc678, (245, 61), (203, 268), 1);
            for i in 0..4 {
                c.stroke(
                    GOLD,
                    (238 - i * 11, 66 + 55 * i),
                    (236 - i * 11, 74 + 55 * i),
                    7,
                );
            }
            if npc == Keeper {
                c.stroke(GOLD, (210, 54), (255, 65), 5);
                c.stroke(GOLD, (211, 54), (209, 78), 4);
            }
        }
        Coach => {
            c.facet(
                WOOD,
                &[(188, 267), (234, 13), (241, 2), (249, 23), (201, 273)],
            );
            c.facet(
                0xd69450,
                &[(188, 267), (234, 13), (241, 2), (238, 27), (195, 267)],
            );
            c.stroke(GOLD, (188, 177), (227, 184), 4);
        }
        Granny => {
            for (x, y) in [(95, 231), (132, 216), (158, 224), (187, 232), (120, 237)] {
                c.disc(GOLD, x, y, 21);
                c.disc(PAPER, x, y - 7, 17);
            }
            c.facet(
                WOOD,
                &[(28, 229), (127, 245), (226, 227), (186, 270), (76, 270)],
            );
            c.stroke(GOLD, (28, 229), (127, 245), 2);
            c.stroke(GOLD, (127, 245), (226, 227), 2);
        }
        Inn => {
            c.facet(WOOD, &[(19, 167), (85, 158), (101, 270), (29, 270)]);
            c.facet(0x215974, &[(18, 162), (84, 153), (100, 264), (27, 266)]);
            c.stroke(GOLD, (31, 161), (42, 263), 1);
            c.stroke(PAPER, (65, 169), (69, 211), 9);
            for i in 0..3 {
                c.stroke(INK, (62 + i, 176 + i * 12), (68 + i, 175 + i * 12), 2);
                let x = 174 + i * 22;
                c.disc(GOLD, x, 212, 9);
                c.disc(WOOD, x, 212, 4);
                c.stroke(GOLD, (x, 220), (x, 256), 3);
                c.stroke(GOLD, (x, 250), (x + 8, 250), 4);
            }
        }
        Ink => {
            c.facet(WOOD, &[(12, 171), (104, 157), (117, 264), (25, 270)]);
            c.stroke(GOLD, (13, 172), (104, 158), 2);
            for i in 0..3 {
                let x = 32 + 27 * i;
                let y = 177 - 4 * i;
                c.stroke(shade(INK), (x, y), (x + 11, y + 78), 11);
                c.stroke(INK, (x + 2, y), (x + 12, y + 77), 8);
                c.stroke(GOLD, (x + 2, y + 12), (x + 4, y + 24), 4);
                c.stroke(GOLD, (x + 6, y + 37), (x + 9, y + 58), 1);
            }
        }
        Driver => {
            c.stroke(WOOD, (46, 174), (54, 223), 6);
            c.disc(GOLD, 55, 225, 15);
            c.facet(GOLD, &[(40, 225), (70, 223), (82, 249), (32, 255)]);
            c.stroke(SUN, (32, 255), (82, 249), 3);
            c.disc(GOLD, 203, 211, 33);
            c.disc(WOOD, 203, 211, 26);
            c.disc(GOLD, 203, 211, 20);
            c.disc(WOOD, 203, 211, 16);
        }
        Trader => {
            for x in [13, 240] {
                c.facet(
                    WOOD,
                    &[(x - 26, 199), (x + 26, 199), (x + 26, 271), (x - 26, 271)],
                );
                c.stroke(GOLD, (x - 26, 217), (x + 26, 217), 3);
                c.stroke(GOLD, (x, 201), (x, 271), 3);
            }
        }
    }
}

pub(super) fn draw(npc: Npc, city: City) -> Image {
    let west = city == City::Chixia;
    let north = city == City::Beiming;
    let (coat, trim, hair) = match npc {
        Inn => (0xab5574, 0xfcbd89, 0x352337),
        Clerk => (0x3b6796, 0xbce1dd, INK),
        Keeper => (0x526b55, 0xd6ac5b, 0xd3d0b7),
        Coach => (0x667f8c, 0xf2e7ca, 0x403942),
        Smith => (0x663b2d, 0xe89b4d, INK),
        Granny => (0x746296, 0xe5c0d0, 0xf1ebda),
        Ink => (0x254857, 0x6db1ac, INK),
        Herbalist => (0x317e6b, 0xd5eac2, 0x45332e),
        Trader => (0xa8672e, 0xfed16b, INK),
        Boatman => (0x286388, 0xa9d2c6, 0x342d32),
        Driver => (0x784132, 0xe0b163, 0x493329),
    };
    let mut c = Print(vec![0; W * H * 4]);
    if north {
        winter::horizon(&mut c);
    } else {
        horizon(&mut c, npc);
    }
    let (coat, trim) = if city == City::Tianque {
        c.facet(
            0x42667f,
            &[
                (0, 80),
                (58, 26),
                (125, 83),
                (195, 19),
                (255, 79),
                (255, 118),
                (0, 118),
            ],
        );
        c.facet(0xecc987, &[(0, 79), (58, 20), (125, 80), (58, 31)]);
        (crate::residents::sky_dye(npc), 0xffdf9a)
    } else if west {
        // Light catches the windward facets of the western mesa.
        c.facet(
            0xb8623c,
            &[
                (0, 123),
                (16, 88),
                (58, 89),
                (74, 127),
                (159, 163),
                (198, 92),
                (249, 93),
                (256, 107),
                (256, 270),
                (0, 270),
            ],
        );
        c.facet(
            0xeea761,
            &[(0, 123), (16, 88), (39, 88), (28, 142), (0, 166)],
        );
        c.facet(
            0x793c37,
            &[
                (196, 131),
                (208, 93),
                (223, 93),
                (238, 148),
                (256, 158),
                (256, 200),
            ],
        );
        c.facet(
            0xdda052,
            &[
                (0, 174),
                (74, 155),
                (188, 173),
                (256, 129),
                (256, 270),
                (0, 270),
            ],
        );
        (crate::residents::desert_dye(npc), 0xf6c571)
    } else if north {
        crate::residents::winter_palette(npc)
    } else {
        (coat, trim)
    };
    if north {
        winter::figure(&mut c, npc, coat, trim, hair);
    } else {
        clothing(&mut c, npc, coat, trim);
        features(&mut c, npc, hair, trim);
    }
    if west {
        let blue = 0x194966;
        // Folded sun cloth and a pendant over the travelling mantle.
        c.facet(
            shade(coat),
            &[
                (52, 160),
                (105, 189),
                (152, 185),
                (202, 158),
                (190, 211),
                (114, 222),
                (56, 193),
            ],
        );
        c.facet(
            blue,
            &[
                (54, 153),
                (113, 184),
                (166, 181),
                (196, 158),
                (185, 189),
                (114, 209),
                (61, 182),
            ],
        );
        c.stroke(trim, (61, 182), (114, 209), 2);
        c.stroke(trim, (114, 209), (185, 189), 2);
        c.disc(trim, 115, 202, 10);
        c.disc(0x377578, 115, 202, 6);
        c.facet(SUN, &[(113, 202), (116, 197), (118, 202), (115, 205)]);
        if matches!(npc, Clerk | Keeper | Boatman | Coach) {
            c.facet(
                blue,
                &[
                    (61, 76),
                    (94, 55),
                    (172, 52),
                    (191, 66),
                    (127, 64),
                    (63, 88),
                ],
            );
            c.stroke(trim, (66, 84), (130, 62), 2);
            c.disc(trim, 147, 59, 6);
        } else {
            c.stroke(trim, (173, 121), (179, 151), 2);
            c.disc(trim, 179, 152, 6);
            c.disc(blue, 179, 152, 3);
        }
    }
    if !north {
        tools(&mut c, npc);
    }
    Image::new(
        Extent3d {
            width: W as u32,
            height: H as u32,
            ..default()
        },
        TextureDimension::D2,
        c.0,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[test]
fn residents_have_distinct_opaque_portraits() {
    let mut art = std::collections::BTreeSet::new();
    for npc in Npc::ALL.into_iter().chain([Npc::Driver]) {
        for city in City::ALL {
            let data = draw(npc, city).data.unwrap();
            assert_eq!(data.len(), W * H * 4);
            assert!(data.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            assert!(art.insert(data));
        }
    }
}
