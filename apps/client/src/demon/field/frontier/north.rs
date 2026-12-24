//! Beiming's silhouettes read from the top: pine boughs, folded nets,
//! foundry helmets, split pennants and the paired bells of the palace.
//! All weapon sockets are local to the same mesh as the hand.
use super::*;

mod beasts;
mod puppeteer;
mod weapons;

const SNOW: u32 = 0xd7e7f1;
const FIR: u32 = 0x255350;
const CEDAR: u32 = 0x522f25;
const NEEDLE: u32 = 0x87ccb1;
const SLATE: u32 = 0x354468;
const RIME: u32 = 0x92d5ff;
const OXIDE: u32 = 0xa24936;
const VIOLET: u32 = 0x633759;
const JADE: u32 = 0x36c2af;
const COPPER: u32 = 0xd78843;

fn costume(k: Kind) -> Option<(u32, u32, bool)> {
    Some(match k {
        Lumberjack => (CEDAR, OXIDE, false),
        Needler => (FIR, NEEDLE, false),
        BoughAxe => (FIR, COPPER, true),
        IceThief => (SLATE, RIME, false),
        Netter => (0x265670, SAND, false),
        HookElder => (0x343465, SNOW, true),
        Pickaxe => (0x683e34, BRASS, false),
        Riveter => (STEEL, OXIDE, false),
        ChainChief => (INK, COPPER, true),
        Pikeman => (SLATE, SNOW, false),
        FlagGuard => (VIOLET, BRASS, false),
        BannerChief => (0x452946, CARMINE, true),
        IceGuard => (INDIGO, STEEL_BLUE, false),
        Golem => (STEEL_BLUE, RIME, true),
        BellCaster => (0x383059, JADE, false),
        BronzeGiant => (DARK_BRASS, COPPER, true),
        _ => return None,
    })
}

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part) -> bool {
    match k {
        FrostWolf | Otter | MineBeast | Ibex => beasts::draw(s, k, part),
        Puppeteer => puppeteer::draw(s, part),
        _ => {
            let Some((cloth, trim, heavy)) = costume(k) else {
                return false;
            };
            human(s, part, cloth, trim, heavy);
            match part {
                Part::Body => headgear(s, k, cloth, trim),
                Part::Arm(side) => weapons::equip(s, k, side),
                Part::Boot(_) if heavy => {
                    s.block(vec3(0.124, -0.266, 0.), vec3(0.074, 0.204, 0.18), trim);
                    s.block(vec3(0.201, -0.396, 0.), vec3(0.091, 0.129, 0.185), cloth);
                }
                _ => {}
            }
        }
    }
    true
}

