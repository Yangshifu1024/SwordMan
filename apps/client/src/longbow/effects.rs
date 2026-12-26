//! Local ornament is attached to moving joints, never used as a hit volume.
use super::{
    livery::{arc, star, vane},
    *,
};
const ICE: u32 = 0x60f8ed;
const PALE: u32 = 0xfaf5ca;

pub(super) fn flourish(s: &mut Stonework, h: &Hero, p: &Progress, grip: Vec3, forward: Vec3) {
    let combat = h.display_combat();
    let Some(bow) = combat.bow else {
        return;
    };
    let Some(d) = bow.draw else { return };
    let age = d.age(combat.tick);
    let flash = (combat.tick - bow.last_shot as f64).max(0.) as f32;
    let up = vec3(-forward.y, forward.x, 0.);
    let side = Vec3::Z;
    let peak = p.level == 200;
    let last_form = d.tier == 6;
    let colors = if peak { [GOLD, PALE] } else { [TEAL, ICE] };
    match d.kind.slot() {
        0 if last_form && d.fired && flash < 7. => {
            // One, two, then three white fletches fan away from the riser.
            let t = flash / 7.;
            for j in 0..=d.segment {
                let angle = f32::from(j) - f32::from(d.segment) * 0.5;
                for sign in [-1., 1.] {
                    let base = grip + forward * (0.09 + 0.57 * t) + side * angle * 0.14;
                    let end =
                        base + up * sign * (0.21 + t * 0.25) + side * sign * (0.16 + t * 0.18)
                            - forward * (0.19 + 0.06 * angle);
                    vane(
                        s,
                        base,
                        end,
                        forward * (0.048 * (1. - t)),
                        WHITE,
                        if j == 2 { GOLD } else { ICE },
                    );
                }
            }
        }
        1 if !d.fired || (d.full && flash < 9.) => {
            // Build two incomplete arcs around the shot axis, then propel
            // them forward. Keep the lower edge above ground telegraphs.
            let t = if d.fired { flash / 9. } else { 0. };
            let q = if d.fired { 1. } else { d.charge(age) };
            let c = grip + forward * (0.39 + t * 0.92);
            let span = if peak {
                0.62 + q * 0.43
            } else {
                0.44 + q * 0.24
            };
            for sign in [-1., 1.] {
                let rail = side * sign;
                let range = 0.14 + 1.08 * q;
                arc(
                    s,
                    c,
                    rail * span,
                    up * (span * 0.78),
                    [-range, range],
                    (0.018 + 0.034 * q) * (1. - t),
                    if d.full { colors } else { [TEAL, ICE] },
                );
                if d.full {
                    let point = c + rail * span;
                    star(s, point, rail * 0.12, up * 0.21, WHITE);
                    if last_form {
                        for i in 0..3 {
                            let j = i as f32;
                            let a = point + up * (0.17 * j);
                            vane(
                                s,
                                a,
                                a + rail * (0.34 - j * 0.083) + up * (0.085 + j * 0.14)
                                    - forward * (0.22 + t * 0.21),
                                up * 0.057,
                                colors[0],
                                WHITE,
                            );
                        }
                    }
                }
                if peak && q > 0.25 {
                    arc(
                        s,
                        c - forward * 0.22,
                        rail * (span * 1.14),
                        up * (span * 0.84),
                        [-range * 0.68, range * 0.73],
                        0.016 * (1. - t),
                        [ICE, WHITE],
                    );
                }
            }
        }
        2 if last_form && (3. ..=16.).contains(&age) => {
            // Swallow-tail streamers turn outwards on the recoil.
            let t = (age - 3.) / 14.;
            let spread = (t * std::f32::consts::PI).sin();
            let back = grip - forward * 0.59;
            for sign in [-1., 1.] {
                let rail = side * sign;
                for j in 0..if peak { 4 } else { 2 } {
                    let j = j as f32;
                    let base = back + rail * (0.21 + j * 0.08);
                    let tip = base
                        + rail * ((0.38 + spread * 0.59) * (1. - j * 0.105))
                        + forward * (0.24 + t * 0.88 - j * 0.17)
                        + up * (0.52 - j * 0.17);
                    vane(
                        s,
                        base,
                        tip,
                        up * (0.018 + 0.05 * spread),
                        if j == 0. { WHITE } else { ICE },
                        colors[0],
                    );
                }
            }
        }
        _ => {}
    }
}

pub(super) fn flight(
    s: &mut Stonework,
    tip: Vec3,
    d: Vec3,
    full: bool,
    gear: Option<&Progress>,
    fine: bool,
) {
    let g = gear.map_or(0, Progress::glow);
    let peak = gear.is_some_and(|p| p.level == 200);
    let color = if full { ICE } else { WHITE };
    shaft(s, tip, d, color);
    let side = d.cross(Vec3::Y).normalize_or(Vec3::Z);
    let up = side.cross(d).normalize_or(Vec3::Y);
    let tail = tip - d * 0.84;
    let light = match g {
        17.. => GOLD,
        13.. => 0xbb91ff,
        _ => WHITE,
    };
    if g >= 12 || peak {
        limb(
            s,
            tail,
            tail - d * (if full { 1.04 } else { 0.54 }),
            0.023,
            0.003,
            light,
        );
    }
    if !fine {
        return;
    }
    for sign in [-1., 1.] {
        let wing = side * sign;
        if g >= 15 {
            let end = tail - d * 0.55 + wing * if g >= 19 { 0.014 } else { 0.117 };
            limb(s, tail + wing * 0.092, end, 0.015, 0.003, light);
        }
        if peak && full {
            vane(
                s,
                tip - d * 0.10,
                tip - d * 0.56 + wing * 0.29,
                up * 0.076,
                GOLD,
                WHITE,
            );
            arc(
                s,
                tip - d * 0.30,
                wing * 0.278,
                up * 0.29,
                [-1.1, 1.1],
                0.031,
                [ICE, WHITE],
            );
        }
    }
}
