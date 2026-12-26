use super::*;

pub(super) fn hairpin(s: &mut Stonework, rig: &Rig, stage: u16) {
    let head = rig.neck + vec3(0.022, 0.219 - 0.03 * rig.lean, 0.);
    let skin = 0xffc7a3;
    let silver = if stage >= 10 { SILVER } else { BRASS };
    limb(s, rig.neck - Vec3::Y * 0.08, head, 0.077, 0.091, skin);
    gem(s, head, vec3(0.213, 0.236, 0.218), skin);
    gem(
        s,
        head + vec3(-0.056, 0.066, 0.),
        vec3(0.223, 0.22, 0.238),
        HAIR,
    );
    let knot = head + vec3(-0.13, 0.308, -0.024);
    limb(
        s,
        knot - Vec3::Y * 0.122,
        knot - Vec3::Y * 0.046,
        0.138,
        0.114,
        ROSE,
    );
    gem(s, knot, vec3(0.138, 0.132, 0.165), HAIR);
    // Keep the braid visible from above even when the needle crosses the face.
    for (y, c) in [(-0.075, BRASS), (-0.052, ROSE)] {
        let center = knot + Vec3::Y * y;
        limb(s, center, center + Vec3::Y * 0.02, 0.161, 0.162, c);
    }
    let spin = rig.sway + 0.2 * rig.cast;
    for side in [-1., 1.] {
        // Slant of the eyes follows the facets of the cheek and brow.
        let eye = head + vec3(0.178, -0.023, 0.094 * side);
        let lateral = vec3(-0.45, 0.08, 0.9 * side);
        limb(
            s,
            eye - lateral * 0.041,
            eye + lateral * 0.063,
            0.021,
            0.01,
            HAIR,
        );
        limb(s, eye, eye + vec3(0., -0.045, 0.), 0.022, 0.016, HAIR);
        limb(
            s,
            eye + vec3(0., 0.053, 0.) - lateral * 0.021,
            eye + Vec3::Y * 0.065 + lateral * 0.058,
            0.011,
            0.004,
            HAIR,
        );
        let gleam = eye + vec3(0.019, -0.012, 0.003);
        limb(s, gleam, gleam + Vec3::Y * 0.01, 0.006, 0.004, SILVER);
        let temple = head + vec3(0.078, 0.076, 0.188 * side);
        limb(
            s,
            temple,
            temple + vec3(0.036, -0.192, 0.013 * side),
            0.054,
            0.008,
            HAIR,
        );
        let ear = head + vec3(0.017, -0.01, 0.21 * side);
        limb(s, ear, ear - Vec3::Y * 0.074, 0.038, 0.024, skin);
        let drop = ear + vec3(-spin * 0.092, -0.149, 0.014 * side);
        limb(s, ear - Vec3::Y * 0.033, drop, 0.011, 0.006, BRASS);
        limb(
            s,
            drop + Vec3::Y * 0.047,
            drop - Vec3::Y * 0.025,
            0.025,
            0.003,
            JADE,
        );
        let fringe = head + vec3(0.129, 0.164, -0.038);
        limb(
            s,
            fringe,
            head + vec3(0.165, 0.023 + side * 0.03, 0.144 * side),
            0.076,
            0.015,
            HAIR,
        );
        let back = head + vec3(-0.212, 0.082, 0.088 * side);
        limb(s, knot - Vec3::Y * 0.064, back, 0.041, 0.073, 0x30304d);
        limb(
            s,
            back,
            back + vec3(-0.06 - 0.14 * rig.wave, -0.33, 0.036 * side + spin * 0.06),
            0.073,
            0.008,
            HAIR,
        );
    }
    let lip = head + vec3(0.174, -0.122, 0.);
    limb(
        s,
        lip - Vec3::Z * 0.024,
        lip + Vec3::Z * 0.024,
        0.01,
        0.008,
        ROSE,
    );
    let pin = knot + vec3(0.025, 0.016, 0.);
    let tip = pin + vec3(-0.025, -0.041, (318. + 2. * stage as f32) * 0.001);
    let end = pin + vec3(0.025, 0.048, -0.31);
    limb(s, tip, end, 0.006, 0.025, silver);
    limb(s, end, pin - Vec3::Z * 0.18, 0.017, 0.044, BRASS);
    petals(
        s,
        end,
        vec3(1., 1., -0.5).normalize(),
        0.074 + stage as f32 * 0.001,
        5,
        if stage >= 20 { 0xff8e9e } else { 0xb74863 },
    );
    let bead = end + vec3(-0.13 * spin, -0.177 - 0.0015 * stage as f32, 0.);
    limb(s, end, bead, 0.009, 0.008, BRASS);
    gem(s, bead, vec3(0.037, 0.043, 0.037), JADE);
    limb(
        s,
        bead,
        bead + vec3(-spin * 0.12, -0.127, 0.016),
        0.012,
        0.033,
        ROSE,
    );
}

