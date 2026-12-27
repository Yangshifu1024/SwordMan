//! Utility miniatures share the action bar’s jade ground and inset ring.
use super::*;
use crate::hud::shortcuts::Shortcut;

const BRASS: u32 = 0xd78733;
const SILK: u32 = 0xffd584;
const RED: u32 = 0xe64128;
const CRIMSON: u32 = 0x9e2632;
const TEAL: u32 = 0x109c98;
const DEEP: u32 = 0x0d5263;

pub(in crate::hud) fn shortcut(action: Shortcut) -> Image {
    use Shortcut::*;
    let mut t = Tile::new(JADE_GLAZE);
    match action {
        Interact => lantern(&mut t),
        Character => swordsman(&mut t),
        Skills => blades(&mut t),
        Bag => pouch(&mut t),
        Map => landscape(&mut t),
        Training => taiji(&mut t),
        Tasks => edict(&mut t),
        Leave => pavilion(&mut t),
    }
    t.finish()
}

pub(in crate::hud) fn character_icon(school: crate::character::School) -> Image {
    use crate::character::School;
    let mut t = Tile::new(JADE_GLAZE);
    match school {
        School::Swordsman => swordsman(&mut t),
        School::Archer => archer(&mut t),
        School::Umbrella => umbrella(&mut t),
        School::Embroiderer => return embroiderer_shortcut(),
    }
    t.finish()
}

fn band(t: &mut Tile, color: u32, x: i32, y: i32, w: i32, h: i32) {
    t.facet(color, [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]);
}

// A hanging lantern with a three-dot cutout in the paper.
fn lantern(t: &mut Tile) {
    t.halo(32, 11, 8, 8, GOLD);
    t.halo(32, 11, 5, 5, INK);
    t.facet(RED, [(28, 44), (36, 44), (40, 61), (32, 57), (25, 61)]);
    t.halo(32, 29, 25, 18, CRIMSON);
    t.halo(32, 27, 24, 17, RED);
    t.halo(32, 27, 18, 17, GOLD);
    t.halo(32, 27, 12, 17, SILK);
    for y in [9, 42] {
        band(t, INK, 16, y, 32, 7);
        band(t, SILK, 19, y, 26, 3);
    }
    for x in [21, 32, 43] {
        t.halo(x, 28, 3, 3, INK);
    }
    t.halo(32, 49, 4, 4, JADE);
}

// Kestrel's upturned brim, narrow eye opening and trailing red scarf.
fn swordsman(t: &mut Tile) {
    t.facet(TEAL, [(5, 57), (10, 45), (29, 36), (51, 44), (58, 57)]);
    t.facet(JADE, [(9, 47), (19, 43), (34, 58), (26, 58)]);
    t.facet(DEEP, [(26, 57), (47, 42), (54, 47), (43, 57)]);
    t.facet(RED, [(27, 37), (49, 33), (62, 26), (57, 37), (42, 41)]);
    t.facet(INK, [(14, 21), (48, 21), (40, 44), (24, 44)]);
    t.facet(SILK, [(17, 27), (41, 28), (35, 33), (20, 32)]);
    t.facet(
        CRIMSON,
        [(14, 34), (28, 39), (47, 34), (43, 45), (29, 50), (18, 44)],
    );
    t.facet(FIRE, [(14, 34), (32, 40), (46, 35), (33, 45), (20, 41)]);
    t.facet(BRASS, [(2, 21), (29, 5), (60, 21), (49, 28), (12, 28)]);
    t.facet(SILK, [(2, 21), (29, 5), (41, 23)]);
    t.facet(GOLD, [(12, 23), (29, 5), (25, 23)]);
    t.facet(RED, [(22, 10), (29, 4), (40, 11)]);
    t.facet(SUN, [(1, 19), (29, 23), (61, 19), (51, 25), (12, 25)]);
}