fn headgear(s: &mut Stonework, k: Kind, cloth: u32, trim: u32) {
    match k {
        Lumberjack | Needler | BoughAxe => {
            // A fur cap, a bundle of quills or a forked living mantle.
            band(
                s,
                1.009,
                0.1,
                0.313,
                0.32,
                if k == Lumberjack { SAND } else { trim },
            );
            band(s, 1.1, 0.166, 0.313, 0.127, cloth);
            for d in BOTH {
                let ear = vec3(-0.047, 1.046, d * 0.258);
                shaft(
                    s,
                    ear,
                    ear + vec3(-0.122, -0.289, 0.043 * d),
                    0.098,
                    0.065,
                    if k == Lumberjack { SAND } else { FIR },
                );
                if k == BoughAxe {
                    let root = vec3(-0.133, 0.475, d * 0.312);
                    let tip = root + vec3(-0.432, 0.876, d * 0.313);
                    shaft(s, root, tip, 0.097, 0.024, CEDAR);
                    for i in 0..3 {
                        let p = root.lerp(tip, 0.18 + 0.294 * i as f32);
                        shaft(
                            s,
                            p,
                            p + vec3(-0.17, 0.297, d * 0.197),
                            0.131,
                            0.008,
                            if i == 2 { NEEDLE } else { FIR },
                        );
                    }
                }
            }
            if k == Needler {
                let q = vec3(-0.308, 0.268, -0.166);
                shaft(s, q, q + Vec3::Y * 0.423, 0.103, 0.173, CEDAR);
                for i in -1..=1 {
                    let d = i as f32;
                    shaft(
                        s,
                        q + Vec3::Y * 0.399,
                        q + vec3(-0.208, 0.967 - d.abs() * 0.159, 0.242 * d),
                        0.065,
                        0.009,
                        NEEDLE,
                    );
                }
            }
            if k == Lumberjack {
                let p = vec3(-0.173, 0.654, 0.);
                shaft(s, p, p - vec3(0.414, 0.273, 0.17), 0.131, 0.057, OXIDE);
            }
        }
        IceThief | Netter | HookElder => {
            if k == IceThief {
                band(s, 0.991, 0.203, 0.311, 0.213, cloth);
                shaft(
                    s,
                    vec3(-0.07, 1.115, 0.),
                    vec3(-0.475, 1.229, 0.),
                    0.159,
                    0.018,
                    trim,
                );
                return;
            }
            let old = k == HookElder;
            let brim = if old { 0.503 } else { 0.419 };
            band(s, 0.997, 0.055, brim, brim, DARK_BRASS);
            band(
                s,
                1.046,
                if old { 0.155 } else { 0.284 },
                brim,
                0.081,
                if old { STEEL_BLUE } else { BRASS },
            );
            band(s, 1.018, 0.043, brim + 0.012, brim + 0.012, SAND);
            if old {
                shaft(
                    s,
                    vec3(0.228, 0.797, 0.),
                    vec3(0.415, 0.354, 0.),
                    0.179,
                    0.038,
                    SNOW,
                );
                for d in BOTH {
                    let a = vec3(0.197, 0.792, d * 0.075);
                    shaft(
                        s,
                        a,
                        a + vec3(0.221, -0.233, d * 0.204),
                        0.087,
                        0.011,
                        IVORY,
                    );
                }
            } else {
                hoop(
                    s,
                    vec3(-0.325, 0.497, 0.),
                    Vec3::Y,
                    Vec3::Z,
                    0.381,
                    0.093,
                    SAND,
                );
            }
        }
        Pickaxe | Riveter | ChainChief => {
            let chief = k == ChainChief;
            band(s, 0.979, 0.086, 0.36, 0.356, trim);
            band(
                s,
                1.053,
                if chief { 0.386 } else { 0.182 },
                0.319,
                if chief { 0.298 } else { 0.136 },
                STEEL,
            );
            if chief {
                band(s, 1.381, 0.084, 0.337, 0.357, COPPER);
                band(s, 1.449, 0.042, 0.263, 0.256, INK);
                for d in BOTH {
                    let t = vec3(-0.24, 0.559, d * 0.395);
                    shaft(
                        s,
                        t,
                        t + vec3(-0.166, 0.506, d * 0.063),
                        0.166,
                        0.109,
                        DARK_BRASS,
                    );
                    shaft(
                        s,
                        t + vec3(-0.155, 0.463, d * 0.056),
                        t + vec3(-0.19, 0.554, d * 0.07),
                        0.155,
                        0.154,
                        COPPER,
                    );
                }
                for z in [-0.146, 0., 0.146] {
                    s.block(vec3(0.273, 1.224, z), vec3(0.104, 0.158, 0.053), GOLD);
                }
            } else if k == Pickaxe {
                shaft(
                    s,
                    vec3(0.196, 1.067, 0.),
                    vec3(0.383, 1.087, 0.),
                    0.143,
                    0.094,
                    BRASS,
                );
                shaft(
                    s,
                    vec3(0.373, 1.087, 0.),
                    vec3(0.414, 1.087, 0.),
                    0.079,
                    0.076,
                    IVORY,
                );
            } else {
                for d in BOTH {
                    let p = vec3(0.218, 0.933, 0.132 * d);
                    shaft(s, p, p + Vec3::X * 0.078, 0.114, 0.106, DARK_BRASS);
                    shaft(
                        s,
                        p + Vec3::X * 0.076,
                        p + Vec3::X * 0.11,
                        0.083,
                        0.072,
                        RIME,
                    );
                    let tube = vec3(-0.324, 0.082, d * 0.151);
                    shaft(s, tube, tube + vec3(-0.099, 0.86, 0.), 0.101, 0.116, BRASS);
                }
            }
        }
        Pikeman | FlagGuard | BannerChief => {
            band(s, 0.995, 0.259, 0.332, 0.106, cloth);
            band(s, 1.013, 0.069, 0.348, 0.322, trim);
            let cap = vec3(0., 1.211, 0.);
            let plume = if k == Pikeman { SNOW } else { CARMINE };
            shaft(s, cap, cap + vec3(-0.333, 0.244, 0.), 0.091, 0.017, plume);
            for d in BOTH {
                let p = vec3(-0.109, 0.615, d * 0.22);
                if k == Pikeman {
                    shaft(
                        s,
                        p,
                        p + vec3(-0.314, -0.515, 0.093 * d),
                        0.179,
                        0.101,
                        SNOW,
                    );
                } else if k == BannerChief || d < 0. {
                    let tip = p + vec3(-0.26, 0.713, 0.218 * d);
                    shaft(s, p, tip, 0.038, 0.028, GOLD);
                    edge(
                        s,
                        tip,
                        &[
                            (-0.436, -0.302, 0.033),
                            (-0.224, -0.153, 0.221),
                            (0., -0.129, 0.134),
                        ],
                        0.033,
                        VIOLET,
                        plume,
                    );
                }
            }
        }
        IceGuard | BronzeGiant | Golem | BellCaster => {
            if k == BellCaster {
                band(s, 1.009, 0.374, 0.303, 0.156, VIOLET);
                band(s, 1.249, 0.059, 0.241, 0.229, GOLD);
                hoop(
                    s,
                    vec3(-0.279, 0.842, 0.),
                    Vec3::Y,
                    Vec3::Z,
                    0.624,
                    0.06,
                    JADE,
                );
                return;
            }
            let crystal = k == Golem;
            band(
                s,
                0.976,
                if crystal { 0.387 } else { 0.208 },
                0.326,
                if crystal { 0.025 } else { 0.238 },
                trim,
            );
            let face = vec3(0.255, 0.781, 0.);
            shaft(s, face, face + Vec3::X * 0.107, 0.183, 0.093, cloth);
            s.block(vec3(0.327, 0.924, 0.), vec3(0.068, 0.055, 0.272), BLADE);
            for d in BOTH {
                let p = vec3(-0.108, 0.67, d * 0.291);
                let delta = match k {
                    Golem => vec3(-0.197, 0.56, 0.234 * d),
                    BronzeGiant => vec3(-0.051, 0.218, 0.49 * d),
                    _ => vec3(-0.26, 0.35, 0.073 * d),
                };
                shaft(
                    s,
                    p,
                    p + delta,
                    if crystal { 0.201 } else { 0.122 },
                    if k == BronzeGiant { 0.152 } else { 0.012 },
                    trim,
                );
                if k == BronzeGiant {
                    shaft(
                        s,
                        p + delta,
                        p + delta + Vec3::Y * 0.372,
                        0.165,
                        0.037,
                        GOLD,
                    );
                }
            }
        }
        _ => unreachable!(),
    }
}