fn skirt(s: &mut Stonework, r: &Rig, stage: u16, side: f32) {
    // Split panels with alternating folds, a contrasting lining and woven borders.
    let fly = if side > 0. { r.wave } else { r.lean };
    let swing = r.sway * side;
    let panel = |i: i32, t: f32| {
        let f = i as f32 / 7.;
        let theta = 0.18 + f * 2.81;
        let train = f * f;
        let len = 0.267 + 0.23 * train + 0.0017 * stage as f32;
        let fold = (i % 2) as f32 * 0.041;
        let front = theta.cos().max(0.);
        let radius = 0.2
            + t * (0.156
                + fold
                + fly * 0.093
                + 0.11 * swing
                + front * (0.063 + 0.063 * r.swing.abs() + 0.055 * fly));
        r.hips
            + vec3(
                (radius + 0.134 * t * train) * theta.cos()
                    - t * fly * 0.26 * (1. - front)
                    - 0.054 * t * swing,
                0.096 - len * t
                    + (0.174 * fly + 0.136 * swing) * t * t
                    + 0.031 * (i % 2) as f32 * t,
                radius * side * theta.sin(),
            )
    };
    for i in 0..7 {
        for (a, b, c) in [
            (0., 0.5, if i < 3 { BLUE } else { 0x103950 }),
            (0.5, 0.89, if i % 2 == 0 { 0x136574 } else { BLUE }),
            (0.89, 0.935, if stage < 10 { JADE } else { BRASS }),
            (0.935, 1., ROSE),
        ] {
            s.quad(
                [panel(i, a), panel(i + 1, a), panel(i + 1, b), panel(i, b)],
                side,
                c,
            );
        }
        if stage >= 20 && i % 2 == 1 {
            let a = panel(i, 0.78);
            let b = panel(i + 1, 0.78);
            let delta = vec3(0., 0., 0.014 * side);
            s.quad(
                [
                    a + delta,
                    (a + b) * 0.5 + delta + Vec3::Y * 0.093,
                    b + delta,
                    (a + b) * 0.5 + delta - Vec3::Y * 0.03,
                ],
                side,
                JADE,
            );
        }
    }
    // Stitch the opening along its actual hem, so the trim follows the moving panel.
    let trim = if stage >= 10 { BRASS } else { JADE };
    limb(s, panel(0, 0.), panel(0, 1.), 0.012, 0.01, trim);
    if stage >= 10 {
        let leaf = panel(2, 0.66) + vec3(0.018, 0., 0.022 * side);
        let outward = vec3(0.6, 0., 0.8 * side);
        petals(
            s,
            leaf,
            outward,
            if stage == 40 { 0.069 } else { 0.046 },
            5,
            if stage == 40 { FILAMENT } else { JADE },
        );
    }
    let tip = panel(6, 0.95);
    limb(
        s,
        r.hips + vec3(-0.144, 0.072, side * 0.106),
        tip,
        0.051,
        0.024,
        ROSE,
    );
    limb(s, tip, tip + vec3(-0.08, -0.06, 0.), 0.028, 0.004, BRASS);
}