// Moonchaser's high ponytail with white feather, recurve bow and quiver fletching.
fn archer(t: &mut Tile) {
    // White-fletched arrows rising behind the right shoulder.
    for (x, y) in [(41, 19), (47, 22), (52, 27)] {
        t.facet(WHITE, [(x, y), (x + 5, y - 5), (x + 6, y), (x + 1, y + 6)]);
        t.facet(
            BRASS,
            [
                (x - 9, y + 17),
                (x - 1, y + 3),
                (x + 1, y + 5),
                (x - 7, y + 19),
            ],
        );
    }
    // Bamboo quiver body behind right shoulder.
    t.facet(BRASS, [(33, 35), (43, 31), (47, 47), (35, 52)]);
    t.facet(GOLD, [(33, 35), (43, 31), (45, 35), (35, 39)]);
    // Flowing red ribbon behind neck and shoulder.
    t.facet(RED, [(31, 36), (51, 36), (62, 31), (57, 42), (40, 44)]);
    // Indigo-teal martial tunic shoulders.
    t.facet(DEEP, [(8, 57), (12, 44), (30, 36), (48, 44), (54, 57)]);
    t.facet(TEAL, [(10, 56), (14, 44), (29, 37), (30, 56)]);
    t.facet(BLUE, [(23, 39), (30, 45), (36, 39), (32, 49), (27, 49)]);
    // Head, headband, high ponytail and white feather hairpin.
    t.facet(SILK, [(20, 21), (32, 22), (31, 36), (22, 36)]);
    t.facet(INK, [(18, 17), (35, 16), (37, 31), (26, 35), (19, 26)]);
    t.facet(INK, [(30, 14), (44, 10), (54, 16), (46, 20), (35, 19)]);
    t.facet(WHITE, [(25, 12), (20, 5), (27, 7), (30, 13)]);
    t.facet(BLUE, [(18, 18), (36, 17), (36, 22), (18, 22)]);
    // Crimson collar scarf.
    t.facet(
        CRIMSON,
        [(16, 34), (29, 39), (42, 35), (39, 44), (27, 47), (18, 42)],
    );
    t.facet(FIRE, [(17, 34), (30, 39), (41, 35), (29, 42), (19, 39)]);
    // Recurve longbow sweeping boldly along the left edge.
    t.facet(WHITE, [(19, 8), (20, 8), (16, 54), (15, 54)]);
    t.arc(BRASS, [(19, 7), (2, 29), (16, 55)], 5.5);
    t.arc(GOLD, [(19, 7), (4, 29), (16, 55)], 3.2);
    t.facet(SUN, [(16, 6), (21, 5), (21, 12), (15, 12)]);
    t.facet(SUN, [(13, 50), (19, 51), (18, 57), (12, 56)]);
}

