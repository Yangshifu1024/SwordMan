//! Dark carved stone, violet ink and pale lantern paper. The ink hound has
//! swept plumes rather than the boar's solid arch of bristles.
use super::*;
use crate::court::geometry::mm;

const INK_BLUE: u32 = 0x25213e;
const STONE: u32 = 0x625879;
const JADE: u32 = 0x75e2cd;
const VIOLET: u32 = 0x9571cc;
const PAPER: u32 = 0xe1cda2;

pub(super) fn hound(s: &mut Stonework, part: Part) {
    if !matches!(part, Part::Body) {
        return paw(s, part, INK_BLUE, VIOLET, false);
    }
    let hip = vec3(-0.422, 0., 0.);
    let chest = vec3(0.308, 0.099, 0.);
    let head = vec3(0.6, 0.305, 0.);
    let snout = head + vec3(0.308, -0.079, 0.);
    shaft(s, hip, chest, 0.242, 0.321, INK_BLUE);
    shaft(s, chest, head, 0.29, 0.276, STONE);
    shaft(s, head, snout, 0.226, 0.121, INK_BLUE);
    shaft(s, snout, snout + Vec3::X * 0.073, 0.131, 0.078, INK);
    for side in [-1., 1.] {
        let brow = head + vec3(0.08, 0.079, side * 0.165);
        shaft(
            s,
            brow,
            brow + vec3(0.112, -0.042, -side * 0.035),
            0.055,
            0.03,
            JADE,
        );
        let base = head + vec3(-0.091, 0.123, side * 0.123);
        shaft(
            s,
            base,
            base + vec3(-0.293, 0.249, 0.13 * side),
            0.136,
            0.013,
            INK_BLUE,
        );
        let fang = snout + vec3(-0.038, -0.038, 0.094 * side);
        shaft(s, fang, fang + vec3(0.067, -0.175, 0.), 0.046, 0.005, PAPER);
        // Offset rows taper towards the rump, opening a gap below the ears.
        for (x, h, w, col) in [
            (0.235, 0.51, 0.509, VIOLET),
            (0.043, 0.423, 0.624, STONE),
            (-0.14, 0.281, 0.536, INK_BLUE),
        ] {
            let root = vec3(x, 0.218, side * 0.192);
            shaft(s, root, vec3(x - 0.436, h, side * w), 0.154, 0.009, col);
        }
        let bend = hip + vec3(-0.352, 0.284, side * 0.095);
        let tip = hip + vec3(-0.793, 0.202, side * 0.238);
        shaft(s, hip, bend, 0.091, 0.137, INK_BLUE);
        shaft(
            s,
            bend,
            tip,
            0.153,
            0.012,
            if side > 0. { VIOLET } else { STONE },
        );
    }
}

pub(super) fn armour(s: &mut Stonework) {
    // A squared gate lintel, broken crest and stacked plates identify the
    // stone infantry from above even with their shield turned away.
    band(s, 0.993, 0.226, 0.329, 0.189, INK_BLUE);
    s.block(vec3(0., 1.146, 0.), vec3(0.458, 0.145, 0.727), STONE);
    s.block(vec3(0., 1.221, 0.), vec3(0.471, 0.052, 0.758), PAPER);
    s.block(vec3(0., 1.3, 0.), vec3(0.245, 0.137, 0.183), INK_BLUE);
    for sign in [-1., 1.] {
        let p = vec3(-0.277, 0.617, 0.366 * sign);
        shaft(
            s,
            p,
            p + vec3(-0.133, 0.473, 0.099 * sign),
            0.126,
            0.072,
            STONE,
        );
    }
    for h in [0.245, 0.378, 0.511] {
        band(s, h, 0.1, 0.406, 0.388, INK_BLUE);
        band(s, h - 0.014, 0.038, 0.416, 0.41, STONE);
    }
}

