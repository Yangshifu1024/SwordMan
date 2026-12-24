//! The sun lord turns the floodgates with a shovel-blade. Keep the open
//! wheel on the torso and the small seal on the free hand, so their
//! silhouettes stay separate even while the blade sweeps across the front.
use super::*;
use crate::{court::geometry::mm, wild::species::Area};

const LAPIS: u32 = 0x163454;
const TURQUOISE: u32 = 0x0b7979;
const HONEY: u32 = 0xe68b26;

pub(super) fn draw(s: &mut Stonework, part: Part) {
    human(s, part, LAPIS, TURQUOISE, true);
    match part {
        Part::Body => {
            wheel(s);
            // Raised central faceplate, slotted visor and straight crown.
            band(s, 0.713, 0.194, 0.241, 0.284, PORCELAIN);
            band(s, 0.864, 0.125, 0.303, 0.323, LAPIS);
            band(s, 0.976, 0.157, 0.339, 0.253, HONEY);
            band(s, 1.103, 0.082, 0.325, 0.361, GOLD);
            s.block(vec3(0.264, 0.828, 0.), vec3(0.124, 0.306, 0.122), IVORY);
            for d in BOTH {
                s.block(
                    vec3(0.28, 0.923, 0.128 * d),
                    vec3(0.068, 0.059, 0.104),
                    PORCELAIN,
                );
                let pin = vec3(0.022, 1.093, 0.232 * d);
                shaft(
                    s,
                    pin,
                    pin + vec3(-0.167, 0.257, 0.125 * d),
                    0.112,
                    0.027,
                    IVORY,
                );
                let p = vec3(0.057, 0.71, d * 0.438);
                // Interlocking gold ridges taper over the shoulders.
                for i in 0..3 {
                    let l = i as f32;
                    let a = p + vec3(-0.051 * l, -0.081 * l, d * 0.074 * l);
                    shaft(
                        s,
                        a,
                        a + vec3(-0.119, 0.142, d * 0.143),
                        0.192 - 0.027 * l,
                        0.079,
                        if i == 1 { BRASS } else { HONEY },
                    );
                }
                let sash = vec3(-0.267, 0.267, d * 0.198);
                let hem = sash + vec3(-0.301, -0.502, 0.093 * d);
                shaft(s, sash, hem, 0.106, 0.132, CARMINE);
                shaft(
                    s,
                    hem,
                    hem + vec3(-0.096, -0.094, 0.013 * d),
                    0.135,
                    0.079,
                    GOLD,
                );
            }
            let heart = vec3(0.31, 0.411, 0.);
            shaft(
                s,
                heart - Vec3::X * 0.04,
                heart + Vec3::X * 0.109,
                0.207,
                0.154,
                HONEY,
            );
            shaft(
                s,
                heart + Vec3::X * 0.103,
                heart + Vec3::X * 0.172,
                0.113,
                0.037,
                PORCELAIN,
            );
        }
        Part::Arm(side) if side > 0. => {
            let heel = GRIP + Vec3::Y * 0.634;
            shaft(s, GRIP - Vec3::Y * 0.469, heel, 0.074, 0.062, DARK_BRASS);
            for y in [-0.444, 0.1, 0.38, 0.581] {
                shaft(
                    s,
                    GRIP + Vec3::Y * y,
                    GRIP + Vec3::Y * (y + 0.076),
                    0.089,
                    0.091,
                    GOLD,
                );
            }
            edge(
                s,
                heel,
                &[
                    (0., 0., 0.119),
                    (0.205, 0.021, 0.154),
                    (0.461, 0., 0.343),
                    (0.593, 0., 0.377),
                ],
                0.091,
                TURQUOISE,
                STEEL_BLUE,
            );
            edge(
                s,
                heel,
                &[(0.585, 0., 0.38), (0.711, 0., 0.435)],
                0.078,
                IVORY,
                BLADE,
            );
            shaft(
                s,
                heel + vec3(-0.242, 0.101, 0.),
                heel + vec3(0.242, 0.101, 0.),
                0.059,
                0.057,
                HONEY,
            );
            let mark = heel + Vec3::Y * 0.378;
            shaft(
                s,
                mark - Vec3::Z * 0.103,
                mark + Vec3::Z * 0.103,
                0.091,
                0.091,
                GOLD,
            );
        }
        Part::Arm(_) => {
            let seal = GRIP + Vec3::Y * 0.267;
            hoop(s, seal, Vec3::Y, Vec3::Z, mm(318), 0.083, GOLD);
            shaft(s, seal - Vec3::Y * 0.298, seal, 0.051, 0.054, TURQUOISE);
            shaft(
                s,
                seal - Vec3::X * 0.128,
                seal + Vec3::X * 0.012,
                0.061,
                0.166,
                PORCELAIN,
            );
            shaft(s, seal, seal + Vec3::X * 0.127, 0.166, 0.036, BLADE);
        }
        Part::Boot(side) => {
            s.block(vec3(0.117, -0.274, 0.), vec3(0.092, 0.217, 0.193), BRASS);
            s.block(
                vec3(0.181, -0.39, 0.03 * side),
                vec3(0.124, 0.135, 0.191),
                HONEY,
            );
        }
    }
}