// Raincaller's tilted oil-paper parasol, high hair bun, jade pin and ivory lapel.
fn umbrella(t: &mut Tile) {
    // Flowing ivory and jade shoulder streamers to the right.
    t.facet(WHITE, [(37, 40), (53, 41), (61, 49), (53, 53), (40, 46)]);
    t.facet(JADE, [(39, 43), (56, 44), (60, 51), (46, 48)]);
    // Jade-teal scholar-martial robe and ivory crossed lapel.
    t.facet(DEEP, [(8, 57), (13, 45), (31, 38), (50, 45), (55, 57)]);
    t.facet(TEAL, [(11, 56), (14, 45), (31, 39), (33, 56)]);
    t.facet(
        WHITE,
        [(22, 39), (32, 52), (40, 40), (35, 38), (31, 45), (27, 38)],
    );
    t.facet(GOLD, [(20, 40), (31, 54), (33, 52), (23, 38)]);
    // Bamboo parasol shaft angled over the left shoulder.
    t.facet(BRASS, [(9, 52), (41, 15), (44, 17), (12, 54)]);
    t.facet(GOLD, [(9, 52), (28, 30), (30, 31), (11, 54)]);
    // Head, serene dark hair, high bun and gilded jade hairpin.
    t.facet(SILK, [(24, 24), (37, 25), (35, 39), (26, 39)]);
    t.facet(INK, [(22, 22), (39, 21), (39, 36), (29, 38), (23, 30)]);
    t.facet(INK, [(25, 16), (34, 15), (35, 23), (24, 23)]);
    t.facet(GOLD, [(17, 19), (41, 15), (41, 18), (17, 22)]);
    t.halo(18, 20, 3, 3, JADE);
    // Opened oil-paper parasol canopy framing the upper half.
    t.facet(
        DEEP,
        [(13, 18), (26, 9), (43, 6), (57, 16), (62, 29), (42, 24)],
    );
    t.facet(
        WHITE,
        [(14, 17), (28, 8), (44, 6), (57, 16), (60, 25), (40, 21)],
    );
    t.facet(SILK, [(26, 11), (44, 6), (56, 16), (40, 17)]);
    t.facet(
        TEAL,
        [(13, 18), (40, 21), (62, 29), (60, 25), (40, 18), (15, 15)],
    );
    // Bamboo ribs fanning beneath the canopy and golden apex finial.
    t.facet(BRASS, [(42, 8), (24, 16), (25, 18), (43, 10)]);
    t.facet(BRASS, [(43, 8), (41, 21), (43, 21), (45, 8)]);
    t.facet(BRASS, [(44, 8), (54, 23), (56, 22), (45, 7)]);
    t.facet(GOLD, [(40, 4), (47, 5), (46, 9), (39, 8)]);
    t.facet(SUN, [(41, 3), (45, 3), (45, 6), (41, 6)]);
}

fn blades(t: &mut Tile) {
    t.sweep([(4, 37), (8, 6), (42, 7)], 5., [DEEP, TEAL, ICE]);
    t.sweep([(23, 57), (55, 54), (60, 18)], -5., [DEEP, TEAL, ICE]);
    sword(t, (54, 54), (9, 9), true);
    sword(t, (9, 55), (56, 6), false);
    t.glint(50, 13, 8, WHITE);
}

fn pouch(t: &mut Tile) {
    t.facet(
        JADE,
        [(12, 7), (25, 10), (31, 4), (47, 7), (41, 22), (22, 22)],
    );
    t.facet(TEAL, [(23, 7), (33, 17), (42, 8), (38, 22), (27, 21)]);
    t.facet(
        SILK,
        [
            (21, 18),
            (43, 18),
            (57, 36),
            (54, 51),
            (42, 58),
            (19, 58),
            (6, 49),
            (7, 34),
        ],
    );
    t.halo(32, 39, 24, 18, DEEP);
    t.halo(29, 37, 20, 16, TEAL);
    t.facet(JADE, [(9, 41), (12, 32), (24, 21), (15, 39), (15, 48)]);
    band(t, CRIMSON, 17, 16, 30, 8);
    band(t, FIRE, 17, 16, 28, 4);
    t.facet(RED, [(40, 20), (54, 24), (60, 41), (50, 35)]);
    t.halo(33, 39, 13, 13, INK);
    t.halo(33, 39, 11, 11, GOLD);
    t.arc(SUN, [(23, 40), (27, 24), (43, 35)], 4.);
    band(t, INK, 29, 35, 8, 8);
}

// Folded silk chart with layered peaks, a river and a vermilion sun.
fn landscape(t: &mut Tile) {
    t.facet(
        SILK,
        [
            (4, 14),
            (24, 7),
            (41, 13),
            (60, 7),
            (60, 50),
            (41, 57),
            (24, 51),
            (4, 57),
        ],
    );
    t.facet(SUN, [(5, 15), (24, 8), (24, 48), (5, 55)]);
    t.facet(BRASS, [(24, 7), (41, 13), (41, 56), (24, 50)]);
    t.halo(48, 21, 7, 7, RED);
    t.facet(
        TEAL,
        [(5, 40), (15, 23), (21, 31), (29, 16), (48, 44), (5, 51)],
    );
    t.facet(ICE, [(21, 31), (29, 16), (37, 28), (29, 24)]);
    t.facet(
        DEEP,
        [
            (5, 46),
            (16, 34),
            (22, 40),
            (31, 29),
            (41, 39),
            (53, 29),
            (59, 37),
            (59, 48),
            (40, 54),
            (24, 48),
            (5, 54),
        ],
    );
    t.sweep([(16, 52), (54, 44), (29, 38)], -5., [TEAL, JADE, ICE]);
}

