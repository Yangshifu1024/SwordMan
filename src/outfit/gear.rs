//! Rigid additions in the original joint frames. The blue coat, scarf and
//! lacquered grip remain visible at every stage.
use super::*;

// Themes from the ten twenty-level bands. Each band has four silhouettes.
// Dark base, primary shell, edging. Keep the scarf and teal coat uncovered.
const THEMES: [(u32, u32, u32); 10] = [
    (0x1d1d36, 0x0d5263, 0x6befe1),
    (0x382035, 0x864936, 0xf4bd68),
    (0x352535, 0xa35f2f, 0xffce64),
    (INK, 0x364067, 0x74deeb),
    (0x0f1328, 0x25253d, GOLD),
    (INK, 0x13758c, GOLD),
    (0x0d2541, 0x087976, 0x9effcd),
    (INK, 0x385276, 0xffbd51),
    (0x0d354a, 0x0c8a87, 0xffce54),
    (INK, 0x13758c, 0xffde6b),
];

// A raised, four-sided boss. Two opposed pairs of triangles meet at a
// sharp highlight even in low quality, with no extra lighting pass.
fn boss(m: &mut Stonework, p: Vec3, u: Vec3, v: Vec3, relief: Vec3, tint: u32) {
    let sign = u.cross(v).dot(relief);
    let tip = p + relief;
    m.quad([p + u, p + v, tip, p - v], sign, tint);
    m.quad([p - u, p - v, tip, p + v], sign, tint);
    m.quad([p + u, p + v, p - u, p - v], -sign, tint);
}

// Each row of scales has an outward crease and a tucked lower edge. The
// narrow trim can be read from behind, even when the front is in shadow.
fn scales(m: &mut Stonework, p: Vec3, r: Vec2, half_height: f32, shell: u32, rim: u32) {
    let section = |a: f32| polar(a) * vec3(r.x, 0., r.y);
    for i in 0..8 {
        let a = i as f32 * TAU / 8.;
        let n = section(a);
        let l = section(a - 0.36);
        let r = section(a + 0.36);
        let h = Vec3::Y * half_height;
        let top = p + n * 0.984 + h;
        let left = p + l + h * 0.79;
        let right = p + r + h * 0.79;
        let notch = p + n * 1.086 - h;
        let lo = p + l * 1.065 - h * 0.39;
        let hi = p + r * 1.065 - h * 0.39;
        m.quad([lo, left, top, notch], 1., shell);
        m.quad([notch, top, right, hi], 1., shell);
        let lip = Vec3::Y * 0.011 - n * 0.02;
        m.quad([lo - lip, lo, notch, notch - lip], 1., rim);
        m.quad([notch - lip, notch, hi, hi - lip], 1., rim);
    }
}