fn wheel(s: &mut Stonework) {
    let c = vec3(-0.528, 0.779, 0.);
    // Lean the top away from the head to preserve the rim in a high camera.
    let span = vec3(-0.28, 0.96, 0.);
    let normal = span.cross(Vec3::Z);
    shaft(
        s,
        c - normal * 0.151,
        c + normal * 0.356,
        0.159,
        0.238,
        DARK_BRASS,
    );
    hoop(s, c, span, Vec3::Z, 0.946, 0.119, HONEY);
    hoop(s, c, span, Vec3::Z, 0.837, 0.059, TURQUOISE);
    for i in 0..6 {
        let (a, b) = (i as f32 * TAU / 6.).sin_cos();
        let d = span * b + Vec3::Z * a;
        let tangent = normal.cross(d);
        let peg = c + d * 0.89;
        shaft(s, c, peg, 0.065, 0.044, BRASS);
        shaft(
            s,
            peg - normal * 0.132,
            peg + normal * 0.122,
            0.082,
            0.082,
            IVORY,
        );
        // Six asymmetric paddles leave the axle visible from behind.
        shaft(
            s,
            peg + d * 0.039,
            peg + d * 0.208 + tangent * 0.117,
            0.119,
            0.068,
            HONEY,
        );
    }
    shaft(
        s,
        c - normal * 0.229,
        c - normal * 0.108,
        0.106,
        0.209,
        PORCELAIN,
    );
}

pub(super) fn pose(m: &Demon, part: Part, f: Motion) -> Option<Transform> {
    let stance = (m.boss_phase() - 1) as f32;
    let area = m.attack().area;
    let upper = 0.074 * stance;
    let turn = match area {
        Area::Sector(_) => 0.38 * f.lift - 0.437 * f.hit,
        _ => 0.,
    };
    let lean = 0.128 * f.lift - 0.206 * f.hit + 0.114 * f.flash;
    let body = pivot(vec3(0., 0.465 + f.bob, 0.), lean, turn);
    let Part::Arm(side) = part else {
        return Some(match part {
            Part::Boot(s) => pivot(
                vec3(
                    s * (0.064 + upper),
                    0.482 + 0.08 * (s * f.step).max(0.),
                    s * 0.201,
                ),
                0.427 * s * f.step,
                0.,
            ),
            _ => body,
        });
    };
    // Rotate the shoulder sockets with the torso; the seal leads the ring
    // blast, while the long weapon leads the sweep and straight slam.
    let root = body.transform_point(vec3(0., 0.56, side * 0.494));
    let (roll, yaw) = match (area, side > 0.) {
        (Area::Lane(_) | Area::Drop(_), true) => {
            (0.124 + 0.847 * f.lift - 1.559 * f.hit, 0.12 * f.lift)
        }
        (Area::Ring(_), true) => (0.117 + 0.121 * f.lift - 0.59 * f.hit, -0.693 * f.lift),
        (Area::Sector(_), true) => (
            0.136 - 1.134 * (f.lift + f.hit),
            1.086 * f.lift - 1.174 * f.hit,
        ),
        (Area::Ring(_), false) => (0.193 + 1.277 * f.lift - 0.717 * f.hit, 0.375 * f.lift),
        (_, false) => (-0.163 + 0.424 * f.lift - 0.22 * f.hit, 0.15 * f.lift),
    };
    Some(pivot(root, roll + upper - side * 0.173 * f.step, yaw))
}