fn taiji(t: &mut Tile) {
    t.sweep([(5, 44), (-2, 5), (46, 6)], 5., [TEAL, JADE, ICE]);
    t.sweep([(59, 20), (66, 59), (18, 58)], 5., [BRASS, GOLD, SUN]);
    t.halo(32, 32, 21, 21, SILK);
    t.halo(32, 32, 19, 19, DEEP);
    // The two lobes share a diameter and meet at the exact centre.
    t.facet(
        ICE,
        [
            (32, 13),
            (41, 15),
            (49, 23),
            (51, 32),
            (49, 41),
            (41, 49),
            (32, 51),
        ],
    );
    t.halo(32, 23, 10, 10, ICE);
    t.halo(32, 41, 10, 10, DEEP);
    t.halo(32, 23, 4, 4, DEEP);
    t.halo(32, 41, 4, 4, GOLD);
}

fn edict(t: &mut Tile) {
    band(t, BRASS, 12, 10, 40, 44);
    band(t, SILK, 16, 12, 31, 39);
    for y in [6, 49] {
        band(t, BRASS, 5, y, 54, 8);
        band(t, SUN, 5, y, 54, 3);
        band(t, CRIMSON, 12, y, 40, 8);
        band(t, RED, 13, y, 38, 3);
    }
    for (x, h) in [(20, 19), (27, 15), (34, 10)] {
        band(t, DEEP, x, 19, 3, h);
    }
    t.facet(CRIMSON, [(40, 40), (53, 37), (57, 60), (48, 54), (41, 60)]);
    t.halo(46, 37, 12, 12, SUN);
    t.halo(46, 37, 10, 10, RED);
    t.facet(SILK, [(46, 30), (52, 37), (46, 44), (40, 37)]);
}

pub(in crate::hud) fn pickup() -> Image {
    let mut t = Tile::new(JADE_GLAZE);
    treasure(&mut t);
    t.finish()
}

fn treasure(t: &mut Tile) {
    t.facet(
        BRASS,
        [(8, 33), (5, 18), (12, 11), (52, 11), (59, 18), (56, 33)],
    );
    band(t, CRIMSON, 12, 17, 40, 13);
    t.halo(32, 31, 22, 8, GOLD);
    t.glint(26, 24, 13, SUN);
    t.glint(42, 19, 9, ICE);
    band(t, SILK, 7, 32, 50, 23);
    band(t, TEAL, 12, 36, 40, 15);
    band(t, DEEP, 12, 40, 40, 11);
    band(t, GOLD, 26, 33, 12, 13);
    band(t, INK, 30, 36, 4, 7);
}

fn pavilion(t: &mut Tile) {
    t.halo(32, 22, 17, 17, GOLD);
    for x in [13, 42] {
        band(t, RED, x, 31, 9, 23);
        band(t, SILK, x, 32, 3, 21);
    }
    band(t, SILK, 6, 52, 52, 5);
    band(t, GOLD, 10, 31, 44, 5);
    t.facet(
        TEAL,
        [
            (2, 20),
            (13, 23),
            (32, 10),
            (51, 23),
            (62, 20),
            (52, 31),
            (12, 31),
        ],
    );
    t.facet(
        JADE,
        [
            (2, 20),
            (15, 24),
            (32, 10),
            (24, 25),
            (48, 25),
            (62, 20),
            (51, 28),
            (13, 28),
        ],
    );
    band(t, RED, 29, 32, 6, 12);
}

