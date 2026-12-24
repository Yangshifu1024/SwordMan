//! The oasis scouts share turquoise bottle cords, striped turbans and
//! bone trim with their pack animals. Only the chieftain carries moons.
use super::*;

const LAPIS: u32 = 0x285086;
const CERULEAN: u32 = 0x157873;
const HIDE: u32 = 0xbd773d;

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part) {
    if k == SandRam {
        return ram(s, part);
    }
    let chief = k == DuneChief;
    human(
        s,
        part,
        if chief { LAPIS } else { CERULEAN },
        if chief { BRASS } else { SAND },
        chief,
    );
    match part {
        Part::Body => {
            // Turban with crossed cloth and a six-sided enamel brooch.
            band(s, 0.963, 0.077, 0.337, 0.359, LAPIS);
            band(
                s,
                1.024,
                0.152,
                0.361,
                0.284,
                if chief { IVORY } else { SAND },
            );
            band(
                s,
                1.166,
                0.104,
                0.286,
                0.159,
                if chief { BRASS } else { CERULEAN },
            );
            for side in BOTH {
                shaft(
                    s,
                    vec3(0.131, 1.121, 0.271 * side),
                    vec3(0.324, 1.017, 0.),
                    0.064,
                    0.041,
                    IVORY,
                );
            }
            shaft(
                s,
                vec3(0.31, 1.072, 0.),
                vec3(0.389, 1.072, 0.),
                0.099,
                0.057,
                PORCELAIN,
            );
            if chief {
                // A split blue pennant and two winged shoulder pieces.
                for side in BOTH {
                    let root = vec3(-0.245, 1.149, 0.087 * side);
                    let fold = root + vec3(-0.446, -0.168, 0.153 * side);
                    shaft(s, root, fold, 0.114, 0.155, LAPIS);
                    shaft(
                        s,
                        fold,
                        fold + vec3(-0.273, -0.421, 0.31 * side),
                        0.164,
                        0.011,
                        CERULEAN,
                    );
                    for i in 0..3 {
                        let joint = vec3(-0.027, 0.704 - i as f32 * 0.062, 0.537 * side);
                        let tip = joint + vec3(-0.236, 0.25, 0.209 * side);
                        shaft(
                            s,
                            joint,
                            tip,
                            0.144,
                            0.008,
                            if i == 0 { GOLD } else { LAPIS },
                        );
                    }
                }
            } else {
                // Two-lobed water flask on the back and a side knot.
                let p = vec3(-0.433, 0.408, -0.12);
                s.taper(p - Vec3::Y * 0.271, p, 0.099, 0.261, 8, HIDE);
                s.taper(p, p + Vec3::Y * 0.17, 0.261, 0.117, 8, HIDE);
                let neck = p + Vec3::Y * 0.184;
                shaft(s, neck, neck + Vec3::Y * 0.102, 0.179, 0.133, SAND);
                shaft(
                    s,
                    neck + Vec3::Y * 0.074,
                    neck + Vec3::Y * 0.224,
                    0.091,
                    0.063,
                    DARK_BRASS,
                );
                shaft(
                    s,
                    p - Vec3::Y * 0.042,
                    p + Vec3::Y * 0.055,
                    0.264,
                    0.265,
                    CERULEAN,
                );
            }
        }
        Part::Arm(side) if chief => {
            // Deeply recurved shamsirs, white on the cutting face.
            let heel = GRIP + Vec3::Y * 0.132;
            shaft(s, GRIP - Vec3::Y * 0.166, heel, 0.051, 0.049, DARK_BRASS);
            shaft(
                s,
                heel - Vec3::X * 0.171,
                heel + Vec3::X * 0.18,
                0.044,
                0.046,
                BRASS,
            );
            let depth = if side > 0. { 0.059 } else { 0.051 };
            edge(
                s,
                heel,
                &[
                    (0., 0., 0.089),
                    (0.292, 0.237, 0.106),
                    (0.543, 0.304, 0.153),
                    (0.811, 0.24, 0.107),
                    (1.093, -0.074, 0.012),
                ],
                depth,
                STEEL_BLUE,
                BLADE,
            );
        }
        Part::Arm(side) if side > 0. => {
            let root = vec3(0.34, 0.17, -0.194);
            let direction = vec3(0.706, -0.708, 0.);
            let tip = root + direction * 1.24;
            shaft(s, GRIP, root.lerp(tip, 0.25), 0.041, 0.047, BRASS);
            shaft(s, root, tip, 0.043, 0.054, DARK_BRASS);
            for i in [0.124, 0.539, 0.741, 0.927] {
                shaft(
                    s,
                    root.lerp(tip, i),
                    root.lerp(tip, i + 0.045),
                    0.059,
                    0.058,
                    GOLD,
                );
            }
            shaft(s, tip - direction * 0.093, tip, 0.07, 0.098, CERULEAN);
            shaft(s, tip, tip + direction * 0.012, 0.073, 0.073, INK);
        }
        _ => {}
    }
}

