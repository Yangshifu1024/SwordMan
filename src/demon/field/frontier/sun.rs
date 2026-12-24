//! The bronze lockwork guards have visible journals in their shoulders,
//! porcelain sight glasses and square-toed feet. Only the keeper carries
//! a toothed gate key. The mirror's two floating palms focus a single beam.
use super::*;

const PATINA: u32 = 0x238984;
const LACQUER: u32 = 0x58382e;
const ENAMEL: u32 = 0x113d53;

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part) {
    let keeper = k == SealKeeper;
    let mirror = k == SunMirror;
    let plate = if keeper {
        BRASS
    } else if mirror {
        PATINA
    } else {
        DARK_BRASS
    };
    match part {
        Part::Body => {
            band(s, -0.169, 0.274, 0.33, 0.235, plate);
            band(s, 0.052, 0.171, 0.253, 0.277, INK);
            band(s, 0.123, 0.051, 0.283, 0.285, GOLD);
            band(
                s,
                0.206,
                0.39,
                0.263,
                if keeper { 0.5 } else { 0.398 },
                plate,
            );
            band(
                s,
                0.532,
                0.121,
                if keeper { 0.527 } else { 0.431 },
                0.266,
                ENAMEL,
            );
            for d in BOTH {
                let joint = vec3(0., 0.537, 0.367 * d);
                shaft(
                    s,
                    joint - Vec3::Z * d * 0.18,
                    joint + Vec3::Z * d * 0.124,
                    0.215,
                    0.168,
                    BRASS,
                );
                shaft(
                    s,
                    joint + Vec3::Z * d * 0.104,
                    joint + Vec3::Z * d * 0.195,
                    0.139,
                    0.112,
                    PATINA,
                );
            }
            let chest = vec3(0.337, 0.418, 0.);
            shaft(
                s,
                chest - Vec3::X * 0.151,
                chest + Vec3::X * 0.036,
                0.229,
                0.127,
                BRASS,
            );
            shaft(
                s,
                chest + Vec3::X * 0.03,
                chest + Vec3::X * 0.12,
                0.114,
                0.031,
                PORCELAIN,
            );
            if mirror {
                // Hinged, convex looking glass framed by two triangular ears.
                let center = vec3(-0.035, 0.984, 0.);
                shaft(
                    s,
                    center - Vec3::X * 0.184,
                    center + Vec3::X * 0.123,
                    0.213,
                    0.387,
                    ENAMEL,
                );
                shaft(
                    s,
                    center + Vec3::X * 0.122,
                    center + Vec3::X * 0.232,
                    0.365,
                    0.192,
                    PORCELAIN,
                );
                shaft(
                    s,
                    center + Vec3::X * 0.23,
                    center + Vec3::X * 0.273,
                    0.191,
                    0.068,
                    IVORY,
                );
                hoop(
                    s,
                    center + Vec3::X * 0.135,
                    Vec3::Y,
                    Vec3::Z,
                    0.46,
                    0.087,
                    GOLD,
                );
                for d in BOTH {
                    let ear = center + vec3(0., 0.074, 0.369 * d);
                    shaft(
                        s,
                        ear,
                        ear + vec3(-0.147, 0.392, 0.216 * d),
                        0.106,
                        0.012,
                        BRASS,
                    );
                }
            } else {
                band(s, 0.643, 0.286, 0.238, 0.287, INK);
                band(s, 0.869, 0.079, 0.339, 0.325, BRASS);
                band(s, 0.935, 0.131, 0.316, 0.151, plate);
                for d in BOTH {
                    s.block(
                        vec3(0.23, 0.792, 0.102 * d),
                        vec3(0.061, 0.052, 0.124),
                        PORCELAIN,
                    );
                    if keeper {
                        // Rectangular gate frame and two counterweights.
                        let p = vec3(-0.413, 0.327, 0.376 * d);
                        s.block(p + Vec3::Y * 0.482, vec3(0.139, 1.199, 0.126), LACQUER);
                        s.block(p, vec3(0.26, 0.49, 0.24), GOLD);
                        s.block(p + Vec3::Y * 0.978, vec3(0.225, 0.079, 0.222), GOLD);
                    } else {
                        let pin = vec3(-0.256, 0.462, d * 0.133);
                        shaft(
                            s,
                            pin,
                            pin + vec3(-0.18, 0.378, d * 0.118),
                            0.119,
                            0.104,
                            PATINA,
                        );
                    }
                }
                if keeper {
                    s.block(vec3(-0.413, 1.243, 0.), vec3(0.155, 0.12, 1.065), CARMINE);
                    band(s, 1.064, 0.149, 0.144, 0.117, PATINA);
                } else {
                    band(s, 1.057, 0.152, 0.128, 0.189, GOLD);
                }
            }
        }
        Part::Boot(_) => {
            band(s, -0.393, 0.434, 0.121, 0.149, ENAMEL);
            band(s, -0.334, 0.217, 0.143, 0.152, plate);
            band(s, -0.174, 0.055, 0.16, 0.161, GOLD);
            s.block(vec3(0.043, -0.41, 0.), vec3(0.336, 0.134, 0.25), LACQUER);
            s.block(vec3(0.153, -0.378, 0.), vec3(0.16, 0.147, 0.259), BRASS);
        }
        Part::Arm(side) => {
            let elbow = vec3(0.133, -0.237, 0.);
            shaft(s, Vec3::ZERO, elbow, 0.149, 0.097, ENAMEL);
            shaft(s, elbow, GRIP, 0.136, 0.122, BRASS);
            shaft(
                s,
                elbow.lerp(GRIP, 0.211),
                elbow.lerp(GRIP, 0.513),
                0.147,
                0.141,
                INK,
            );
            if mirror {
                hoop(
                    s,
                    GRIP + Vec3::X * 0.022,
                    Vec3::Y,
                    Vec3::Z,
                    0.192,
                    0.054,
                    GOLD,
                );
                shaft(s, GRIP, GRIP + Vec3::X * 0.101, 0.111, 0.089, PORCELAIN);
            } else if keeper && side > 0. {
                let head = GRIP + Vec3::Y * 0.821;
                shaft(s, GRIP - Vec3::Y * 0.38, head, 0.067, 0.075, LACQUER);
                s.block(head, vec3(0.54, 0.419, 0.233), ENAMEL);
                for i in [-1., 1.] {
                    s.block(
                        head + Vec3::Y * (0.163 * i),
                        vec3(0.639, 0.095, 0.285),
                        BRASS,
                    );
                    s.block(
                        head + vec3(0.37, 0.133 * i, 0.),
                        vec3(0.153, 0.135, 0.242),
                        GOLD,
                    );
                }
                shaft(
                    s,
                    head - Vec3::Z * 0.146,
                    head + Vec3::Z * 0.146,
                    0.105,
                    0.105,
                    PORCELAIN,
                );
            } else {
                let axis = Vec3::X;
                shaft(
                    s,
                    GRIP - axis * 0.076,
                    GRIP + axis * 0.18,
                    0.138,
                    0.197,
                    plate,
                );
                shaft(
                    s,
                    GRIP + axis * 0.136,
                    GRIP + axis * 0.216,
                    0.212,
                    0.21,
                    GOLD,
                );
                shaft(
                    s,
                    GRIP + axis * 0.208,
                    GRIP + axis * 0.294,
                    0.187,
                    0.074,
                    STEEL_BLUE,
                );
            }
        }
    }
}

pub(super) fn pose(m: &Demon, part: Part, f: Motion) -> Option<Transform> {
    let Part::Arm(side) = part else {
        return None;
    };
    let (roll, yaw) = match m.kind.base() {
        BronzeGuard => (
            0.21 + 0.531 * f.lift - 0.72 * f.hit,
            side * (0.611 * f.hit - 0.573 * f.lift),
        ),
        SunMirror => (
            0.178 + 0.988 * f.lift - 0.145 * f.hit,
            side * (0.577 * f.lift - 0.417 * f.hit),
        ),
        SealKeeper if side > 0. && m.overhead => (0.214 + 0.697 * f.lift - 1.493 * f.hit, 0.),
        SealKeeper if side > 0. => (
            0.082 - 0.941 * (f.lift + f.hit),
            1.034 * f.lift - 0.857 * f.hit,
        ),
        _ => (-0.181 + 0.4 * f.lift, 0.),
    };
    Some(shoulder(side, f, roll, yaw))
}

#[test]
fn sluice_machinery() {
    check(&[BronzeGuard, SunMirror, SealKeeper, SunLord]);
}
