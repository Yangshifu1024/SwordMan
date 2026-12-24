use super::*;

pub(super) fn fighter(s: &mut Stonework, k: Kind, part: Part, awake: bool) {
    let (armor, trim) = match k {
        InkApe => (0x30314d, JADE),
        IronGiant => (0x643739, BRASS),
        SnowApe => (0xc7dbec, AZURE),
        FrostSword => (0x1e2541, FROST),
        _ => unreachable!(),
    };
    let ape = matches!(k, InkApe | SnowApe);
    if !ape || matches!(part, Part::Boot(_)) {
        human(s, part, armor, trim, true);
    }
    match part {
        Part::Body if ape => {
            let white = k == SnowApe;
            let jaw = vec3(0.386, 0.735, 0.);
            let chest = vec3(0.052, 0.608, 0.);
            shaft(s, -Vec3::Y * 0.104, chest, 0.341, 0.553, armor);
            shaft(s, chest, jaw, 0.448, 0.316, trim);
            shaft(
                s,
                jaw,
                jaw + Vec3::X * 0.183,
                0.267,
                0.184,
                if white { 0xab5644 } else { INK },
            );
            eyes(s, jaw + vec3(0.021, 0.129, 0.19), HONEY);
            for d in BOTH {
                let cheek = jaw + vec3(-0.207, 0.126, d * 0.206);
                shaft(
                    s,
                    cheek,
                    cheek + vec3(-0.25, 0.23, 0.291 * d),
                    0.232,
                    0.013,
                    armor,
                );
                let fang = jaw + vec3(0.157, -0.125, d * 0.149);
                shaft(
                    s,
                    fang,
                    fang + vec3(0.082, 0.165, d * 0.048),
                    0.069,
                    0.012,
                    IVORY,
                );
                let plate = chest + vec3(-0.074, 0.075, d * 0.376);
                shaft(
                    s,
                    plate,
                    plate + vec3(-0.327, 0.302, 0.124 * d),
                    0.287,
                    0.132,
                    armor,
                );
                if awake {
                    let glow = if white { IVORY } else { PORCELAIN };
                    for j in 0..2 {
                        let p = plate - Vec3::X * 0.152 * j as f32;
                        shaft(s, p, p + vec3(-0.363, 0.644, 0.38 * d), 0.174, 0.019, glow);
                    }
                }
            }
            if white {
                let pole = vec3(-0.304, 0.151, -0.139);
                let top = vec3(-0.686, 1.541, -0.483);
                shaft(s, pole, top, 0.073, 0.042, BRASS);
                for (j, side) in BOTH.into_iter().enumerate() {
                    let p = top - Vec3::Y * j as f32 * 0.224;
                    shaft(
                        s,
                        p,
                        p + vec3(-0.763, 0.139 * side, -0.179),
                        0.163,
                        0.014,
                        OXBLOOD,
                    );
                }
            } else {
                let tablet = vec3(-0.312, 0.246, 0.);
                shaft(
                    s,
                    tablet,
                    tablet + vec3(-0.351, 0.93, 0.),
                    0.25,
                    0.213,
                    STEEL,
                );
                shaft(
                    s,
                    tablet + vec3(-0.332, 0.873, 0.),
                    tablet + vec3(-0.446, 1.141, 0.),
                    0.216,
                    0.064,
                    JADE,
                );
            }
        }
        Part::Arm(d) if ape => {
            let wrist = vec3(0.404, -0.516, 0.056 * d);
            let elbow = vec3(0.033, -0.314, 0.176 * d);
            shaft(s, Vec3::ZERO, elbow, 0.261, 0.218, armor);
            shaft(s, elbow, wrist, 0.214, 0.175, trim);
            shaft(s, wrist, wrist + Vec3::X * 0.211, 0.209, 0.18, INK);
            if d > 0. {
                if k == SnowApe {
                    let grip = wrist + Vec3::X * 0.103;
                    let axis = vec3(0.286, 0.958, 0.);
                    let end = grip + axis * 1.676;
                    shaft(s, grip - axis * 0.524, end, 0.077, 0.097, OXBLOOD);
                    shaft(s, grip + axis * 1.255, end, 0.126, 0.143, BRASS);
                    shaft(s, end - axis * 0.13, end, 0.156, 0.151, IVORY);
                    shaft(
                        s,
                        grip - axis * 0.581,
                        grip - axis * 0.325,
                        0.134,
                        0.131,
                        BRASS,
                    );
                } else {
                    let base = elbow - vec3(0.151, -0.116, 0.05);
                    let end = wrist + vec3(0.422, 0.087, 0.);
                    shaft(s, base, end, 0.362, 0.411, STEEL);
                    for t in [0.128, 0.252, 0.81] {
                        let p = base.lerp(end, t);
                        shaft(s, p, p + Vec3::X * 0.044, 0.429, 0.423, PORCELAIN);
                    }
                    shaft(s, end, end + Vec3::X * 0.198, 0.42, 0.27, INK);
                }
            }
        }
        Part::Body if k == IronGiant => {
            let furnace = vec3(0.267, 0.409, 0.);
            let glow = if awake { IVORY } else { FIRE };
            shaft(s, furnace, furnace + Vec3::X * 0.214, 0.302, 0.25, INK);
            shaft(
                s,
                furnace + Vec3::X * 0.203,
                furnace + Vec3::X * 0.251,
                0.207,
                0.189,
                glow,
            );
            hoop(
                s,
                furnace + Vec3::X * 0.225,
                Vec3::Y,
                Vec3::Z,
                0.262,
                0.057,
                BRASS,
            );
            band(s, 1., 0.241, 0.37, 0.263, STEEL);
            band(s, 1.156, 0.106, 0.316, 0.237, BRASS);
            for d in BOTH {
                let base = vec3(-0.28, 0.26, 0.314 * d);
                let end = vec3(-0.489, 1.43, 0.465 * d);
                shaft(s, base, end, 0.163, 0.186, INK);
                shaft(s, base.lerp(end, 0.82), end, 0.221, 0.239, BRASS);
                shaft(s, end, end + Vec3::Y * 0.042, 0.167, 0.157, glow);
                if awake {
                    barb(
                        s,
                        end,
                        end + vec3(-0.112, 0.315, d * 0.141),
                        end + vec3(-0.037, 0.678, d * 0.061),
                        0.167,
                        HONEY,
                    );
                }
            }
        }
        Part::Arm(d) if k == IronGiant => {
            if d > 0. {
                let head = GRIP + Vec3::Y * 0.974;
                shaft(s, GRIP - Vec3::Y * 0.286, head, 0.079, 0.107, INK);
                shaft(
                    s,
                    head - Vec3::X * 0.387,
                    head + Vec3::X * 0.431,
                    0.324,
                    0.387,
                    STEEL,
                );
                shaft(
                    s,
                    head + Vec3::X * 0.331,
                    head + Vec3::X * 0.483,
                    0.407,
                    0.401,
                    BRASS,
                );
                s.block(head + vec3(0., 0., 0.319), vec3(0.18, 0.223, 0.071), FIRE);
            } else {
                for n in BOTH {
                    barb(
                        s,
                        GRIP,
                        GRIP + vec3(0.317, n * 0.223, 0.),
                        GRIP + vec3(0.64, n * 0.086, 0.),
                        0.128,
                        BRASS,
                    );
                }
            }
        }
        Part::Body => {
            band(s, 0.987, 0.178, 0.322, 0.228, AZURE);
            for d in BOTH {
                let crest = vec3(-0.053, 1.094, d * 0.146);
                shaft(
                    s,
                    crest,
                    crest + vec3(-0.128, 0.361, d * 0.143),
                    0.114,
                    0.009,
                    trim,
                );
                for j in 0..3 {
                    let f = j as f32;
                    let base = vec3(-0.337, -0.093, d * 0.106 * f);
                    let end = vec3(-0.487, 1.179 - 0.079 * f, d * 0.235 * (1. + f));
                    let delta = (end - base).normalize();
                    shaft(s, base, end, 0.111, 0.127, INK);
                    shaft(s, end - delta * 0.165, end, 0.144, 0.145, BRASS);
                    let hilt = end + delta * if awake { 0.743 } else { 0.251 };
                    shaft(
                        s,
                        end,
                        hilt,
                        0.074,
                        0.047,
                        if awake { FROST } else { AZURE },
                    );
                    shaft(s, hilt, hilt + delta * 0.079, 0.077, 0.086, trim);
                }
            }
        }
        Part::Arm(d) => {
            let guard = GRIP + Vec3::Y * 0.179;
            shaft(s, GRIP - Vec3::Y * 0.224, guard, 0.051, 0.046, INK);
            shaft(
                s,
                guard - Vec3::X * 0.156,
                guard + Vec3::X * 0.155,
                0.044,
                0.055,
                BRASS,
            );
            let h = if d > 0. { 1.334 } else { 0.862 };
            edge(
                s,
                guard,
                &[(0., 0., 0.112), (h * 0.685, 0., 0.084), (h, 0., 0.009)],
                0.048,
                AZURE,
                BLADE,
            );
        }
        _ => {}
    }
}
