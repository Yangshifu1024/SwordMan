//! Snow light, split fur collars and the same local tools carried in town.
use super::*;

const SNOW: u32 = 0xdaecf3;
const FUR: u32 = 0xeee0c1;
const STEEL: u32 = 0x445670;

pub(super) fn horizon(c: &mut Print) {
    for (i, row) in c.0.as_chunks_mut::<{ W * 4 }>().0.iter_mut().enumerate() {
        let t = (i * 112 / 360).min(112) as u8;
        row.as_chunks_mut::<4>()
            .0
            .fill([39 + t, 69 + t, 99 + t, 255]);
    }
    c.disc(SNOW, 199, 70, 37);
    c.facet(
        0x7596aa,
        &[
            (0, 106),
            (38, 38),
            (96, 111),
            (196, 139),
            (241, 87),
            (256, 101),
            (256, 270),
            (0, 270),
        ],
    );
    c.facet(
        SNOW,
        &[(12, 86), (38, 38), (67, 71), (41, 59), (38, 70), (30, 64)],
    );
    c.facet(
        SNOW,
        &[
            (203, 130),
            (241, 87),
            (256, 101),
            (256, 125),
            (241, 106),
            (237, 117),
            (229, 114),
        ],
    );
    for (x, y) in [(4, 148), (45, 106), (214, 133), (244, 153)] {
        for j in 0..3 {
            let w = 13 + 6 * j;
            let z = y + 20 * j;
            c.facet(0x254858, &[(x - w, z + 42), (x, z), (x + w, z + 42)]);
            c.facet(
                SNOW,
                &[
                    (x - w + 2, z + 34),
                    (x, z),
                    (x + w - 2, z + 34),
                    (x + 6, z + 27),
                    (x - 3, z + 31),
                ],
            );
        }
    }
    for i in 0..59 {
        c.disc(SNOW, (i * 37 + 9) % 256, (i * 63 + 8) % 217, 1 + i % 2);
    }
}

pub(super) fn figure(c: &mut Print, npc: Npc, coat: u32, trim: u32, hair: u32) {
    // A hunter, sentry, scout and ice fisher have different faces and
    // headgear from the four occupations that share their service slots.
    let (body, face) = match npc {
        Granny => (Granny, Keeper),
        Keeper => (Driver, Smith),
        Trader => (Driver, Herbalist),
        Boatman => (Boatman, Inn),
        _ => (npc, npc),
    };
    clothing(c, body, coat, trim);
    features(c, face, hair, trim);
    for dir in [-1, 1] {
        let a = |x, y| (129 + x * dir, y);
        c.facet(
            0x95867a,
            &[
                a(0, 201),
                a(54, 153),
                a(99, 186),
                a(78, 210),
                a(71, 201),
                a(53, 224),
                a(48, 213),
                a(18, 231),
            ],
        );
        c.facet(
            FUR,
            &[
                a(0, 197),
                a(43, 171),
                a(55, 151),
                a(101, 184),
                a(80, 185),
                a(80, 201),
                a(70, 194),
                a(55, 213),
                a(48, 203),
                a(19, 223),
            ],
        );
        c.facet(0xfff5d8, &[a(7, 198), a(59, 162), a(45, 190), a(32, 185)]);
        c.stroke(trim, a(8, 201), a(40, 216), 2);
    }
    c.disc(GOLD, 129, 205, 10);
    c.disc(RED, 129, 205, 7);
    c.facet(SUN, &[(129, 198), (132, 204), (129, 209), (126, 204)]);
    match npc {
        Keeper => {
            c.facet(RED, &[(93, 3), (128, 13), (147, 47), (122, 45)]);
            c.facet(
                STEEL,
                &[
                    (48, 95),
                    (74, 45),
                    (121, 30),
                    (170, 45),
                    (198, 83),
                    (152, 75),
                ],
            );
            c.facet(INK, &[(48, 95), (74, 45), (121, 30), (93, 83)]);
            c.stroke(GOLD, (52, 94), (193, 78), 3);
            c.disc(GOLD, 135, 78, 9);
            tools(c, Boatman);
            c.facet(SNOW, &[(227, 61), (252, 9), (247, 63)]);
            c.facet(0x93b6ce, &[(237, 62), (252, 9), (247, 63)]);
            c.facet(RED, &[(238, 62), (248, 105), (227, 92), (215, 104)]);
        }
        Granny | Boatman => {
            let cap = if npc == Granny { 0x594034 } else { coat };
            c.facet(
                shade(cap),
                &[(53, 93), (76, 34), (117, 13), (173, 31), (200, 88)],
            );
            c.facet(cap, &[(95, 81), (117, 13), (173, 31), (200, 88)]);
            c.facet(
                FUR,
                &[
                    (47, 94),
                    (57, 77),
                    (165, 67),
                    (197, 74),
                    (202, 93),
                    (155, 84),
                    (83, 96),
                ],
            );
            if npc == Granny {
                // A brass-tipped crossbow across the lower frame.
                c.stroke(WOOD, (8, 268), (218, 204), 8);
                c.stroke(INK, (34, 252), (207, 226), 4);
                c.stroke(GOLD, (31, 253), (214, 222), 1);
                c.stroke(STEEL, (141, 165), (211, 263), 6);
                c.stroke(GOLD, (137, 163), (146, 174), 7);
                c.facet(SNOW, &[(193, 207), (245, 187), (204, 212)]);
            } else {
                tools(c, Boatman);
                c.stroke(GOLD, (222, 61), (254, 68), 4);
                c.stroke(INK, (69, 134), (55, 207), 6);
                c.disc(RED, 55, 207, 9);
            }
        }
        Trader => {
            c.stroke(RED, (62, 83), (187, 74), 8);
            c.stroke(GOLD, (62, 79), (187, 70), 1);
            c.stroke(WOOD, (231, 32), (212, 268), 4);
            c.disc(GOLD, 231, 32, 6);
            c.facet(RED, &[(231, 41), (256, 34), (256, 112), (225, 145)]);
            c.stroke(GOLD, (228, 69), (256, 62), 4);
            c.stroke(SNOW, (55, 207), (31, 258), 11);
            c.stroke(GOLD, (52, 215), (48, 224), 12);
        }
        _ => tools(c, npc),
    }
}
