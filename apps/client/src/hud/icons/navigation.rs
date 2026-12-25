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
        Settings => mechanism(&mut t),
        Leave => pavilion(&mut t),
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

// Eight brass teeth surround a faceted jade spindle.
fn mechanism(t: &mut Tile) {
    t.halo(32, 32, 23, 23, BRASS);
    for i in 0..8 {
        let axis = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
        let at = |d: f32, w: f32| {
            let p = Vec2::splat(32.) + axis * d + axis.perp() * w;
            (p.x.round() as i32, p.y.round() as i32)
        };
        t.facet(SILK, [at(16., -7.), at(28., -6.), at(30., 4.), at(16., 7.)]);
        t.facet(BRASS, [at(16., 0.), at(30., 4.), at(16., 7.)]);
    }
    t.halo(32, 32, 18, 18, INK);
    t.halo(32, 32, 14, 14, TEAL);
    t.facet(JADE, [(19, 32), (32, 18), (45, 32), (32, 46)]);
    t.facet(ICE, [(19, 32), (32, 18), (32, 32)]);
    t.facet(DEEP, [(25, 32), (32, 25), (39, 32), (32, 39)]);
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

// Online shortcuts share the same enamel ground as the local action row.
pub(crate) fn online_icon(index: usize) -> Image {
    let mut t = Tile::new(if index == 3 { CRIMSON } else { JADE_GLAZE });
    match index {
        0 => blades(&mut t),
        1 => {
            for (x, y, c) in [(41, 22, GOLD), (23, 28, ICE)] {
                t.halo(x, y, 10, 10, INK);
                t.halo(x, y, 8, 8, c);
                t.facet(
                    INK,
                    [
                        (x - 16, y + 21),
                        (x - 11, y + 10),
                        (x + 11, y + 10),
                        (x + 16, y + 21),
                    ],
                );
                t.facet(
                    c,
                    [
                        (x - 13, y + 19),
                        (x - 9, y + 12),
                        (x + 9, y + 12),
                        (x + 13, y + 19),
                    ],
                );
            }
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
        _ => taiji(&mut t),
    }
    t.finish()
}