pub(super) fn gear(slot: Slot, step: u16, tassel: bool) -> Mesh {
    use Slot::*;
    let mut m = Stonework::default();
    let t = f32::from(step) / 40.;
    let phase = step.saturating_sub(1) % 4;
    let (base, shell, rim) = THEMES[usize::from(step.saturating_sub(1) / 4)];
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    match slot {
        Hat => {
            let r = Vec2::splat(0.09 + 0.04 * t);
            band(&mut m, y * 0.237, r, 0.022, 0.9, rim);
            if step >= 9 {
                band(&mut m, y * 0.253, r * 0.85, 0.034, 0.52, shell);
            }
            // Short filigree ribs follow the same 14 facets as the base hat.
            // Progress from a single brass clasp to a scalloped jade sunburst.
            let span: i32 = match step {
                1..=4 => 0,
                5..=12 => 1,
                13..=20 => 2,
                21..=28 => 3,
                29..=36 => 5,
                _ => 7,
            };
            for i in -span..=span {
                if i == 7 {
                    continue;
                }
                let d = polar(i as f32 * TAU / 14.);
                let center = d * 0.34 + y * 0.082;
                let along = (d - y * 0.50) * (0.071 + 0.043 * t + 0.005 * f32::from(phase));
                let across = d.cross(y) * (0.032 + 0.028 * t);
                let n = y + d * 0.5;
                if i % 2 == 0 {
                    boss(
                        &mut m,
                        center,
                        along,
                        across,
                        n * 0.023,
                        if i == 0 { rim } else { shell },
                    );
                    if step >= 17 {
                        boss(
                            &mut m,
                            center + n * 0.015,
                            along * 0.57,
                            across * 0.51,
                            n * 0.017,
                            if i == 0 { JADE } else { rim },
                        );
                    }
                } else {
                    boss(
                        &mut m,
                        center - along * 0.19,
                        along * 0.77,
                        across * 0.33,
                        n * 0.013,
                        rim,
                    );
                }
            }
            if step >= 21 {
                m.taper(y * 0.068, y * 0.079, 0.399, 0.377, 14, rim);
                m.taper(y * 0.079, y * 0.091, 0.38, 0.354, 14, base);
            }
        }
        Arm(side) => {
            let side = f32::from(side);
            let p = z * side * (0.014 + t * 0.035);
            let r = Vec2::new(0.164 + 0.052 * t, 0.167 + 0.05 * t);
            if step >= 5 {
                band(&mut m, p + y * 0.027, r, 0.142, 0.69, shell);
            }
            // Different piping on the upper surface is visible even through
            // the first four light-armour changes from the overhead camera.
            for i in 0..=phase {
                let at = p - x * (0.087 - 0.058 * f32::from(i));
                let top = y * (0.102 - 0.002 * f32::from(i % 3));
                let reach = z * side * (0.071 + t * 0.04);
                gem(
                    &mut m,
                    at + top,
                    x * 0.026,
                    reach,
                    if i == 0 { rim } else { shell },
                );
            }
            let count = 1 + step / 13;
            for i in 0..count {
                let offset = p - y * (0.119 + 0.038 * f32::from(i));
                let size = r * (1. - f32::from(i) * 0.055);
                band(&mut m, offset + y * 0.043, size, 0.083, 0.94, base);
                if step < 9 {
                    band(&mut m, offset, size * 1.014, 0.022, 0.98, rim);
                } else {
                    scales(
                        &mut m,
                        offset + y * 0.015,
                        size,
                        0.037,
                        if i % 2 == 0 { shell } else { base },
                        if i + 1 == count { rim } else { shell },
                    );
                }
            }
            let badge = p + z * side * r.y * 0.947 - y * 0.039;
            gem(
                &mut m,
                badge,
                x * (0.048 + t * 0.04),
                y * (0.058 + t * 0.04),
                rim,
            );
            boss(
                &mut m,
                badge + z * side * 0.012,
                x * (0.029 + 0.022 * t),
                y * (0.033 + 0.029 * t),
                z * side * 0.027,
                JADE,
            );
            if step >= 21 {
                // Swept crest, under the scarf and clear of the elbows.
                for i in 0..=phase {
                    let q = p + z * side * (0.136 + t * 0.043) - y * 0.045 * f32::from(i);
                    let end = q - x * (0.12 + 0.158 * t)
                        + y * (0.137 - 0.013 * f32::from(i))
                        + z * side * (0.082 + 0.038 * t);
                    plate(
                        &mut m,
                        [q + x * 0.04, end, end - y * 0.041 + x * 0.1, q - y * 0.054],
                        z * 0.025,
                        if i == 0 { rim } else { shell },
                    );
                }
            }
        }
        Wrist | Shin if step >= if slot == Shin { 9 } else { 5 } => {
            let shin = slot == Shin;
            let r = Vec2::splat((if shin { 0.119 } else { 0.099 }) + t * 0.021);
            let h = 0.066 + t * 0.079;
            let p = -y * 0.201;
            band(&mut m, p, r * 0.91, h * 2., 1.15, base);
            band(&mut m, p + y * 0.021, r, h * 1.48, 1.07, shell);
            for s in [-1., 1.] {
                band(&mut m, p + y * h * s, r * (1. + 0.08 * s), 0.022, 1., rim);
            }
            if step >= 13 {
                scales(&mut m, p + y * h * 0.45, r * 1.01, h * 0.42, base, rim);
            }
            for i in 0..if shin { 4 } else { 2 } {
                let n = polar(i as f32 * if shin { TAU / 4. } else { TAU / 2. });
                let at = p + n * r.x;
                boss(&mut m, at, y * h * 0.91, n.cross(y) * 0.051, n * 0.031, rim);
                if step >= 17 {
                    boss(
                        &mut m,
                        at + n * 0.019,
                        y * h * 0.57,
                        n.cross(y) * 0.033,
                        n * 0.026,
                        if step >= 25 { JADE } else { base },
                    );
                }
            }
        }
        Chest if step >= 5 => {
            let rows = 1 + step / 12;
            for i in 0..rows {
                let h = 0.398 - 0.064 * f32::from(i);
                let size = vec2(0.22, 0.257) * (1. + t * 0.1 - f32::from(i) * 0.044);
                band(
                    &mut m,
                    y * h,
                    size,
                    0.079,
                    0.96,
                    if i % 2 == 0 { base } else { shell },
                );
                if step < 13 {
                    band(&mut m, y * (h - 0.036), size * 1.01, 0.012, 1., rim);
                } else {
                    scales(
                        &mut m,
                        y * h,
                        size * 1.003,
                        0.045,
                        if i == 0 || i == 2 { shell } else { base },
                        if i == 0 || i + 1 == rows {
                            rim
                        } else {
                            0x43646a
                        },
                    );
                }
            }
            // Split breastplate, plus a clasp along the centre back. The
            // plates sit below the 0.47 m lower edge of the scarf.
            if step >= 9 {
                for sign in [-1., 1.] {
                    let n = x * sign;
                    let at = n * (0.219 + t * 0.025) + y * 0.344;
                    for side in [-1., 1.] {
                        let v = z * side;
                        let corner = at + v * 0.186 - n * 0.075 + y * 0.077;
                        plate(
                            &mut m,
                            [at, corner, corner - y * 0.039, at - y * 0.042],
                            n * 0.014,
                            rim,
                        );
                    }
                    boss(
                        &mut m,
                        at + n * 0.009,
                        y * 0.092,
                        z * 0.065,
                        n * 0.034,
                        base,
                    );
                    boss(
                        &mut m,
                        at + n * 0.027,
                        y * 0.068,
                        z * 0.046,
                        n * 0.041,
                        if step < 25 { rim } else { 0x4cd9bb },
                    );
                }
            }
        }
        Waist if step >= 13 => {
            band(&mut m, -y * 0.045, vec2(0.263, 0.312), 0.153, 0.76, base);
            band(&mut m, -y * 0.119, vec2(0.268, 0.316), 0.019, 1., rim);
            for i in 0..8 {
                let d = polar(i as f32 * TAU / 8.);
                let c = vec3(d.x * 0.229, -0.069, d.z * 0.268);
                gem(
                    &mut m,
                    c,
                    d.cross(y) * 0.047,
                    (y - d * 0.46) * (0.057 + t * 0.046),
                    shell,
                );
            }
        }
        Coat if step >= 25 => {
            for depth in [0.035, -0.392] {
                let p = z * depth;
                let end = p - x * (0.41 + 0.22 * t) - y * 0.405;
                plate(
                    &mut m,
                    [p, p - x * 0.151, end, end + x * 0.29 + y * 0.109],
                    z * 0.038,
                    shell,
                );
                plate(
                    &mut m,
                    [p - x * 0.15, p - x * 0.117, end + x * 0.041, end],
                    z * 0.043,
                    rim,
                );
            }
        }
        Sword => {
            if tassel {
                gem(&mut m, -x * 0.366, x * 0.059, z * 0.061, GOLD);
                for s in [-1., 1.] {
                    gem(
                        &mut m,
                        -x * 0.469 + z * s * 0.035,
                        x * 0.106 - z * s * 0.032,
                        z * 0.037,
                        0x3c61c4,
                    );
                }
            }
            if step >= 9 {
                for s in [-1., 1.] {
                    let foot = x * 0.32 + z * s * 0.113;
                    let end = x * (0.422 + 0.18 * t) + z * s * (0.24 + 0.156 * t);
                    plate(
                        &mut m,
                        [foot, end, end - z * s * 0.108, foot + x * 0.063],
                        y * 0.066,
                        rim,
                    );
                    plate(
                        &mut m,
                        [
                            foot,
                            end - x * 0.026 - z * s * 0.042,
                            end - x * 0.032 - z * s * 0.086,
                            foot + x * 0.045,
                        ],
                        y * 0.072,
                        shell,
                    );
                    if step >= 17 {
                        // Short return wing behind each swept guard. Never
                        // extend towards the hands or over the central ruby.
                        let n = z * s;
                        let hinge = foot + x * 0.05 + n * 0.069;
                        let tip = hinge - x * 0.115 + n * (0.031 + 0.067 * t);
                        plate(
                            &mut m,
                            [
                                hinge + x * 0.082,
                                tip,
                                tip + x * 0.05 - n * 0.052,
                                hinge - n * 0.034,
                            ],
                            y * 0.059,
                            base,
                        );
                        for face in [-1., 1.] {
                            let stud = hinge + x * 0.037 + y * face * 0.074 + n * 0.019;
                            boss(&mut m, stud, x * 0.051, n * 0.032, y * face * 0.017, rim);
                        }
                    }
                }
            }
        }
        Ornament if step >= 29 => {
            // Small opposing sword leaves move with the weapon, inside the
            // quillons' silhouette. They retain the set's non-emissive paint.
            for s in [-1., 1.] {
                let q = x * 0.707 + z * 0.211 * s;
                let direction = x * 0.154 - z * s * 0.021;
                gem(&mut m, q, direction, z * 0.032, rim);
                for face in [-1., 1.] {
                    boss(
                        &mut m,
                        q + y * face * 0.008,
                        direction * 0.85,
                        z * 0.019,
                        y * face * 0.015,
                        shell,
                    );
                }
                if step >= 33 {
                    gem(
                        &mut m,
                        q + x * 0.268,
                        x * 0.112 - z * 0.024 * s,
                        z * 0.019,
                        JADE,
                    );
                }
                if step >= 37 {
                    gem(
                        &mut m,
                        q + x * 0.454 - z * 0.019 * s,
                        x * 0.064,
                        z * 0.022,
                        rim,
                    );
                }
            }
        }
        Blade => {
            for s in [-1., 1.] {
                for i in 0..=phase {
                    let n = z * s;
                    let p = x * (0.752 + f32::from(i) * 0.133) + n * 0.048;
                    let d = x * 0.075 - n * 0.028;
                    plate(
                        &mut m,
                        [p - d, p - n * 0.018, p + d, p + n * 0.012],
                        y * 0.051,
                        rim,
                    );
                    if step >= 21 {
                        // A darker trailing facet turns the matching rows into
                        // a dragon's spine, leaving the blade's bright edge free.
                        plate(
                            &mut m,
                            [p - d * 0.54, p + n * 0.012, p + d * 0.84, p - n * 0.004],
                            y * 0.054,
                            shell,
                        );
                    }
                }
                if step >= 17 {
                    let a = x * 0.492 + z * s * 0.109;
                    let b = x * 1.29 + z * s * 0.068;
                    plate(
                        &mut m,
                        [a, b, b - x * 0.131 - z * s * 0.01, a - z * s * 0.018],
                        y * 0.05,
                        shell,
                    );
                    if step >= 29 {
                        let shoulder = x * 0.76 + z * s * 0.087;
                        let tip = x * 1.433 + z * s * 0.033;
                        plate(
                            &mut m,
                            [shoulder, tip, tip - x * 0.112, shoulder - z * s * 0.011],
                            y * 0.053,
                            rim,
                        );
                    }
                }
            }
        }
        _ => {}
    }
    m.finish()
}