fn ram(s: &mut Stonework, part: Part) {
    if !matches!(part, Part::Body) {
        let knee = if matches!(part, Part::Arm(_)) {
            vec3(-0.05, -0.275, 0.)
        } else {
            vec3(0.093, -0.223, 0.)
        };
        let ankle = vec3(-0.048, -0.452, 0.);
        shaft(s, Vec3::Y * 0.02, knee, 0.132, 0.082, HIDE);
        shaft(s, knee, ankle, 0.091, 0.052, SAND);
        shaft(
            s,
            ankle,
            ankle + vec3(0.132, -0.067, 0.),
            0.071,
            0.062,
            DARK_BRASS,
        );
        return;
    }
    let hip = vec3(-0.466, 0.083, 0.);
    let chest = vec3(0.339, 0.143, 0.);
    let skull = vec3(0.585, 0.456, 0.);
    let nose = vec3(0.918, 0.224, 0.);
    shaft(s, hip, chest, 0.23, 0.329, HIDE);
    shaft(s, chest - Vec3::Y * 0.216, skull, 0.257, 0.212, SAND);
    shaft(s, skull, nose, 0.236, 0.111, HIDE);
    shaft(s, nose, nose + Vec3::X * 0.063, 0.12, 0.072, INK);
    shaft(s, hip, hip + vec3(-0.207, 0.284, 0.), 0.108, 0.029, IVORY);
    shaft(s, chest, skull - Vec3::Y * 0.182, 0.288, 0.255, CERULEAN);
    for side in BOTH {
        s.block(
            skull + vec3(0.135, -0.031, 0.169 * side),
            vec3(0.107, 0.061, 0.059),
            INK,
        );
        let mut p = skull + vec3(-0.079, 0.12, side * 0.157);
        // Curl away from the eyes and finish with an inward-facing hook.
        let mut r = 0.126;
        for (x, y, z, n, tint) in [
            (-0.208, 0.383, 0.373, 0.14, DARK_BRASS),
            (-0.439, 0.246, 0.447, 0.121, SAND),
            (-0.426, -0.036, 0.483, 0.092, HIDE),
            (-0.189, -0.112, 0.474, 0.061, SAND),
            (-0.077, 0.035, 0.429, 0.008, IVORY),
        ] {
            let q = skull + vec3(x, y, z * side);
            shaft(s, p, q, r, n, tint);
            p = q;
            r = n;
        }
    }
}

pub(super) fn pose(m: &Demon, part: Part, f: Motion) -> Option<Transform> {
    match (m.kind.base(), part) {
        (SandRam, Part::Body) => Some(pivot(
            vec3(0.08 * f.hit, 0.57 + f.bob, 0.),
            0.15 * f.flash - 0.243 * f.lift - 0.46 * f.hit,
            0.,
        )),
        (Blowgun, Part::Arm(side)) if side > 0. => {
            // Bring the mouthpiece to the mask, then recoil along +X.
            Some(shoulder(
                side,
                f,
                0.23 + 0.56 * f.lift - 0.236 * f.hit,
                0.1 * f.lift,
            ))
        }
        (DuneChief, Part::Arm(side)) => {
            let main = if m.overhead { side } else { -side };
            Some(shoulder(
                side,
                f,
                0.144 - 0.773 * f.lift - 1.071 * f.hit,
                main * (0.77 * f.lift - 0.855 * f.hit),
            ))
        }
        _ => None,
    }
}

#[test]
fn oasis_crew() {
    assert!(beast(SandRam));
    check(&[SandRam, Blowgun, DuneChief]);
}
