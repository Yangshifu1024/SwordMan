//! Rammed-earth courts with timber galleries and indigo cloth stretched
//! between carved beams. Each building is independently fadeable.
use super::*;

pub(super) fn build(t: &mut Town) {
    ramparts(t);
    for (x, z, w, d, stories) in [
        // Relay, inn, drill hall, smithy, gauge and caravan warehouses.
        (-10., -10.9, 10., 6.4, 2),
        (-12., 41.9, 12., 6.5, 2),
        (-44., -36., 16., 7.5, 2),
        (-46., -12., 12., 6., 1),
        (48., -40., 12., 7., 2),
        (53., -13., 16., 6.5, 1),
        (52., 32., 14., 7., 2),
    ] {
        house(t, at(x, z), w, d, stories, true);
    }
    for (i, (x, z)) in [
        (-59., -45.),
        (-57., -33.),
        (-57., -12.),
        (-33., -12.),
        (-57., 11.),
        (-44., 11.),
        (-32., 11.),
        (-55., 31.),
        (-42., 31.),
        (-31., 32.),
        (-32., 45.),
        (-53., 52.),
        (-38., 54.),
        (-13., -46.),
        (-11., -33.),
        (-12., 13.),
        (-13., 32.),
        (-12., 56.),
        (9., -43.),
        (9., -31.),
        (11., -13.),
        (9., 12.),
        (9., 34.),
        (13., 54.),
        (67., -44.),
        (66., -32.),
        (68., -13.),
        (49., 13.),
        (62., 12.),
        (67., 32.),
        (49., 52.),
        (62., 50.),
        (73., 52.),
    ]
    .into_iter()
    .enumerate()
    {
        house(
            t,
            at(x, z),
            [8.8, 7.4, 9.6][i % 3],
            6.,
            if i % 4 == 1 { 2 } else { 1 },
            false,
        );
    }
}