fn sleeve(s: &mut Stonework, r: &Rig, stage: u16, side: f32) {
    let shoulder = r.neck - Vec3::Y * 0.052 + r.twist * Vec3::Z * (side * 0.212);
    let grip = if side > 0. {
        r.needle_grip
    } else {
        r.hoop_grip
    };
    // Two equal upper/lower lengths, with an outward/downward elbow pole.
    let chord = grip - shoulder;
    let axis = chord.normalize_or(Vec3::X);
    let pole = vec3(-0.53, -1., 0.55 * side);
    let bend = (pole - axis * pole.dot(axis)).normalize_or(Vec3::NEG_Y);
    let elbow = shoulder.lerp(grip, 0.5)
        + bend
            * (0.31f32.powi(2) - 0.25 * chord.length_squared())
                .max(0.)
                .sqrt();
    let wrist = elbow.lerp(grip, 0.79);
    limb(s, shoulder, elbow, 0.122, 0.107, PEARL);
    limb(s, shoulder.lerp(elbow, 0.53), elbow, 0.119, 0.136, BLUE);
    gem(s, elbow, Vec3::splat(0.132), BLUE);
    if stage >= 5 {
        let edge = 0.41 - f32::from(stage % 10) * 0.014;
        limb(
            s,
            shoulder.lerp(elbow, edge),
            shoulder.lerp(elbow, edge + 0.095),
            0.129,
            0.124,
            BRASS,
        );
    }
    limb(s, elbow, elbow.lerp(grip, 0.44), 0.121, 0.093, BLUE);
    limb(s, elbow.lerp(grip, 0.36), wrist, 0.106, 0.064, HAIR);
    limb(
        s,
        elbow.lerp(grip, 0.35),
        elbow.lerp(grip, 0.46),
        0.111,
        0.106,
        BRASS,
    );
    limb(
        s,
        elbow.lerp(grip, 0.68),
        wrist,
        0.082,
        0.078,
        if stage >= 15 { JADE } else { ROSE },
    );
    limb(s, wrist, grip, 0.054, 0.052, SKIN);
    if side > 0. {
        let thumb = grip + vec3(0.027, 0.01, -0.042);
        limb(s, wrist, thumb, 0.026, 0.02, SKIN);
        limb(
            s,
            grip + Vec3::Z * 0.027,
            grip + vec3(0.053, 0.024, -0.018),
            0.023,
            0.013,
            SKIN,
        );
    }
    let cap = shoulder + Vec3::Y * 0.055;
    limb(
        s,
        cap + Vec3::Y * 0.046,
        shoulder.lerp(elbow, 0.28),
        0.082,
        0.138,
        if stage >= 20 { BLUE } else { PEARL },
    );
    if stage >= 30 {
        let axis = (r.twist * vec3(0.15, 1., side)).normalize();
        petals(s, cap + axis * 0.085, axis, 0.13, 6, BRASS);
        if stage == 40 {
            petals(s, cap + axis * 0.11, axis, 0.096, 8, 0xff8394);
        }
    }
}

