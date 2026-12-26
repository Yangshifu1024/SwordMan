//! The wolf's crescent opens skyward, the boar's tusks curl forward,
//! the dragon's whiskers fan sideways. Keep their profiles legible in grey.
use super::*;

pub(super) fn beast(s: &mut Stonework, k: Kind, part: Part, awake: bool) {
    let (hide, under, ridge) = match k {
        MoonWolf => (0x73849e, INDIGO, 0xe7fbff),
        RockBoar => (0x764438, 0x332133, 0xb36a45),
        FloodDragon => (JADE, 0x152946, PORCELAIN),
        SunLion => (0xca7633, 0x72352b, GOLD),
        SnowBear => (0xe7f4f7, 0x273654, 0xa2bcd7),
        IceTurtle => (0x457185, 0x1a2745, FROST),
        _ => unreachable!(),
    };
    if !matches!(part, Part::Body) {
        paws(s, k, matches!(part, Part::Arm(_)), hide, under);
        return;
    }
    let big = matches!(k, RockBoar | SnowBear);
    let chest = vec3(0.33, if big { 0.16 } else { 0.075 }, 0.);
    let hip = vec3(-0.50, 0., 0.);
    let face = match k {
        IceTurtle => vec3(0.709, 0.006, 0.),
        RockBoar => vec3(0.60, 0.076, 0.),
        SnowBear => vec3(0.56, 0.48, 0.),
        FloodDragon => vec3(0.75, 0.328, 0.),
        _ => vec3(0.585, 0.28, 0.),
    };
    let short = matches!(k, SunLion | SnowBear | IceTurtle);
    let snout = face
        + vec3(
            if short { 0.306 } else { 0.482 },
            if k == RockBoar { -0.144 } else { -0.075 },
            0.,
        );
    shaft(
        s,
        hip,
        chest,
        if big { 0.38 } else { 0.286 },
        if big { 0.494 } else { 0.372 },
        hide,
    );
    shaft(s, chest - Vec3::Y * 0.163, face, 0.31, 0.247, ridge);
    shaft(
        s,
        face - Vec3::X * 0.233,
        face + Vec3::X * 0.172,
        0.35,
        0.231,
        hide,
    );
    shaft(
        s,
        face,
        snout,
        0.209,
        if k == RockBoar { 0.157 } else { 0.112 },
        if k == SnowBear { ridge } else { hide },
    );
    shaft(s, snout, snout + Vec3::X * 0.094, 0.125, 0.073, under);
    eyes(
        s,
        face + vec3(0.098, 0.088, 0.231),
        if awake { IVORY } else { HONEY },
    );
    if !matches!(k, FloodDragon | IceTurtle | SnowBear) {
        let tail = hip + vec3(-0.368, 0.1, 0.);
        let end = if k == MoonWolf {
            vec3(-1.35, 0.40, 0.19)
        } else {
            vec3(-0.948, 0.64, 0.17)
        };
        shaft(s, hip, tail, 0.12, 0.11, under);
        shaft(
            s,
            tail,
            end,
            if k == RockBoar { 0.073 } else { 0.159 },
            0.011,
            ridge,
        );
    }
    for d in BOTH {
        let cheek = face + vec3(-0.063, 0.04, 0.194 * d);
        if matches!(k, MoonWolf | RockBoar | SnowBear) {
            let ear = cheek + vec3(-0.106, 0.11, 0.);
            let tip = ear + vec3(-0.123, if k == MoonWolf { 0.38 } else { 0.185 }, d * 0.095);
            shaft(
                s,
                ear,
                tip,
                0.157,
                if k == SnowBear { 0.103 } else { 0.016 },
                under,
            );
        }
        if k == RockBoar {
            let a = snout + vec3(-0.17, -0.105, d * 0.12);
            barb(
                s,
                a,
                a + vec3(0.165, 0.166, 0.303 * d),
                a + vec3(0.028, 0.629, 0.43 * d),
                0.142,
                IVORY,
            );
            for i in 0..3 {
                let slab = chest + vec3(-0.293 * i as f32, 0.223, d * 0.235);
                let delta = if awake {
                    vec3(-0.235, 0.665, d * 0.223)
                } else {
                    vec3(-0.271, 0.302, d * 0.13)
                };
                shaft(s, slab, slab + delta, 0.247, 0.132, STEEL);
                shaft(
                    s,
                    slab + delta * 0.69,
                    slab + delta * 0.81,
                    0.179,
                    0.162,
                    if awake { HONEY } else { ridge },
                );
            }
        } else if k == MoonWolf {
            // A broken shackle swings back from the cheek; the crescent
            // mane separates into two long silver arcs in the second form.
            let a = chest + vec3(0.066, 0.067, d * 0.23);
            let bend = a + vec3(-0.292, 0.271, d * 0.234);
            let tip = if awake {
                vec3(-0.63, 1.255, d * 0.917)
            } else {
                vec3(-0.352, 0.98, d * 0.503)
            };
            barb(s, a, bend, tip, 0.244, ridge);
            for i in 0..3 {
                let p = a - vec3(0.221 * i as f32, 0.174, 0.);
                shaft(
                    s,
                    p,
                    p + vec3(-0.361, 0.191, d * if awake { 0.55 } else { 0.275 }),
                    0.18,
                    0.008,
                    if awake { FROST } else { under },
                );
            }
            let lock = vec3(0.267, 0.154, d * 0.371);
            hoop(s, lock, Vec3::X, Vec3::Y, 0.148, 0.049, BRASS);
            hoop(
                s,
                lock + vec3(-0.177, -0.097, 0.),
                Vec3::X,
                Vec3::Z,
                0.121,
                0.044,
                SAND,
            );
            let jaw = snout + vec3(-0.105, -0.047, d * 0.084);
            shaft(s, jaw, jaw - vec3(0.04, 0.223, 0.), 0.051, 0.01, IVORY);
        } else if k == SnowBear {
            for i in 0..3 {
                let p = chest + vec3(-0.198 * i as f32, 0.185, d * 0.304);
                let r = if awake { 0.746 } else { 0.392 };
                shaft(
                    s,
                    p,
                    p + vec3(-0.302, r - (i as f32) * 0.077, 0.26 * d),
                    0.234,
                    0.019,
                    if awake { FROST } else { hide },
                );
            }
            shaft(
                s,
                cheek,
                cheek + vec3(-0.12, -0.17, 0.236 * d),
                0.194,
                0.064,
                ridge,
            );
            shaft(
                s,
                cheek + vec3(0., -0.18, 0.),
                chest + vec3(0.216, -0.24, 0.),
                0.133,
                0.062,
                under,
            );
        } else if k == FloodDragon {
            let brow = cheek + vec3(-0.02, 0.146, 0.);
            barb(
                s,
                brow,
                brow + vec3(-0.256, 0.136, d * 0.143),
                brow + vec3(-0.319, 0.487, d * 0.231),
                0.119,
                BRASS,
            );
            let whisker = snout - vec3(0.113, 0.04, d * 0.078);
            barb(
                s,
                whisker,
                whisker + vec3(-0.046, 0.016, d * 0.419),
                whisker + vec3(-0.362, 0.13, d * 0.695),
                0.055,
                IVORY,
            );
            for i in 0..3 {
                let p = chest + vec3(-0.291 * i as f32, 0.206, d * 0.121);
                let height = if awake { 0.844 } else { 0.517 };
                shaft(
                    s,
                    p,
                    p + vec3(
                        -0.298,
                        height - 0.077 * i as f32,
                        d * if awake { 0.394 } else { 0.1 },
                    ),
                    0.167,
                    0.01,
                    ridge,
                );
            }
        } else if k == IceTurtle {
            let edge = vec3(-0.077, -0.079, d * 0.622);
            for i in -1..=1 {
                let p = edge + Vec3::X * 0.34 * i as f32;
                shaft(
                    s,
                    p,
                    p + vec3(
                        -0.136,
                        if awake { 0.761 } else { 0.348 },
                        d * if awake { 0.38 } else { 0.129 },
                    ),
                    0.172,
                    0.024,
                    ridge,
                );
            }
        }
    }
    match k {
        FloodDragon => {
            let curl = vec3(-1.181, 0.117, -0.28);
            shaft(s, hip, curl, 0.273, 0.162, hide);
            barb(
                s,
                curl,
                vec3(-1.434, 0.161, 0.146),
                vec3(-1.283, 0.463, 0.495),
                0.173,
                ridge,
            );
            hoop(
                s,
                curl + vec3(0.17, -0.024, 0.021),
                Vec3::Y,
                Vec3::Z,
                0.252,
                0.067,
                GOLD,
            );
            hoop(
                s,
                vec3(0.32, 0.089, 0.),
                Vec3::Y,
                Vec3::Z,
                0.417,
                0.067,
                BRASS,
            );
        }
        IceTurtle => {
            let base = vec3(-0.068, -0.15, 0.);
            shaft(s, base, base + Vec3::Y * 0.115, 0.869, 0.879, BRASS);
            shaft(
                s,
                base + Vec3::Y * 0.114,
                base + Vec3::Y * 0.489,
                0.88,
                0.538,
                under,
            );
            shaft(
                s,
                base + Vec3::Y * 0.487,
                base + Vec3::Y * 0.606,
                0.559,
                0.397,
                JADE,
            );
            shaft(
                s,
                base + Vec3::Y * 0.578,
                base + Vec3::Y * if awake { 1.011 } else { 0.714 },
                0.207,
                0.054,
                ridge,
            );
        }
        SunLion => {
            let hub = vec3(0.27, 0.275, 0.);
            hoop(s, hub, Vec3::Y, Vec3::Z, 0.705, 0.172, BRASS);
            for i in 0..12 {
                let (sn, cs) = (TAU * i as f32 / 12.).sin_cos();
                let ray = vec3(0., cs, sn);
                let mut tip = hub + ray * if awake { 1.073 } else { 0.805 };
                tip.x -= if awake { 0.075 } else { 0.254 };
                tip.y = tip.y.max(-0.402);
                shaft(
                    s,
                    hub + ray * 0.476,
                    tip,
                    0.178,
                    0.024,
                    if i % 2 == 0 { ridge } else { JADE },
                );
            }
            for d in BOTH {
                let jaw = face + vec3(0.134, -0.063, d * 0.183);
                shaft(
                    s,
                    jaw,
                    jaw + vec3(0.135, -0.179, d * 0.076),
                    0.12,
                    0.012,
                    IVORY,
                );
                shaft(
                    s,
                    face + vec3(-0.105, 0.116, d * 0.172),
                    face + vec3(0., 0.386, d * 0.245),
                    0.137,
                    0.083,
                    JADE,
                );
            }
        }
        _ => {}
    }
}