pub(super) fn equipment(s: &mut Stonework, side: f32) {
    if side > 0. {
        let top = GRIP + vec3(0.153, 0.772, 0.);
        shaft(s, GRIP - Vec3::Y * 0.139, top, 0.057, 0.061, IRON);
        shaft(s, top - Vec3::Y * 0.23, top, 0.119, 0.142, STONE);
        shaft(s, top, top + Vec3::Y * 0.209, 0.146, 0.053, EDGE);
        return;
    }
    // The slab and the forearm move as one. A lit vertical stroke and two
    // short crossbars remain legible beneath the guard's raised shoulder.
    let stone = GRIP + vec3(0.144, 0.098, -0.15);
    s.block(stone, vec3(0.204, 1.015, 0.637), INK_BLUE);
    s.block(stone + Vec3::X * 0.09, vec3(0.124, 0.922, 0.558), STONE);
    for sign in [-1., 1.] {
        s.block(
            stone + Vec3::Y * (0.492 * sign),
            vec3(0.231, 0.117, 0.719),
            PAPER,
        );
        s.block(
            stone + vec3(0.152, 0., sign * 0.229),
            vec3(0.037, 0.836, 0.052),
            IRON,
        );
    }
    let mark = stone + Vec3::X * 0.158;
    s.block(mark, vec3(0.057, 0.527, 0.059), JADE);
    for h in [0.012, 0.152] {
        s.block(mark + vec3(0.002, h, 0.), vec3(0.066, 0.047, 0.273), JADE);
    }
}

pub(super) fn spirit(s: &mut Stonework, part: Part) {
    match part {
        Part::Body => {
            // Paper lantern suspended between a peaked cap and a bronze foot.
            band(s, -0.06, 0.205, 0.135, 0.344, INK_BLUE);
            band(s, 0.129, 0.068, 0.363, 0.39, 0xcc9151);
            band(s, 0.193, 0.372, 0.341, 0.433, 0x9665c0);
            band(s, 0.562, 0.329, 0.433, 0.314, 0xc591e9);
            for i in 0..8 {
                let dir = crate::court::geometry::polar(i as f32 * std::f32::consts::FRAC_PI_4);
                let center = dir * 0.434 + Vec3::Y * 0.564;
                shaft(s, dir * 0.344 + Vec3::Y * 0.177, center, 0.03, 0.035, INK);
                shaft(s, center, dir * mm(318) + Vec3::Y * 0.91, 0.035, 0.027, INK);
            }
            let socket = vec3(0.411, 0.578, 0.);
            shaft(
                s,
                socket - Vec3::X * 0.055,
                socket + Vec3::X * 0.073,
                0.173,
                0.149,
                INK,
            );
            shaft(
                s,
                socket + Vec3::X * 0.072,
                socket + Vec3::X * 0.125,
                0.113,
                0.058,
                JADE,
            );
            band(s, 0.887, 0.061, 0.403, 0.452, 0xcf954c);
            band(s, 0.941, 0.202, 0.46, 0.132, INK_BLUE);
            band(s, 1.132, 0.142, 0.12, 0.023, GOLD);
        }
        Part::Arm(side) => {
            let cuff = GRIP + Vec3::Z * (side * 0.087);
            shaft(s, Vec3::ZERO, cuff, 0.083, 0.183, INK_BLUE);
            shaft(s, cuff, cuff + Vec3::X * 0.068, 0.187, 0.199, PAPER);
            shaft(
                s,
                cuff + Vec3::X * 0.069,
                cuff + Vec3::X * 0.287,
                0.139,
                0.023,
                JADE,
            );
        }
        Part::Boot(side) => {
            let twist = vec3(-0.104, -0.176, side * 0.065);
            shaft(s, Vec3::Y * 0.127, twist, 0.126, 0.078, INK_BLUE);
            shaft(
                s,
                twist,
                vec3(-0.31, -0.334, side * 0.137),
                0.091,
                0.008,
                VIOLET,
            );
        }
    }
}
