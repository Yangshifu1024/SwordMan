//! Boat hooks, reed-fletched bolts and a pair of great scarlet pincers.
use super::*;
use crate::court::geometry::mm;

const STRAW: u32 = 0xd8ae68;
const SHELL: u32 = 0xc84f39;
const CORAL: u32 = 0xff9252;

pub(super) fn dress(s: &mut Stonework, k: Kind) {
    match k {
        Hook => {
            // Split bamboo brim with a dark underside and a low blue finial.
            band(s, 1.001, 0.057, 0.578, 0.597, 0x694d33);
            band(s, 1.054, 0.199, 0.597, 0.185, STRAW);
            band(s, 1.249, 0.083, 0.181, 0.107, 0x1b4654);
            for sign in [-1., 1.] {
                let knot = vec3(-0.15, 0.77, 0.21 * sign);
                shaft(
                    s,
                    knot,
                    knot + vec3(-0.41, -0.275, 0.1 * sign),
                    0.094,
                    0.026,
                    0x69aba2,
                );
            }
        }
        ReedBow => {
            band(s, 0.987, 0.241, 0.323, 0.176, 0x365049);
            band(s, 1.025, 0.085, 0.328, 0.302, STRAW);
            let bottom = vec3(-0.355, 0.157, -0.137);
            let top = vec3(-0.426, 0.861, -0.219);
            shaft(s, bottom, top, 0.136, 0.185, WOOD);
            shaft(s, top - Vec3::Y * 0.072, top, 0.198, 0.192, STRAW);
            for i in [-1., 0., 1.] {
                let end = top + vec3(-0.121, 0.475 - 0.064 * i, 0.171 * i);
                shaft(s, top + Vec3::Z * (i * 0.076), end, 0.022, 0.025, 0x986539);
                shaft(s, end - Vec3::Y * 0.18, end, 0.079, 0.025, 0xefe4ad);
            }
        }
        Claw => {
            // Domed carapace, scalloped edges and raised eyestalks.
            band(s, 1.007, 0.152, 0.391, mm(318), SHELL);
            band(s, 1.156, 0.102, 0.319, 0.157, CORAL);
            let shell = vec3(-0.321, 0.473, 0.);
            shaft(s, shell, shell - Vec3::X * 0.364, 0.52, 0.19, SHELL);
            shaft(s, shell + Vec3::X * 0.054, shell, 0.49, 0.53, CORAL);
            for side in [-1., 1.] {
                let eye = vec3(0.157, 1.351, side * 0.345);
                shaft(s, vec3(0., 1.1, side * 0.209), eye, 0.086, 0.054, 0x862937);
                shaft(s, eye, eye + Vec3::X * 0.077, 0.088, 0.063, GOLD);
                let spur = vec3(-0.12, 0.694, side * 0.437);
                shaft(
                    s,
                    spur,
                    spur + vec3(-0.314, 0.265, side * 0.337),
                    0.174,
                    0.012,
                    SHELL,
                );
            }
        }
        _ => unreachable!(),
    }
}

pub(super) fn hook(s: &mut Stonework) {
    let heel = GRIP - Vec3::Y * 0.256;
    let tip = GRIP + vec3(0.19, 0.824, 0.);
    shaft(s, heel, tip, 0.05, 0.041, WOOD);
    shaft(s, tip - Vec3::Y * 0.14, tip, 0.074, 0.069, GOLD);
    let outer = tip + vec3(0.29, 0.011, 0.);
    let point = outer + vec3(-0.044, -0.244, 0.);
    shaft(s, tip, outer, 0.073, 0.062, EDGE);
    shaft(s, outer, point, 0.075, 0.009, EDGE);
    shaft(s, tip, tip + vec3(0.071, 0.275, 0.), 0.061, 0.01, IRON);
}

pub(super) fn crossbow(s: &mut Stonework) {
    let grip = GRIP + Vec3::Y * 0.068;
    let bow = grip + Vec3::X * 0.43;
    let notch = grip - Vec3::X * 0.193;
    s.block(grip + Vec3::X * 0.091, vec3(0.823, 0.122, 0.132), WOOD);
    s.block(bow, vec3(0.146, 0.168, 0.188), STRAW);
    for side in [-1., 1.] {
        let flex = bow + vec3(-0.047, 0., side * 0.296);
        let end = flex + vec3(-0.135, 0., side * 0.203);
        shaft(s, bow, flex, 0.063, 0.048, IRON);
        shaft(s, flex, end, 0.054, 0.023, STRAW);
        shaft(s, end, notch, 0.013, 0.013, BONE);
    }
    let tip = bow + vec3(0.127, 0.107, 0.);
    shaft(s, notch + Vec3::Y * 0.103, tip, 0.02, 0.024, EDGE);
    shaft(s, tip, tip + Vec3::X * 0.166, 0.071, 0.004, EDGE);
}

pub(super) fn pincer(s: &mut Stonework, side: f32) {
    let wrist = GRIP + vec3(0.105, 0.038, side * 0.171);
    let palm = wrist + Vec3::X * 0.238;
    shaft(s, GRIP, wrist, 0.155, 0.242, 0x712641);
    shaft(s, wrist, palm, 0.25, 0.201, SHELL);
    shaft(s, wrist, wrist + Vec3::X * 0.06, 0.26, 0.25, CORAL);
    for digit in [-1., 1.] {
        let root = palm + Vec3::Z * digit * 0.073;
        let curve = root + vec3(0.196, 0.037, digit * 0.141);
        let tip = curve
            + vec3(
                if digit == side { 0.315 } else { 0.226 },
                0.076,
                -digit * 0.159,
            );
        shaft(s, root, curve, 0.14, 0.116, CORAL);
        shaft(s, curve, tip, 0.128, 0.006, BONE);
    }
}