fn house(t: &mut Town, p: Vec3, w: f32, d: f32, stories: i32, landmark: bool) {
    let mut s = Stonework::default();
    let h = stories as f32 * 3.18 + 0.37;
    let design = (p.x * 7. + p.z * 13.).abs() as usize;
    let color = if landmark {
        LIME
    } else {
        [0xcc8b59, 0xd69d62, 0xdfab71, 0xd98d53][design % 4]
    };
    let face = d * 0.5;
    s.block(y(h * 0.5), vec3(w, h, d), color);
    for (a, b, e, c) in [
        (0.21, 0.55, 0.23, RUST),
        (0.62, 0.18, 0.16, OCHRE),
        (h - 0.43, 0.27, 0.32, TIMBER),
        (h - 0.17, 0.19, 0.56, RUST),
        (h, 0.12, 0.74, SAND),
    ] {
        s.block(y(a), vec3(w + e, b, d + e), c);
    }
    // Projecting timber joists and a sunlit, open roof terrace.
    let joists = w.floor() as i32;
    for i in 0..joists {
        let x = w * ((i as f32 + 0.5) / joists as f32 - 0.5);
        s.block(vec3(x, h - 0.33, 0.), vec3(0.21, 0.23, d + 1.1), TIMBER);
        if i % 2 == 0 {
            for side in [-1., 1.] {
                s.block(
                    vec3(x, h + 0.35, side * (face - 0.16)),
                    vec3(0.68, 0.57, 0.41),
                    OCHRE,
                );
            }
        }
    }
    for side in [-1., 1.] {
        for z in [-1., 1.] {
            let q = at(side * (w * 0.5 - 0.19), z * (face - 0.19));
            s.block(q + y(h * 0.5 + 0.17), vec3(0.59, h + 0.55, 0.59), OCHRE);
            s.block(q + y(h + 0.59), vec3(0.7, 0.18, 0.7), LIME);
            s.taper(q + y(h + 0.67), q + y(h + 1.), 0.43, 0.045, 4, INDIGO);
        }
        s.block(
            vec3(side * (w * 0.5 - 0.14), h + 0.32, 0.),
            vec3(0.36, 0.53, d),
            SAND,
        );
    }
    // Dark reveals, vertical brass studs and cut timber screens remain
    // discernible even when the gallery casts a shadow across the facade.
    for side in [-1., 1.] {
        let door = at(0.54 * side, face + 0.035);
        s.block(door + y(1.24), vec3(1.05, 2.48, 0.14), TIMBER);
        for height in [0.52, 1.19, 1.86] {
            s.block(door + y(height), vec3(1.05, 0.079, 0.22), RUST);
            for x in [-0.32, 0.32] {
                s.block(door + vec3(x, height, 0.124), Vec3::splat(0.125), BRASS);
            }
        }
        for floor in 0..stories {
            let q = vec3(side * w * 0.284, 1.78 + 3.16 * floor as f32, face + 0.08);
            s.block(q, vec3(1.45, 1.41, 0.17), TIMBER);
            s.block(q + at(0., 0.096), vec3(1.27, 1.22, 0.068), NIGHT);
            for i in -2..=2 {
                s.block(
                    q + at(i as f32 * 0.235, 0.15),
                    vec3(0.058, 1.22, 0.066),
                    SAND,
                );
            }
            s.block(
                q + y(0.055) + at(0., 0.157),
                vec3(1.38, 0.068, 0.081),
                BRASS,
            );
            s.block(q - y(0.78), vec3(1.72, 0.13, 0.64), OCHRE);
        }
    }
    if !landmark {
        // The overhead camera sees the roof on the near side of each lane.
        // Clay vents, reed mats and drying dates spare the open walking lanes.
        let roof = y(h + 0.07);
        let tint = [0xba7946, 0x986448, 0xc69257, 0xb57e4f][design % 4];
        s.block(roof, vec3(w - 0.86, 0.056, d - 0.68), tint);
        for sign in [-1., 1.] {
            let q = roof + at(sign * (w * 0.5 - 0.86), -d * 0.27);
            s.taper(q, q + y(0.79), 0.31, 0.26, 7, RUST);
            s.taper(q + y(0.79), q + y(0.91), 0.29, 0.33, 7, SAND);
            s.taper(q + y(0.91), q + y(0.93), 0.21, 0.21, 7, NIGHT);
        }
        if (p.z + p.x).abs() as i32 % 3 != 0 {
            let q = roof + at(-w * 0.18, -0.29) + y(0.062);
            for i in 0..8 {
                s.block(
                    q + at(0., i as f32 * 0.211 - 0.78),
                    vec3(2.2, 0.085, 0.204),
                    if i % 2 == 0 { OCHRE } else { SAND },
                );
            }
            for x in [-0.86, 0.86] {
                s.block(q + at(x, 0.) + y(0.065), vec3(0.069, 0.065, 1.86), TIMBER);
            }
            for j in 0..3 {
                let a = roof + at(0.73 + (j % 2) as f32 * 1.42, j as f32 * 1.21 - 1.18);
                s.taper(a, a + y(0.21), 0.48, 0.57, 8, TIMBER);
                s.taper(a + y(0.21), a + y(0.25), 0.59, 0.59, 8, SAND);
                s.crown(
                    a + y(0.26),
                    0.48,
                    if j == 0 {
                        [0x734c21, 0xb77730, 0xe69832]
                    } else {
                        [0x843325, 0xaa4025, 0xca5830]
                    },
                );
            }
        }
        if (p.x + 42.).abs() < 0.5 && (p.z - 31.).abs() < 0.5 {
            // 胡杨里平顶屋顶的浸油麻绳与木轴支架，仅作视觉锚点，不改变碰撞体积。
            let coil = roof + at(-1.8, 1.55) + y(0.03);
            s.block(coil + y(0.08), vec3(0.92, 0.12, 0.86), TIMBER);
            s.taper(coil + y(0.14), coil + y(0.28), 0.36, 0.34, 8, RUST);
            s.taper(coil + y(0.28), coil + y(0.41), 0.31, 0.27, 8, OCHRE);
            s.taper(coil + y(0.41), coil + y(0.46), 0.12, 0.12, 8, TIMBER);
            s.block(coil + at(0.32, 0.0) + y(0.27), vec3(0.18, 0.34, 0.18), SAND);
        }
    }
    if stories > 1 {
        let q = vec3(0., 3.35, face + 0.42);
        s.block(q, vec3(w + 0.52, 0.31, 1.44), TIMBER);
        for i in 0..=joists {
            let x = w * (i as f32 / joists as f32 - 0.5);
            s.block(q + vec3(x, 0.48, 0.62), vec3(0.119, 0.92, 0.11), RUST);
        }
        s.block(q + vec3(0., 0.92, 0.62), vec3(w + 0.21, 0.14, 0.139), BRASS);
    }
    if landmark {
        canopy(&mut s, vec3(0., 3.05, face + 0.75), w - 0.66, 1.88);
        for side in [-1., 1.] {
            buildings::lamp(&mut s, vec3((w * 0.5 - 1.01) * side, 2., face + 1.), 0.85);
        }
        buildings::roof(&mut s, y(h + 0.67), w + 0.85, d + 0.7, 1.12, INDIGO);
        crest(&mut s, vec3(0., h + 1.67, 0.), 0.62);
        // Recessed brass-and-lacquer sign above the entrance.
        let q = vec3(0., h - 0.85, face + 0.13);
        s.block(q, vec3(2.8, 0.8, 0.15), TIMBER);
        s.block(q + at(0., 0.085), vec3(2.68, 0.68, 0.062), BRASS);
        s.block(q + at(0., 0.127), vec3(2.52, 0.55, 0.044), NIGHT);
        for x in [-0.72, 0., 0.72] {
            let a = q + at(x, 0.16);
            let (r, v) = (Vec3::X * 0.23, y(0.21));
            s.quad([a - r, a - v, a + r, a + v], 1., LIME);
        }
    } else {
        s.block(vec3(0., 2.61, face + 0.22), vec3(2.97, 0.35, 0.64), INDIGO);
        s.block(vec3(0., 2.83, face + 0.25), vec3(3.19, 0.095, 0.82), BRASS);
        if (p.z + p.x).abs() as i32 % 3 == 0 {
            canopy(&mut s, y(h + 0.68), w * 0.64, d * 0.8);
        }
    }
    t.solid(p, w + 0.18, h, d + 0.18);
    t.piece(
        s,
        p,
        0.,
        vec3(
            w + 1.,
            h + if landmark { 2.45 } else { 1. },
            d + if landmark { 3.6 } else { 2.4 },
        ),
    );
}

