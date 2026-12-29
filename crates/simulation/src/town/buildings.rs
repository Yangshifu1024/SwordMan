use super::*;
pub(crate) fn lamp(s: &mut Stonework, p: Vec3, b: f32) {
    for (h, d, r, k, c) in [
        (-0.77, 0.34, 0.042, 0.056, RED),
        (-0.44, 0.12, 0.136, 0.12, GOLD),
        (-0.35, 0.19, 0.145, 0.262, 0xda4125),
        (-0.16, 0.32, 0.264, 0.264, 0xf75425),
        (-0.018, 0.064, 0.268, 0.268, 0xffc251),
        (0.16, 0.19, 0.262, 0.145, 0xe5441b),
        (0.34, 0.09, 0.18, 0.18, GOLD),
        (0.43, 0.52, 0.025, 0.025, WOOD),
    ] {
        s.taper(p + y(h * b), p + y((h + d) * b), r * b, k * b, 8, c);
    }
}
fn post(s: &mut Stonework, p: Vec3, h: f32, thick: f32) {
    s.block(p + y(h * 0.5), vec3(thick, h, thick), RED);
    for (a, b, scale, c) in [
        (0.22, 0.44, 1.63, BASE),
        (0.47, 0.08, 1.41, GOLD),
        (h - 0.36, 0.1, 1.22, GOLD),
        (h - 0.15, 0.3, 1.65, WOOD),
    ] {
        s.block(p + y(a), vec3(thick * scale, b, thick * scale), c);
    }
}
// Each course flares outwards and curls up at the four corners.
pub(crate) fn roof(s: &mut Stonework, o: Vec3, w: f32, d: f32, rise: f32, col: u32) {
    let tiles = match col {
        RED => [0x893a2c, 0x9d422c, 0xaf4f30, 0x923728],
        GREEN => [0x195555, 0x1b6264, 0x287373, 0x205b5a],
        _ => [0x223b4a, 0x294653, 0x31535f, 0x2b4858],
    };
    let section = |u: f32, v: f32| {
        o + vec3(
            u * (w * 0.5 - d * 0.31 * (1. - v.abs())),
            rise * (1. - v.abs()).powi(2) + u.powi(6) * (0.21 + 0.39 * v.abs()),
            v * d * 0.5,
        )
    };
    let n = (w * 2.35).round() as i32;
    for i in 0..n {
        let a = 2. * i as f32 / n as f32 - 1.;
        let b = a + 2. / n as f32;
        for j in -4..4 {
            let v = j as f32 / 4.;
            let q = v + 0.25;
            let c = tiles[((i * 3 + j + 4) % 4) as usize];
            s.quad(
                [section(a, v), section(a, q), section(b, q), section(b, v)],
                1.,
                c,
            );
            if i % 3 == 0 {
                s.quad(
                    [
                        section(a, v) + y(0.022),
                        section(a, q) + y(0.022),
                        section(a + 0.012, q) + y(0.022),
                        section(a + 0.012, v) + y(0.022),
                    ],
                    1.,
                    DARK,
                );
            }
        }
        for side in [-1., 1.] {
            let p = section(a, side);
            let q = section(b, side);
            for (offset, h, tint) in [(0., 0.075, GOLD), (0.075, 0.185, DARK)] {
                s.quad(
                    [p - y(offset), q - y(offset), q - y(h), p - y(h)],
                    -side,
                    tint,
                );
            }
        }
        let (p, q) = (section(a, 0.), section(b, 0.));
        for side in [1., -1.] {
            let v = Vec3::Z * side * 0.116;
            s.quad(
                [
                    p + v - y(0.12),
                    q + v - y(0.12),
                    q + v + y(0.14),
                    p + v + y(0.14),
                ],
                side,
                DARK,
            );
        }
        let v = Vec3::Z * 0.117;
        s.quad([p - v, p + v, q + v, q - v].map(|p| p + y(0.14)), 1., GOLD);
    }
    for sign in [-1., 1.] {
        let center = o + at(sign * (w * 0.5 - 1.42), 0.) - y(0.16);
        for j in -4..4 {
            let a = section(sign, j as f32 / 4.);
            let b = section(sign, (j + 1) as f32 / 4.);
            s.up([center, a, b], tiles[(j + 4) as usize % 4]);
            s.quad([a, b, b - y(0.18), a - y(0.18)], sign, GOLD);
        }
        let end = section(sign, 0.);
        s.taper(
            end,
            end + y(0.49) + Vec3::X * sign * 0.28,
            0.19,
            0.049,
            5,
            GOLD,
        );
        for v in [-1., 1.] {
            let p = section(sign, v);
            s.taper(
                p - y(0.12),
                p + y(0.25) + at(sign * 0.21, v * 0.11),
                0.155,
                0.04,
                5,
                GOLD,
            );
        }
    }
}