// 密集排列时，让队伍、好友和托管与武功、气功有不同的轮廓。
pub(crate) fn online_icon(index: usize) -> Image {
    let mut t = Tile::new(if index == 3 { CRIMSON } else { JADE_GLAZE });
    match index {
        0 => {
            for (x, y, c) in [(14, 26, JADE), (50, 26, JADE), (32, 18, SUN)] {
                t.halo(x, y, 10, 10, INK);
                t.halo(x, y, 8, 8, c);
                t.facet(
                    INK,
                    [
                        (x - 14, y + 26),
                        (x - 14, y + 17),
                        (x - 7, y + 9),
                        (x + 7, y + 9),
                        (x + 14, y + 17),
                        (x + 14, y + 26),
                    ],
                );
                t.facet(
                    c,
                    [
                        (x - 12, y + 24),
                        (x - 12, y + 18),
                        (x - 6, y + 12),
                        (x + 6, y + 12),
                        (x + 12, y + 18),
                        (x + 12, y + 24),
                    ],
                );
            }
            t.facet(
                INK,
                [(17, 52), (18, 38), (25, 29), (39, 29), (46, 38), (47, 52)],
            );
            t.facet(
                GOLD,
                [(19, 51), (20, 39), (26, 32), (38, 32), (44, 39), (45, 51)],
            );
            band(&mut t, SUN, 25, 52, 14, 3);
        }
        1 => {
            t.halo(23, 21, 12, 12, INK);
            t.halo(23, 21, 10, 10, ICE);
            t.facet(
                JADE,
                [(5, 53), (7, 42), (16, 34), (30, 34), (39, 42), (41, 53)],
            );
            t.facet(
                ICE,
                [(5, 53), (7, 42), (16, 34), (23, 34), (17, 43), (16, 53)],
            );
            band(&mut t, GOLD, 45, 18, 6, 23);
            band(&mut t, GOLD, 37, 26, 22, 6);
            band(&mut t, SUN, 45, 19, 3, 21);
        }
        2 => {
            band(&mut t, GOLD, 13, 10, 4, 45);
            t.facet(RED, [(17, 12), (55, 15), (45, 25), (54, 37), (17, 34)]);
            t.facet(SILK, [(31, 16), (41, 24), (31, 31), (23, 23)]);
            t.glint(15, 10, 6, SUN);
        }
        3 => {
            t.facet(
                GOLD,
                [
                    (5, 14),
                    (22, 27),
                    (32, 10),
                    (42, 27),
                    (59, 14),
                    (48, 44),
                    (32, 54),
                    (16, 44),
                ],
            );
            t.facet(
                CRIMSON,
                [(14, 29), (32, 37), (50, 29), (42, 41), (32, 49), (22, 41)],
            );
            t.glint(32, 26, 8, SUN);
        }
        4 => {
            for (x, y) in [(39, 25), (24, 38)] {
                t.halo(x, y, 17, 17, BRASS);
                t.halo(x, y - 2, 15, 15, GOLD);
                t.halo(x, y - 2, 12, 12, BRASS);
                band(&mut t, SUN, x - 6, y - 8, 12, 12);
                band(&mut t, INK, x - 4, y - 6, 8, 8);
            }
        }
        _ => {
            t.halo(32, 32, 25, 25, DEEP);
            t.halo(32, 32, 23, 23, JADE);
            t.halo(32, 32, 18, 18, INK);
            t.facet(INK, [(43, 6), (59, 4), (60, 24), (45, 24)]);
            t.facet(ICE, [(39, 5), (56, 7), (50, 22)]);
            t.facet(INK, [(4, 41), (21, 41), (22, 58), (4, 60)]);
            t.facet(JADE, [(24, 59), (8, 57), (14, 42)]);
            t.facet(GOLD, [(25, 18), (46, 32), (25, 46)]);
            t.facet(SUN, [(25, 18), (46, 32), (25, 32)]);
        }
    }
    t.finish()
}
