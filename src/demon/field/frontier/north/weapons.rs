//! Local +X advances, +Y rises, +Z is the main hand.
use super::*;

pub(super) fn bell(s: &mut Stonework, top: Vec3, size: f32, lit: bool) {
    let lip = top - Vec3::Y * size;
    let core = if lit { IVORY } else { DARK_BRASS };
    shaft(
        s,
        top,
        lip,
        0.32 * size,
        0.63 * size,
        if lit { GOLD } else { COPPER },
    );
    shaft(
        s,
        lip + Vec3::Y * size * 0.19,
        lip,
        0.67 * size,
        0.74 * size,
        if lit { BLADE } else { BRASS },
    );
    shaft(
        s,
        lip,
        lip - Vec3::Y * size * 0.294,
        0.129 * size,
        0.227 * size,
        core,
    );
}

fn axe(s: &mut Stonework, length: f32, wide: f32) {
    let root = GRIP + Vec3::Y * length;
    shaft(
        s,
        GRIP - Vec3::Y * 0.354,
        root + Vec3::Y * 0.128,
        0.048,
        0.057,
        CEDAR,
    );
    shaft(
        s,
        root - Vec3::X * 0.148,
        root + Vec3::X * 0.151,
        0.117,
        0.122,
        STEEL_BLUE,
    );
    let face = root + Vec3::X * 0.121;
    edge(
        s,
        face,
        &[
            (-wide, 0.231, 0.064),
            (-0.091, 0.092, 0.153),
            (0.083, 0.097, 0.169),
            (wide * 0.86, 0.183, 0.054),
        ],
        0.079,
        STEEL_BLUE,
        BLADE,
    );
    shaft(
        s,
        root - Vec3::Z * 0.135,
        root + Vec3::Z * 0.135,
        0.057,
        0.057,
        COPPER,
    );
}

fn lance(s: &mut Stonework, length: f32) {
    let tip = GRIP + Vec3::X * length;
    shaft(s, GRIP - Vec3::X * length * 0.6, tip, 0.046, 0.035, CEDAR);
    shaft(s, tip - Vec3::X * 0.159, tip, 0.085, 0.056, CARMINE);
    shaft(s, tip, tip + Vec3::X * 0.103, 0.045, 0.094, STEEL_BLUE);
    shaft(
        s,
        tip + Vec3::X * 0.103,
        tip + Vec3::X * 0.394,
        0.094,
        0.008,
        BLADE,
    );
}

// One folded face and two tapered tails. A missing lower corner on the
// captain's banner distinguishes it from the tall bronze command standard.
pub(super) fn pennant(s: &mut Stonework, long: bool) {
    let high = if long { 1.204 } else { 0.881 };
    let pole = GRIP + Vec3::Y * high;
    shaft(
        s,
        GRIP - Vec3::Y * 0.448,
        pole,
        0.053,
        0.044,
        if long { COPPER } else { CEDAR },
    );
    shaft(s, pole, pole + Vec3::Y * 0.193, 0.101, 0.009, GOLD);
    let trim = if long { GOLD } else { SNOW };
    let width = if long { 0.675 } else { 0.461 };
    let top = pole - Vec3::Y * 0.064;
    shaft(
        s,
        top + Vec3::X * 0.097,
        top - Vec3::X * width,
        0.046,
        0.038,
        trim,
    );
    let bottom = if long { -0.701 } else { -0.459 };
    edge(
        s,
        top,
        &[
            (bottom, -width * 0.86, 0.057),
            (-0.297, -width * 0.542, width * 0.52),
            (0., -width * 0.454, width * 0.465),
        ],
        0.058,
        if long { VIOLET } else { INK },
        if long { COPPER } else { CARMINE },
    );
    edge(
        s,
        top,
        &[
            (bottom * 0.71, -width * 0.218, 0.021),
            (-0.255, -width * 0.174, width * 0.157),
        ],
        0.035,
        trim,
        trim,
    );
    let pin = top + vec3(-width * 0.485, -0.202, 0.);
    shaft(
        s,
        pin - Vec3::Z * 0.076,
        pin + Vec3::Z * 0.076,
        0.104,
        0.104,
        trim,
    );
}

fn shield(s: &mut Stonework, giant: bool) {
    let r = if giant { 0.612 } else { 0.418 };
    let metal = if giant { COPPER } else { STEEL_BLUE };
    let p = GRIP + Vec3::X * 0.112;
    shaft(s, GRIP, p, 0.147, 0.173, INK);
    shaft(s, p, p + Vec3::X * 0.079, r, r, metal);
    shaft(
        s,
        p + Vec3::X * 0.077,
        p + Vec3::X * 0.145,
        r * 0.85,
        r * 0.72,
        INDIGO,
    );
    shaft(
        s,
        p + Vec3::X * 0.131,
        p + Vec3::X * 0.268,
        r * 0.387,
        r * 0.113,
        if giant { GOLD } else { RIME },
    );
    if giant {
        for d in BOTH {
            let tip = p + Vec3::Z * 0.426 * d;
            shaft(
                s,
                tip,
                tip + vec3(0.146, 0.415, d * 0.133),
                0.132,
                0.023,
                GOLD,
            );
        }
    }
}