fn paws(s: &mut Stonework, k: Kind, front: bool, hide: u32, under: u32) {
    let bear = k == SnowBear;
    let knee = vec3(if front { -0.044 } else { 0.098 }, -0.221, 0.);
    let ankle = vec3(0.029, -0.462, 0.);
    let broad = matches!(k, RockBoar | SnowBear | IceTurtle);
    let r = if broad { 0.207 } else { 0.147 };
    shaft(s, Vec3::Y * 0.071, knee, r * 1.13, r, hide);
    shaft(s, knee, ankle, r, r * 0.738, under);
    let end = ankle + vec3(if bear { 0.238 } else { 0.171 }, -0.021, 0.);
    shaft(s, ankle - Vec3::X * 0.067, end, r * 0.861, r * 0.606, under);
    for i in -1..=1 {
        let a = end + Vec3::Z * i as f32 * 0.064;
        shaft(
            s,
            a,
            a + vec3(if bear { 0.211 } else { 0.126 }, -0.084, 0.),
            0.042,
            0.008,
            if bear { INK } else { IVORY },
        );
    }
    if matches!(k, SunLion | MoonWolf) {
        shaft(
            s,
            knee,
            knee.lerp(ankle, 0.371),
            r * 1.094,
            r * 1.034,
            if k == MoonWolf { BRASS } else { JADE },
        );
    }
}