// The ridge and the two hanging edges have different folds. Build both
// sides of the textile for the map camera and the view from under the eave.
pub(super) fn canopy(s: &mut Stonework, p: Vec3, w: f32, d: f32) {
    let cloth = |i: i32, z: f32| {
        let u = i as f32 / 12.;
        p + vec3(
            w * (u - 0.5),
            0.36 * (1. - z.abs()) - 0.23 * (PI * u).sin() + if i % 2 == 0 { 0.051 } else { 0. },
            z * d * 0.5,
        )
    };
    for i in 0..12 {
        let tint = if i == 1 || i == 10 {
            BRASS
        } else {
            [INDIGO, BLUE, NIGHT, BLUE][i as usize % 4]
        };
        for (a, b) in [(-1., -0.5), (-0.5, 0.), (0., 0.5), (0.5, 1.)] {
            for face in [-1., 1.] {
                s.quad(
                    [cloth(i, a), cloth(i, b), cloth(i + 1, b), cloth(i + 1, a)],
                    face,
                    tint,
                );
            }
        }
        for side in [-1., 1.] {
            let a = cloth(i, side);
            let b = cloth(i + 1, side);
            let (c, e) = (a - y(0.24), b - y(0.24));
            s.quad([a, b, e, c], -side, tint);
            s.quad([c, e, e - y(0.057), c - y(0.057)], -side, LIME);
            if i % 3 == 0 {
                s.taper(c - y(0.21), c, 0.041, 0.015, 5, BRASS);
            }
        }
    }
}

fn crest(s: &mut Stonework, p: Vec3, r: f32) {
    let normal = Vec3::Z;
    s.taper(p - y(r * 1.65), p, 0.065, 0.065, 6, TIMBER);
    for side in [-1., 1.] {
        let disc = p + normal * 0.09 * side;
        for i in 0..16 {
            let a = polar(i as f32 * TAU / 16.).xzy() * r;
            let b = polar((i + 1) as f32 * TAU / 16.).xzy() * r;
            s.quad(
                [
                    disc,
                    disc + a * 0.72,
                    disc + a * 0.36 + b * 0.36 + normal * 0.054 * side,
                    disc + b * 0.72,
                ],
                side,
                if i % 2 == 0 { BRASS } else { SAND },
            );
            if i % 2 == 0 {
                s.quad(
                    [
                        disc + a * 0.42,
                        disc + a * 0.68,
                        disc + (a + b) * 0.55,
                        disc + b * 0.68,
                    ],
                    side,
                    LIME,
                );
            }
        }
    }
}

