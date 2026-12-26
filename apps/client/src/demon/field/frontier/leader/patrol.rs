use super::*;

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part) {
    if matches!(k, PackFang | FrostFang) {
        if k == FrostFang {
            super::super::north::draw(s, FrostWolf, part);
        } else {
            crate::demon::field::quadruped(s, Wolf, part);
        }
        if matches!(part, Part::Body) {
            for d in BOTH {
                let cheek = vec3(0.528, 0.251, 0.221 * d);
                if k == FrostFang {
                    // Frost plates over the shoulders, with a saw-tooth
                    // dorsal ridge that distinguishes the heavy wolf.
                    for j in 0..3 {
                        let p = vec3(0.301 - j as f32 * 0.257, 0.207, 0.16 * d);
                        shaft(s, p, p + vec3(-0.121, 0.172, 0.131 * d), 0.195, 0.13, AZURE);
                        shaft(
                            s,
                            p + Vec3::Y * 0.106,
                            p + vec3(-0.251, 0.552 - 0.07 * j as f32, 0.205 * d),
                            0.126,
                            0.01,
                            FROST,
                        );
                    }
                } else {
                    let mane = cheek + vec3(-0.216, -0.074, 0.101 * d);
                    shaft(s, cheek, mane, 0.139, 0.161, OXBLOOD);
                    shaft(
                        s,
                        mane,
                        mane + vec3(-0.403, 0.052, d * 0.109),
                        0.151,
                        0.011,
                        CARMINE,
                    );
                    let tooth = cheek + vec3(0.296, 0., -0.133 * d);
                    shaft(
                        s,
                        tooth,
                        tooth + vec3(0.042, -0.273, 0.023 * d),
                        0.065,
                        0.009,
                        IVORY,
                    );
                }
            }
        }
        return;
    }
    let (tunic, trim) = match k {
        HookArmor => (JADE, STEEL_BLUE),
        RedArmor => (OXBLOOD, CARMINE),
        NetGuard => (INDIGO, FROST),
        StoneGuard => (STEEL, JADE),
        Lieutenant => (0x53243b, BRASS),
        _ => unreachable!(),
    };
    human(s, part, tunic, trim, true);
    match part {
        Part::Body => {
            let hat = matches!(k, NetGuard | HookArmor);
            band(s, 0.98, 0.196, if hat { 0.516 } else { 0.341 }, 0.198, trim);
            band(s, 1.121, 0.117, 0.213, 0.104, INK);
            if k == NetGuard {
                // A folded creel strapped across the back opposite the net.
                let base = vec3(-0.346, 0.236, -0.063);
                let lip = vec3(-0.496, 0.791, -0.319);
                shaft(s, base, lip, 0.162, 0.246, DARK_BRASS);
                shaft(s, base.lerp(lip, 0.78), lip, 0.252, 0.264, SAND);
                for d in BOTH {
                    let top = lip + vec3(-0.116, 0.406 + 0.131 * d, -0.214 * d);
                    shaft(s, lip, top, 0.063, 0.037, STEEL_BLUE);
                    shaft(s, top, top + Vec3::Y * 0.145, 0.075, 0.009, BLADE);
                }
            } else if k == StoneGuard {
                let slab = vec3(-0.347, 0.524, 0.);
                s.block(slab, vec3(0.276, 0.982, 0.682), STEEL);
                s.block(slab + Vec3::Y * 0.356, vec3(0.292, 0.064, 0.713), FROST);
            } else if !hat {
                let pin = vec3(-0.028, 1.144, 0.);
                barb(
                    s,
                    pin,
                    pin + vec3(-0.205, 0.352, 0.),
                    pin + vec3(-0.529, 0.106, 0.),
                    0.122,
                    if k == RedArmor { SAND } else { CARMINE },
                );
            }
            for d in BOTH {
                let base = vec3(-0.091, 0.58, 0.441 * d);
                shaft(
                    s,
                    base,
                    base + vec3(-0.079, 0.277, d * 0.168),
                    0.224,
                    0.136,
                    STEEL,
                );
                if k == Lieutenant {
                    shaft(
                        s,
                        base,
                        base + vec3(-0.16, 0.535, d * 0.274),
                        0.137,
                        0.013,
                        SAND,
                    );
                }
            }
        }
        Part::Arm(d) if d > 0. => {
            let end = GRIP + Vec3::Y * 0.947;
            shaft(s, GRIP - Vec3::Y * 0.245, end, 0.049, 0.062, DARK_BRASS);
            match k {
                NetGuard => {
                    let center = end - Vec3::Y * 0.156;
                    hoop(s, center, Vec3::X, Vec3::Y, 0.424, 0.071, STEEL_BLUE);
                    for t in [-0.151, 0., 0.151] {
                        for (a, b) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::X)] {
                            shaft(
                                s,
                                center + t * a - b * 0.339,
                                center + t * a + b * 0.339,
                                0.017,
                                0.017,
                                FROST,
                            );
                        }
                    }
                }
                HookArmor => barb(
                    s,
                    end,
                    end + vec3(0.228, 0.159, 0.),
                    end + vec3(0.331, -0.157, 0.),
                    0.118,
                    BLADE,
                ),
                StoneGuard => s.block(end - Vec3::Y * 0.083, vec3(0.683, 0.367, 0.292), trim),
                _ => edge(
                    s,
                    GRIP + Vec3::Y * 0.134,
                    &[
                        (0., 0., 0.086),
                        (0.681, 0.03, 0.129),
                        (0.975, -0.109, 0.034),
                    ],
                    0.047,
                    STEEL,
                    BLADE,
                ),
            }
        }
        Part::Arm(_) => {
            let boss = GRIP - Vec3::Z * 0.104;
            shaft(s, boss, boss - Vec3::Z * 0.109, 0.321, 0.261, trim);
            shaft(
                s,
                boss - Vec3::Z * 0.079,
                boss - Vec3::Z * 0.178,
                0.151,
                0.061,
                BRASS,
            );
        }
        _ => {}
    }
}