pub(super) fn costume(s: &mut Stonework, r: &Rig, h: &Hero, p: &Progress, tassel: bool) {
    let stage = p.look();
    for side in [-1., 1.] {
        let thigh = r.hips + Vec3::Z * (0.11 * side);
        let step = if h.running() { 0.285 * r.swing } else { 0.105 };
        let lift = if h.running() {
            (side * (h.stride_at(1.) * 4.).cos()).max(0.) * 0.213
        } else {
            0.
        };
        let mut foot = vec3(-side * (step + 0.24 * r.lean), 0.089 + lift, 0.157 * side);
        if !h.grounded {
            foot += vec3(-0.12 - 0.13 * side, 0.174 + 0.066 * side, 0.);
        }
        let knee = foot.lerp(thigh, 0.51)
            + vec3(
                0.103 + 0.46 * (foot.y - 0.089) + 0.106 * r.lean,
                0.,
                side * 0.018,
            );
        limb(s, thigh, knee, 0.132, 0.093, 0x292643);
        limb(s, knee, foot, 0.098, 0.067, HAIR);
        for t in [0.12, 0.29] {
            limb(
                s,
                knee.lerp(foot, t),
                knee.lerp(foot, t + 0.07),
                0.101 - t * 0.025,
                0.097 - t * 0.025,
                if t < 0.2 { BRASS } else { BLUE },
            );
        }
        let toe = foot + vec3(0.166, 0.007, side * 0.019);
        limb(s, foot - Vec3::X * 0.067, toe, 0.093, 0.067, HAIR);
        limb(
            s,
            toe - Vec3::X * 0.055,
            toe + Vec3::X * 0.027,
            0.074,
            0.041,
            BLUE,
        );
        skirt(s, r, stage, side);
        sleeve(s, r, stage, side);
    }
    let waist = r.hips + Vec3::Y * 0.152;
    let chest = r.neck - Vec3::Y * 0.113;
    limb(s, waist, chest, 0.159, 0.204, PEARL);
    limb(s, chest, r.neck, 0.204, 0.122, PEARL);
    for side in [1., -1.] {
        let a = r.neck + r.twist * vec3(0.063, 0.013, side * 0.119);
        let b = chest + r.twist * vec3(0.192, 0.004, side * 0.048);
        let c = waist + r.twist * vec3(0.156, 0., -side * 0.092);
        limb(s, a, b, 0.048, 0.041, BLUE);
        limb(s, b, c, 0.041, 0.029, BLUE);
        limb(
            s,
            b + Vec3::X * 0.038,
            c + Vec3::X * 0.026,
            0.009,
            0.006,
            BRASS,
        );
    }
    limb(s, r.hips, waist, 0.202, 0.18, ROSE);
    limb(s, waist - Vec3::Y * 0.025, waist, 0.192, 0.187, BRASS);
    let buckle = waist + vec3(0.178, -0.066, 0.);
    petals(
        s,
        buckle,
        Vec3::X,
        0.075,
        4,
        if stage >= 10 { JADE } else { BRASS },
    );
    // Short pentagonal brocade tab covers the front split while allowing a high knee.
    let tab = r.hips + Vec3::X * 0.213;
    let tip = tab + vec3(0.186 + 0.093 * r.lean, -0.211 + 0.112 * r.lean, 0.);
    let u = Vec3::Z * 0.083;
    s.quad(
        [tab - u, tab + u, tip + u * 0.57, tip - u * 0.57],
        1.,
        if stage >= 30 { ROSE } else { BLUE },
    );
    limb(s, tip - u * 0.58, tip + u * 0.58, 0.011, 0.011, BRASS);
    let case = r.hips + vec3(-0.21, 0.063, 0.043);
    s.block(case, vec3(0.107, 0.143, 0.26), 0x603b3c);
    for side in [-1., 1.] {
        s.block(
            case + Vec3::Z * 0.093 * side,
            vec3(0.112, 0.147, 0.019),
            BRASS,
        );
    }
    s.block(case - Vec3::X * 0.056, vec3(0.014, 0.057, 0.056), JADE);
    for n in [-1., 0., 1.] {
        let top = case + vec3(0., 0.09, n * 0.066);
        limb(
            s,
            top,
            top + vec3(-0.068, 0.102, n * 0.02),
            0.016,
            0.006,
            SILVER,
        );
    }
    if tassel {
        let a = case - Vec3::Z * 0.146;
        let b = a + vec3(-0.095 - r.sway * 0.31, -0.19, -0.083);
        limb(s, a, b, 0.013, 0.013, FILAMENT);
        limb(s, b, b + vec3(-0.12, -0.199, -0.07), 0.025, 0.061, 0xcc3146);
    }
}