pub(in crate::demon) fn frame(stage: u8) -> Mesh {
    let mut s = Stonework::default();
    puppeteer::torso(&mut s, stage);
    s.finish()
}

pub(super) fn pose(m: &Demon, part: Part, f: Motion) -> Option<Transform> {
    let k = m.kind.base();
    match k {
        FrostWolf | Otter | MineBeast | Ibex => return beasts::pose(m, part, f),
        Puppeteer => return Some(puppeteer::pose(m, part, f)),
        _ => {}
    }
    let (_, _, heavy) = costume(k)?;
    let (up, hit) = (f.lift, f.hit);
    let swing = matches!(k, Lumberjack | BoughAxe) || (k == ChainChief && m.overhead);
    let thrust = matches!(k, IceThief | Pikeman | BannerChief | IceGuard | BronzeGiant);
    let travel = if thrust { 0.234 } else { 0.105 };
    let lean = 0.158 * f.flash
        + if thrust {
            -0.085 * up - 0.247 * hit
        } else {
            0.124 * up - 0.185 * hit
        };
    let twist = if swing { 0.275 * hit - 0.371 * up } else { 0. };
    let body = pivot(
        vec3(travel * hit - 0.081 * up, 0.465 + f.bob, 0.),
        lean,
        twist,
    );
    let side = match part {
        Part::Body => return Some(body),
        Part::Boot(d) => {
            let lead = if thrust { 0.119 * (up + hit) } else { 0. };
            let airborne = if m.grounded { 0. } else { 0.423 * d };
            return Some(pivot(
                vec3(d * lead, 0.482 + 0.087 * (d * f.step).max(0.), d * 0.192),
                0.479 * d * f.step + airborne,
                0.,
            ));
        }
        Part::Arm(d) => d,
    };
    let at = body.transform_point(vec3(0., 0.531, side * if heavy { 0.472 } else { 0.419 }));
    let (roll, yaw) = match k {
        HookElder if (side > 0.) == m.overhead => (
            0.051 + 0.635 * up - 1.033 * hit,
            side * (0.662 * hit - 0.752 * up),
        ),
        Golem => (
            0.011 + 1.17 * up - 0.494 * hit,
            side * (0.143 * hit - 0.491 * up),
        ),
        BellCaster => (
            0.172 + up * (1.052 + 0.259 * side) - 0.53 * hit,
            -side * 0.691 * up,
        ),
        _ if side < 0. => (-0.263 + 0.424 * up - 0.327 * hit, 0.25 * up),
        _ if swing => (0.055 - 0.913 * (up + hit), 0.807 * hit - 1.094 * up),
        Pickaxe | ChainChief => (0.142 + 0.793 * up - 1.239 * hit, -0.166 * up),
        Needler => (0.113 + 0.494 * up - 0.119 * hit, -0.553 * up),
        Netter => (0.126 + 0.601 * up - 0.095 * hit, 0.286 * hit - 0.871 * up),
        Riveter => (-0.169 + 0.184 * up + 0.341 * hit, 0.245 * up),
        FlagGuard => (0.156 + 0.606 * up - 1.172 * hit, -0.274 * up),
        IceGuard | BronzeGiant => (0.099 + 0.537 * up - 0.114 * hit, 0.493 * up + 0.226 * hit),
        BannerChief if m.overhead => (0.136 + 0.88 * up - 0.118 * hit, 0.242 * up),
        _ => (0.145 + 0.292 * up - 0.141 * hit, 0.165 * up + 0.177 * hit),
    };
    Some(pivot(
        at,
        roll + 0.106 * f.flash - 0.139 * side * f.step,
        yaw,
    ))
}

#[test]
fn five_patrols_and_the_puppeteer() {
    check(&[
        FrostWolf,
        Lumberjack,
        Needler,
        BoughAxe,
        Otter,
        IceThief,
        Netter,
        HookElder,
        MineBeast,
        Pickaxe,
        Riveter,
        ChainChief,
        Ibex,
        Pikeman,
        FlagGuard,
        BannerChief,
        IceGuard,
        Golem,
        BellCaster,
        BronzeGiant,
        Puppeteer,
    ]);
}
