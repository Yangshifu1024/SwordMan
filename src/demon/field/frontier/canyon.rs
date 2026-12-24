//! Rust-red canyon ambushers. A broken cartwheel strapped to the leader's
//! shoulders is a recurring sign of attacks on the supply caravan.
use super::*;

const CLAY: u32 = 0x9a4631;
const RUST: u32 = 0x633133;
const STRAW: u32 = 0xe8b768;

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part) {
    let (cloth, wrap) = match k {
        CliffBlade => (CLAY, STRAW),
        CliffDart => (INDIGO, CARMINE),
        _ => (RUST, SAND),
    };
    human(s, part, cloth, wrap, k == CliffChief);
    match part {
        Part::Body => match k {
            CliffBlade => {
                // Two parted tails on the head wrap match the paired knives.
                band(s, 0.955, 0.166, 0.294, 0.257, RUST);
                band(s, 1.094, 0.083, 0.293, 0.232, CARMINE);
                for side in BOTH {
                    let tie = vec3(-0.207, 1.075, side * 0.084);
                    shaft(
                        s,
                        tie,
                        tie + vec3(-0.45, -0.257, side * 0.134),
                        0.091,
                        0.024,
                        CARMINE,
                    );
                }
                s.block(vec3(0.283, 1.036, 0.), vec3(0.046, 0.115, 0.088), BRASS);
            }
            CliffDart => {
                band(s, 0.993, 0.228, 0.316, 0.125, STEEL_BLUE);
                band(s, 0.98, 0.082, 0.327, 0.298, INDIGO);
                let crest = vec3(0., 1.18, 0.);
                shaft(
                    s,
                    crest,
                    crest + vec3(-0.311, 0.201, 0.),
                    0.109,
                    0.024,
                    CARMINE,
                );
                let quiver = vec3(-0.315, 0.086, 0.039);
                let mouth = vec3(-0.406, 0.75, -0.221);
                shaft(s, quiver, mouth, 0.115, 0.18, DARK_BRASS);
                shaft(s, quiver.lerp(mouth, 0.834), mouth, 0.191, 0.195, STRAW);
                for side in BOTH {
                    let top = mouth + vec3(-0.172, 0.588 + side * 0.081, 0.157 * side);
                    shaft(s, mouth + Vec3::Z * side * 0.062, top, 0.031, 0.024, BRASS);
                    shaft(s, top - Vec3::Y * 0.189, top, 0.082, 0.051, IVORY);
                }
            }
            _ => {
                band(s, 0.971, 0.229, 0.355, 0.211, INK);
                band(s, 0.969, 0.083, 0.367, 0.332, BRASS);
                let p = vec3(-0.461, 0.697, 0.);
                hoop(s, p, Vec3::Y, Vec3::Z, 0.664, 0.126, DARK_BRASS);
                hoop(
                    s,
                    p - Vec3::X * 0.036,
                    Vec3::Y,
                    Vec3::Z,
                    0.673,
                    0.044,
                    STRAW,
                );
                for i in 0..6 {
                    let (sn, cs) = (TAU * i as f32 / 6.).sin_cos();
                    shaft(s, p, p + vec3(0., cs, sn) * 0.609, 0.069, 0.042, CLAY);
                }
                shaft(
                    s,
                    p + Vec3::X * 0.184,
                    p - Vec3::X * 0.162,
                    0.152,
                    0.102,
                    BRASS,
                );
                s.block(p - Vec3::X * 0.169, vec3(0.034, 0.126, 0.126), PORCELAIN);
                for side in BOTH {
                    let q = vec3(-0.093, 1.091, side * 0.224);
                    shaft(
                        s,
                        q,
                        q + vec3(0.23, 0.39, side * 0.145),
                        0.129,
                        0.009,
                        STRAW,
                    );
                }
            }
        },
        Part::Arm(side) => match k {
            CliffBlade => {
                let guard = GRIP + Vec3::Y * 0.125;
                shaft(s, GRIP - Vec3::Y * 0.186, guard, 0.047, 0.058, DARK_BRASS);
                shaft(
                    s,
                    guard - Vec3::X * 0.152,
                    guard + Vec3::X * 0.144,
                    0.033,
                    0.049,
                    GOLD,
                );
                edge(
                    s,
                    guard,
                    &[
                        (0., 0., 0.056),
                        (0.331, 0.057, 0.119),
                        (0.595, 0.197, 0.006),
                    ],
                    0.031,
                    STEEL_BLUE,
                    BLADE,
                );
            }
            CliffDart if side > 0. => {
                let tip = GRIP + Vec3::X * 0.748;
                shaft(s, GRIP - Vec3::X * 0.485, tip, 0.035, 0.039, BRASS);
                shaft(s, tip - Vec3::X * 0.095, tip, 0.061, 0.062, CARMINE);
                shaft(s, tip, tip + Vec3::X * 0.239, 0.078, 0.006, BLADE);
            }
            CliffChief if side > 0. => {
                let head = GRIP + vec3(0.174, 1.033, 0.);
                shaft(
                    s,
                    GRIP - vec3(0.101, 0.46, 0.),
                    head,
                    0.057,
                    0.067,
                    DARK_BRASS,
                );
                shaft(
                    s,
                    head - Vec3::X * 0.349,
                    head + Vec3::X * 0.247,
                    0.154,
                    0.118,
                    STEEL_BLUE,
                );
                let tip = head + vec3(0.537, -0.209, 0.);
                shaft(s, head + Vec3::X * 0.23, tip, 0.127, 0.009, BLADE);
                shaft(
                    s,
                    head - Vec3::X * 0.373,
                    head - Vec3::X * 0.26,
                    0.178,
                    0.169,
                    BRASS,
                );
                shaft(
                    s,
                    head - Vec3::Y * 0.197,
                    head + Vec3::Y * 0.139,
                    0.094,
                    0.083,
                    GOLD,
                );
            }
            _ => {}
        },
        _ => {}
    }
}

pub(super) fn pose(m: &Demon, part: Part, f: Motion) -> Option<Transform> {
    let Part::Arm(side) = part else {
        return None;
    };
    let (roll, yaw) = match m.kind.base() {
        CliffBlade => (
            0.11 + 0.79 * f.lift - 1.24 * f.hit,
            side * (0.62 * f.lift - 0.73 * f.hit),
        ),
        CliffDart if side > 0. => (0.08 + 0.47 * f.lift - 0.39 * f.hit, -0.22 * f.lift),
        CliffDart => (-0.32 + 0.68 * f.lift, 0.),
        CliffChief if side > 0. && m.overhead => (0.17 + 0.54 * f.lift - 1.47 * f.hit, 0.),
        CliffChief if side > 0. => (-0.73 * (f.lift + f.hit), 0.87 * f.lift - 1.02 * f.hit),
        _ => (-0.26, 0.),
    };
    Some(shoulder(side, f, roll + f.flash * 0.11, yaw))
}

#[test]
fn broken_cart_crew() {
    check(&[CliffBlade, CliffDart, CliffChief]);
}