fn board(s: &mut Stonework, p: Vec3, w: f32) {
    s.block(p, vec3(w, 0.78, 0.13), GOLD);
    s.block(p + at(0., 0.06), vec3(w - 0.11, 0.68, 0.09), DARK);
    for dx in [-0.27, 0., 0.27] {
        let a = p + vec3(w * dx, 0., 0.11);
        let v = Vec3::X * 0.15;
        s.quad([a - v, a - y(0.23), a + v, a + y(0.23)], 1., GOLD);
    }
}
impl Town {
    pub(super) fn house(&mut self, x: f32, z: f32, w: f32, d: f32, col: u32, levels: usize) {
        self.house_with_height(x, z, w, d, col, levels, 9., false);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn house_with_height(
        &mut self,
        x: f32,
        z: f32,
        w: f32,
        d: f32,
        col: u32,
        levels: usize,
        solid_h: f32,
        boatman_roof: bool,
    ) {
        let mut s = Stonework::default();
        let tall = levels > 1;
        let h = if tall { 3.55 } else { 3.13 };
        let front = d * 0.5;
        self.solid(at(x, z), w, solid_h, d);
        for i in 0..levels {
            let base = y(i as f32 * (h + 0.57));
            let width = w - i as f32 * 1.3;
            let depth = d - i as f32 * 0.77;
            let edge = depth * 0.5;
            s.block(base + y(h * 0.5), vec3(width, h, depth), 0xe5c58d);
            for (b, thick, tint) in [
                (0.22, 0.44, BASE),
                (0.55, 0.17, WOOD),
                (h - 0.63, 0.16, WOOD),
                (h - 0.15, 0.39, WOOD),
                (h - 0.36, 0.065, GOLD),
            ] {
                s.block(base + y(b), vec3(width + 0.18, thick, depth + 0.17), tint);
            }
            for side in [-1., 1.] {
                for v in [-1., 1.] {
                    post(
                        &mut s,
                        base + at(side * (width * 0.5 - 0.06), v * edge),
                        h,
                        0.26,
                    );
                }
                let p = base + at(side * (width * 0.5 + 0.045), 0.);
                s.block(p + y(1.64), vec3(0.12, 1.39, depth * 0.68), WOOD);
                s.block(p + y(1.65), vec3(0.15, 1.13, depth * 0.65), 0xf9bf66);
                for j in -4..=4 {
                    s.block(
                        p + vec3(0., 1.64, j as f32 * depth * 0.074),
                        vec3(0.19, 1.21, 0.08),
                        WOOD,
                    );
                }
                for j in [-1., 1.] {
                    s.block(p + y(1.64 + j * 0.32), vec3(0.19, 0.07, depth * 0.66), WOOD);
                }
                let window = base + vec3(width * 0.31 * side, 1.55, edge + 0.05);
                let ww = width * 0.259;
                s.block(window, vec3(ww + 0.22, 1.62, 0.2), WOOD);
                s.block(window + at(0., 0.105), vec3(ww, 1.4, 0.04), 0xffcc7a);
                for j in -2..=2 {
                    s.block(
                        window + at(ww * j as f32 * 0.18, 0.15),
                        vec3(0.073, 1.44, 0.077),
                        WOOD,
                    );
                }
                for a in [-0.42, 0.42] {
                    s.block(window + vec3(0., a, 0.15), vec3(ww, 0.066, 0.08), WOOD);
                }
                let door = base + vec3(side * 0.53, 1.27, edge + 0.108);
                s.block(door, vec3(1.045, 2.28, 0.13), WOOD);
                s.block(door + at(0., 0.071), vec3(0.83, 1.99, 0.05), 0x904738);
                s.block(door + at(-side * 0.36, 0.16), vec3(0.076, 0.31, 0.08), GOLD);
                post(&mut s, base + at(side * 1.23, edge + 0.23), h, 0.2);
            }
            if tall && i == 0 {
                for j in -2..=2 {
                    lamp(&mut s, vec3(j as f32 * w * 0.2, h - 0.71, front + 1.), 1.02);
                }
            } else {
                for d in [-1., 1.] {
                    lamp(
                        &mut s,
                        base + vec3(d * (width * 0.5 - 0.45), h - 0.73, edge + 0.56),
                        0.87,
                    );
                }
            }
            if i > 0 {
                for top in [0.62, 1.12] {
                    s.block(
                        base + vec3(0., top, edge + 0.87),
                        vec3(width + 0.38, 0.11, 0.11),
                        RED,
                    );
                }
                for j in -7..=7 {
                    s.block(
                        base + vec3(width * j as f32 / 14., 0.82, edge + 0.87),
                        vec3(0.085, 0.83, 0.085),
                        WOOD,
                    );
                }
            }
            board(&mut s, base + vec3(0., h - 0.4, edge + 0.41), 2.14);
            let rise = if i + 1 == levels { depth * 0.275 } else { 1.1 };
            roof(
                &mut s,
                base + y(h + 0.18),
                width + 2.2,
                depth + 2.26,
                rise,
                col,
            );
        }
        for i in 0..2 {
            s.block(
                vec3(0., 0.036 + i as f32 * 0.068, front + 0.54 - i as f32 * 0.33),
                vec3(2.7, 0.07, 0.77),
                STONE,
            );
        }
        if boatman_roof {
            // 南墙西侧挂渔网，瓦檐南侧搁置油布包（对应「槐荫归舟」屋顶藏物线索）
            let net_x = -w * 0.28;
            let net_z = front + 0.14;
            for i in 0..5 {
                let dx = net_x + (i as f32 - 2.) * 0.34;
                s.block(vec3(dx, 1.55, net_z), vec3(0.045, 1.5, 0.04), 0xc7ab73);
            }
            for j in 0..5 {
                let dy = 0.88 + j as f32 * 0.33;
                s.block(vec3(net_x, dy, net_z), vec3(1.48, 0.045, 0.04), 0x8f7247);
            }
            // 南侧瓦檐上的赭黄油布包裹与绑绳
            let pkg = vec3(1.1, h + 0.52, front * 0.62);
            s.block(pkg, vec3(0.76, 0.3, 0.58), 0xc99642);
            s.block(pkg + y(0.01), vec3(0.12, 0.32, 0.6), 0x703930);
            s.block(pkg + y(0.01), vec3(0.78, 0.32, 0.1), 0x703930);
        }
        self.piece(
            s,
            at(x, z),
            0.,
            vec3(w + 2.2, (h + 0.57) * levels as f32 + 1.16, d + 2.3),
        );
    }

    pub(super) fn gatehouse(&mut self, p: Vec3, turn: f32) {
        let mut s = Stonework::default();
        let half = 3.32;
        for d in [-1., 1.] {
            for f in [-1., 1.] {
                post(&mut s, at(half * d, 1.55 * f), 4.12, 0.46);
                lamp(&mut s, vec3((half + 0.51) * d, 2.44, 2.08 * f), 1.43);
            }
            s.block(
                vec3(0., 3.52, d * 1.55),
                vec3(2. * half + 1.44, 0.51, 0.54),
                RED,
            );
            s.block(
                vec3(0., 3.27, d * 1.55),
                vec3(2. * half + 1.44, 0.08, 0.56),
                GOLD,
            );
        }

        for d in [-1., 1.] {
            s.block(at(d * 1.54, 0.) + y(1.6), vec3(3.02, 3.2, 0.34), WOOD);
            for j in -2..=2 {
                let x = d * 1.54 + j as f32 * 0.54;
                s.block(vec3(x, 1.6, 0.), vec3(0.49, 3.18, 0.38), RED);
                for h in [0.55, 1.36, 2.39] {
                    s.block(vec3(x, h, 0.), vec3(0.125, 0.125, 0.47), GOLD);
                }
            }
        }
        board(&mut s, vec3(0., 3.52, 1.88), 2.65);
        s.block(vec3(0., 1.02, 0.), vec3(6.3, 0.31, 0.62), WOOD);
        roof(&mut s, y(4.11), half * 2. + 3.2, 5.4, 1.34, TILE);
        self.piece(s, p, turn, vec3(9.6, 5.67, 5.4));
    }
    pub(super) fn walls(&mut self) {
        for (p, a, b) in [
            (at(4., -56.), 160., 1.6),
            (at(4., 62.), 160., 1.6),
            (at(-76., 3.), 1.6, 120.),
            (at(84., 3.), 1.6, 120.),
        ] {
            self.solid(p, a, 24., b);
            let axis = if a > b { Vec3::X } else { Vec3::Z };
            let n = if a > b { 40 } else { 30 };
            for j in 0..n {
                let mid = p + axis * ((j as f32 + 0.5 - n as f32 * 0.5) * 4.);
                if (a > b && (mid.x.abs() < 4. || ((mid.x - 28.).abs() < 6. && p.z < 0.)))
                    || (a < b && (mid.z.abs() < 4. || (p.x > 0. && (mid.z - 49.).abs() < 6.)))
                {
                    continue;
                }
                let mut s = Stonework::default();
                for (h, thick, w, c) in [
                    (0.31, 0.62, 1.6, BASE),
                    (1.8, 2.49, 1.4, 0xbfad83),
                    (3., 0.29, 1.75, TILE),
                    (3.21, 0.145, 1.81, DARK),
                ] {
                    s.block(y(h), vec3(4., thick, w), c);
                }
                for x in [-1., 1.] {
                    s.block(vec3(x, 3.5, 0.), vec3(1.11, 0.49, 1.05), STONE);
                }
                self.piece(
                    s,
                    mid,
                    if a > b { 0. } else { FRAC_PI_2 },
                    vec3(4., 4., 1.8),
                );
            }
        }
        self.landmark(Model::Tower, at(0., -56.));
        for (p, a) in [
            (at(0., 62.), 0.),
            (at(-76., 0.), FRAC_PI_2),
            (at(84., 0.), -FRAC_PI_2),
            (at(28., -56.), 0.),
            (at(84., 49.), FRAC_PI_2),
        ] {
            self.gatehouse(p, a);
        }
        for x in [-74., 82.] {
            for z in [-54., 60.] {
                self.house(x, z, 6., 6., TILE, 2);
            }
        }
    }
}