fn ramparts(t: &mut Town) {
    for (p, turn, axis, n, gap) in [
        (at(4., -56.), 0., Vec3::X, 40, 0.),
        (at(4., 62.), 0., Vec3::X, 40, f32::INFINITY),
        (at(-76., 3.), FRAC_PI_2, Vec3::Z, 30, 0.),
        (at(84., 3.), -FRAC_PI_2, Vec3::Z, 30, 0.),
    ] {
        let dims = if turn == 0. {
            vec2(160., 1.6)
        } else {
            vec2(1.6, 120.)
        };
        t.solid(p, dims.x, 24., dims.y);
        for i in 0..n {
            let q = p + axis * ((i as f32 + 0.5 - n as f32 * 0.5) * 4.);
            let u = q.dot(axis);
            if (u - gap).abs() < 6. {
                continue;
            }
            let mut s = Stonework::default();
            for (height, h, w, c) in [
                (0.51, 1.18, 2., RUST),
                (2.04, 2.05, 1.67, OCHRE),
                (2.94, 0.18, 1.81, SAND),
                (3.38, 0.65, 1.77, 0xc77e45),
                (3.74, 0.11, 1.91, LIME),
            ] {
                s.block(y(height), vec3(4., h, w), c);
            }
            for x in [-1., 1.] {
                s.block(vec3(x, 4.05, 0.), vec3(1.1, 0.54, 1.26), SAND);
                s.block(vec3(x, 4.36, 0.), vec3(1.18, 0.12, 1.34), LIME);
            }
            if i % 4 == 0 {
                s.block(y(2.31), vec3(2., 4.62, 2.78), RUST);
                s.block(y(4.63), vec3(2.24, 0.27, 3.), SAND);
            }
            t.piece(s, q, turn, vec3(4., 4.8, 3.));
        }
        if gap.is_finite() {
            let q = p - axis * p.dot(axis);
            gate(t, q, turn);
        }
    }
}

fn gate(t: &mut Town, p: Vec3, turn: f32) {
    let mut s = Stonework::default();
    for side in [-1., 1.] {
        let col = at(4.74 * side, 0.);
        s.block(col + y(3.13), vec3(3.72, 6.26, 3.4), OCHRE);
        for (h, w, c) in [(0.42, 3.96, RUST), (4.56, 3.88, LIME), (5.94, 4.06, BRASS)] {
            s.block(col + y(h), vec3(w, 0.38, w - 0.3), c);
        }
        for x in [-1., 0., 1.] {
            s.block(col + vec3(x, 4.02, 1.74), vec3(0.24, 0.79, 0.14), NIGHT);
        }
        s.block(col + vec3(0., 2.51, 1.81), vec3(1.39, 3.5, 0.104), INDIGO);
        crest(&mut s, col + vec3(0., 2.65, 1.98), 0.51);
        for z in [2.9, 3.75] {
            let q = col + at(0.88 * side, z);
            s.taper(q - y(0.06), q + y(0.41), 0.45, 0.41, 7, RUST);
            s.taper(q + y(0.41), q + y(0.51), 0.43, 0.47, 7, BRASS);
            s.crown(q + y(0.58), 0.47, [0x41593a, 0x68843d, 0x90a548]);
        }
        let q = col + vec3(0.77 * side, 0., 2.51);
        s.taper(q, q + y(4.15), 0.068, 0.048, 6, TIMBER);
        s.taper(q + y(4.11), q + y(4.44), 0.16, 0.022, 5, BRASS);
        s.block(q + y(3.82), vec3(1.47, 0.09, 0.086), TIMBER);
        for j in 0..7 {
            let a = q + at(0.16 * (j as f32 - 3.), 0.);
            let top = a + y(3.8);
            let bottom = a + y(1.85 + 0.28 * (j as f32 - 3.).abs()) + at(0.18, 0.23);
            let d = Vec3::X * 0.081;
            for face in [-1., 1.] {
                s.quad(
                    [bottom - d, bottom + d, top + d, top - d],
                    face,
                    match j {
                        0 | 6 => BRASS,
                        1 | 5 => RUST,
                        _ => 0xb53f28,
                    },
                );
            }
            if j % 2 == 1 {
                s.taper(bottom - y(0.17), bottom, 0.047, 0.02, 5, BRASS);
            }
        }
        buildings::lamp(&mut s, col + vec3(-1.42 * side, 3.7, 2.05), 1.3);
        let door = at(side * 1.46, 0.);
        s.block(door + y(2.21), vec3(2.89, 4.42, 1.), TIMBER);
        for h in [0.73, 1.97, 3.27] {
            s.block(door + y(h), vec3(2.92, 0.18, 1.16), RUST);
            for x in [-1., 0., 1.] {
                s.block(door + vec3(x, h, 0.61), Vec3::splat(0.18), BRASS);
            }
        }
    }
    s.block(y(5.13), vec3(6.1, 1.86, 2.58), RUST);
    buildings::roof(&mut s, y(6.34), 14.44, 5.71, 1.45, INDIGO);
    crest(&mut s, y(7.87), 0.87);
    t.piece(s, p, turn, vec3(14.5, 8.9, 5.9));
}