pub(super) fn equip(s: &mut Stonework, k: Kind, d: f32) {
    match k {
        HookElder => {
            let tip = GRIP + Vec3::Y * 0.583;
            shaft(s, GRIP - Vec3::Y * 0.221, tip, 0.059, 0.051, CEDAR);
            let hook = tip + vec3(0.195, 0.151, 0.);
            shaft(s, tip, hook, 0.085, 0.076, STEEL_BLUE);
            shaft(s, hook, hook + vec3(0.166, -0.073, 0.), 0.076, 0.06, BLADE);
            shaft(
                s,
                hook + vec3(0.166, -0.073, 0.),
                hook + vec3(0.101, -0.266, 0.),
                0.06,
                0.009,
                BLADE,
            );
        }
        Golem => {
            shaft(
                s,
                GRIP - Vec3::X * 0.239,
                GRIP + Vec3::X * 0.084,
                0.193,
                0.244,
                STEEL_BLUE,
            );
            shaft(
                s,
                GRIP + Vec3::X * 0.081,
                GRIP + Vec3::X * 0.309,
                0.244,
                0.057,
                RIME,
            );
            shaft(
                s,
                GRIP,
                GRIP + vec3(-0.074, 0.343, d * 0.106),
                0.136,
                0.009,
                BLADE,
            );
        }
        BellCaster => {
            let top = GRIP + Vec3::X * 0.254;
            shaft(s, GRIP - Vec3::X * 0.083, top, 0.031, 0.027, BRASS);
            bell(s, top, if d > 0. { 0.39 } else { 0.271 }, true);
        }
        _ if d < 0. => {}
        Lumberjack => axe(s, 0.551, 0.194),
        BoughAxe => axe(s, 0.939, 0.372),
        Needler => {
            for i in -1..=1 {
                let tip = GRIP + vec3(0.517, 0.109 * i as f32, 0.);
                shaft(s, GRIP, tip, 0.043, 0.023, NEEDLE);
                shaft(s, tip, tip + Vec3::X * 0.157, 0.036, 0.005, BLADE);
            }
        }
        IceThief => lance(s, 0.482),
        Netter => {
            let p = GRIP + Vec3::X * 0.241;
            shaft(s, GRIP, p, 0.055, 0.05, CEDAR);
            hoop(s, p, Vec3::Y, Vec3::Z, 0.369, 0.053, SAND);
            for sign in BOTH {
                let z = Vec3::Z * 0.117 * sign;
                let y = Vec3::Y * 0.117 * sign;
                shaft(
                    s,
                    p + z - Vec3::Y * 0.31,
                    p + z + Vec3::Y * 0.31,
                    0.019,
                    0.019,
                    SAND,
                );
                shaft(
                    s,
                    p + y - Vec3::Z * 0.31,
                    p + y + Vec3::Z * 0.31,
                    0.019,
                    0.019,
                    SAND,
                );
            }
        }
        Pickaxe => {
            let p = GRIP + Vec3::Y * 0.561;
            shaft(s, GRIP - Vec3::Y * 0.211, p, 0.047, 0.059, CEDAR);
            for sign in BOTH {
                let fork = p + Vec3::X * 0.244 * sign;
                shaft(s, p, fork, 0.112, 0.072, STEEL_BLUE);
                shaft(
                    s,
                    fork,
                    fork + vec3(0.16 * sign, -0.138, 0.),
                    0.072,
                    0.011,
                    BLADE,
                );
            }
        }
        Riveter => {
            let p = GRIP + Vec3::Y * 0.079;
            let bow = p + Vec3::X * 0.393;
            shaft(s, p - Vec3::X * 0.267, bow, 0.088, 0.067, CEDAR);
            for sign in BOTH {
                let tip = bow + vec3(-0.122, 0., 0.348 * sign);
                shaft(s, bow, tip, 0.073, 0.027, COPPER);
                shaft(s, tip, p, 0.018, 0.018, SAND);
            }
            shaft(
                s,
                p + Vec3::Y * 0.083,
                bow + vec3(0.192, 0.083, 0.),
                0.038,
                0.026,
                BLADE,
            );
        }
        ChainChief => {
            let axis = vec3(0.267, 0.964, 0.);
            for i in 0..5 {
                let v = if i % 2 == 0 {
                    Vec3::Z
                } else {
                    vec3(0.964, -0.267, 0.)
                };
                hoop(
                    s,
                    GRIP + axis * (0.068 + 0.139 * i as f32),
                    axis,
                    v,
                    0.109,
                    0.037,
                    STEEL_BLUE,
                );
            }
            let p = GRIP + axis * 0.868;
            shaft(s, p - axis * 0.193, p, 0.145, 0.259, DARK_BRASS);
            shaft(s, p, p + axis * 0.193, 0.259, 0.163, COPPER);
            shaft(s, p + axis * 0.19, p + axis * 0.271, 0.174, 0.142, GOLD);
        }
        Pikeman => lance(s, 1.046),
        FlagGuard => pennant(s, false),
        BannerChief => {
            lance(s, 0.919);
            edge(
                s,
                GRIP + Vec3::X * 0.608,
                &[
                    (-0.454, -0.235, 0.038),
                    (-0.147, -0.069, 0.164),
                    (0., 0., 0.131),
                ],
                0.043,
                VIOLET,
                CARMINE,
            );
        }
        IceGuard | BronzeGiant => shield(s, k == BronzeGiant),
        _ => unreachable!(),
    }
}
