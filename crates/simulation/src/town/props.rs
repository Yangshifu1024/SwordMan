use super::buildings::lamp;
use super::*;

pub(super) fn fish(s: &mut Stonework, o: Vec3, k: f32) {
    let sections = [
        (-1.48, 0.12, 0.06),
        (-1.2, 0.48, 0.17),
        (-0.66, 0.58, 0.14),
        (0.08, 0.41, 0.06),
        (0.88, 0.15, 0.02),
        (1.49, 0.62, 0.24),
    ];
    for (j, pair) in sections.windows(2).enumerate() {
        let point = |(z, r, h), i| {
            let a = i as f32 * TAU / 8.;
            o + vec3(a.cos() * r, h + a.sin() * r * 0.79, z) * k
        };
        for i in 0..8 {
            let shade = if i < 4 {
                [0xffcf53, 0xf7b234, 0xffcf53, 0xe89521, 0xffcd46][j]
            } else {
                0xb56b1b
            };
            s.quad(
                [
                    point(pair[0], i),
                    point(pair[0], i + 1),
                    point(pair[1], i + 1),
                    point(pair[1], i),
                ],
                1.,
                shade,
            );
        }
    }
    for d in [-1., 1.] {
        let p = o + vec3(0.31 * d, 0.44, -1.) * k;
        s.taper(p, p + y(0.089 * k), 0.098 * k, 0.081 * k, 7, DARK);
        s.up(
            [
                vec3(d * 0.35, 0.18, -0.53),
                vec3(d * 0.93, 0.14, 0.41),
                vec3(d * 0.36, 0.27, 0.15),
            ]
            .map(|a| o + a * k),
            0xfab32a,
        );
        s.up(
            [
                vec3(0., 0.04, 0.77),
                vec3(0., 0.08, 1.41),
                vec3(0.76 * d, 0.49, 1.79),
            ]
            .map(|a| o + a * k),
            GOLD,
        );
    }
}

pub(crate) fn crate_box(s: &mut Stonework, p: Vec3, a: f32) {
    s.block(p + y(a * 0.5), Vec3::splat(a), OAK);
    for i in [-0.31, 0.31] {
        s.block(
            p + vec3(a * i, a * 0.5, 0.),
            vec3(0.082, a + 0.044, a + 0.028),
            WOOD,
        );
        s.block(
            p + vec3(0., a * 0.5, a * i),
            vec3(a + 0.025, a + 0.028, 0.075),
            WOOD,
        );
    }
}
pub(super) fn lightpost(s: &mut Stonework, p: Vec3, side: f32) {
    s.block(p + y(1.69), vec3(0.19, 3.38, 0.19), WOOD);
    s.block(p + y(0.28), vec3(0.46, 0.56, 0.46), BASE);
    s.block(p + y(0.58), vec3(0.32, 0.15, 0.32), GOLD);
    s.block(p + vec3(0.31 * side, 3.27, 0.), vec3(1.42, 0.19, 0.21), RED);
    s.block(
        p + vec3(0.31 * side, 3.39, 0.),
        vec3(1.56, 0.08, 0.28),
        DARK,
    );
    lamp(s, p + vec3(0.77 * side, 2.48, 0.), 1.02);
}
impl Town {
    pub(super) fn square(&mut self) {
        let s = &mut self.ground;
        let center = -y(0.009);
        s.taper(center - y(0.09), center, 14.6, 14.6, 32, 0xb4b8a7);
        for (r, w, c) in [
            (14.6, 0.39, BASE),
            (14., 0.093, GOLD),
            (13.55, 0.09, STONE),
            (10.2, 0.11, STONE),
            (7.2, 0.19, GREEN),
            (6.77, 0.089, GOLD),
            (5.4, 0.25, BASE),
            (4.9, 0.048, GOLD),
        ] {
            s.ring(center + y(0.004), r, w, 32, c);
        }
        for i in 0..32 {
            let a = i as f32 * TAU / 32.;
            let dir = polar(a);
            let side = polar(a + FRAC_PI_2);
            let m = dir * 6.1;
            for k in [-1., 1.] {
                s.up(
                    [dir * 5.4, m + side * k * 0.21, dir * 6.71],
                    if k > 0. { GOLD } else { 0x98703c },
                );
            }
            if i % 4 == 0 {
                let p = dir * 11.;
                s.up([p + dir * 1.29, p - side * 0.51, p - dir * 0.37], GREEN);
                s.up([p + dir * 1.29, p + side * 0.51, p - dir * 0.37], 0x5d8783);
            }
        }
        for (h, r, col) in [
            (0.15, 3.73, BASE),
            (0.27, 3.46, GOLD),
            (0.82, 3.34, DARK),
            (0.91, 3.48, GOLD),
            (1.06, 3.56, TILE),
            (1.078, 3.17, 0x19848b),
        ] {
            s.taper(y(h - 0.16), y(h), r, r, 8, col);
        }
        for r in [2.08, 2.18, 2.75] {
            s.ring(y(1.093), r, 0.041, 32, 0x8edbba);
        }
        fish(s, y(1.36), 1.26);
        self.solid(Vec3::ZERO, 6.6, 1.06, 6.6);
        self.solid(Vec3::ZERO, 1.42, 1.96, 3.44);
        for d in [-1., 1.] {
            for f in [-1., 1.] {
                let p = at(9.3 * d, f * 9.3);
                lightpost(&mut self.ground, p, -d);
                self.solid(p, 0.33, 3.3, 0.33);
            }
        }
        let p = at(-10., -5.);
        self.solid(p, 3.4, 2.4, 0.66);
        let mut s = Stonework::default();
        for side in [-1., 1.] {
            s.block(at(side * 1.52, 0.) + y(1.3), vec3(0.17, 2.6, 0.17), WOOD);
        }
        s.block(y(1.65), vec3(3.12, 1.58, 0.15), OAK);
        for i in 0..4 {
            let p = vec3(-1.04 + i as f32 * 0.7, 1.67 + i as f32 * 0.04, 0.1);
            s.block(p, vec3(0.5, 0.93, 0.04), PAPER);
            s.block(p + vec3(0.12, -0.29, 0.032), vec3(0.12, 0.1, 0.04), RED);
        }
        buildings::roof(&mut s, y(2.58), 4., 1.46, 0.54, GREEN);
        self.piece(s, p, 0., vec3(4., 3.4, 1.5));
    }

    pub(super) fn wheel(&mut self) {
        let mut s = Stonework::default();
        let p = vec3(31.2, 2.48, -40.);
        let spoke = |i| {
            let a = i as f32 * TAU / 16.;
            vec3(0., a.cos(), a.sin())
        };
        for k in 0..16 {
            let (a, b) = (spoke(k), spoke(k + 1));
            let x = Vec3::X * 0.87;
            s.quad(
                [a * 2.94 - x, a * 2.94 + x, b * 2.94 + x, b * 2.94 - x],
                -1.,
                WOOD,
            );
            s.quad(
                [a * 2.75 - x, a * 2.75 + x, a * 3.23 + x, a * 3.23 - x],
                1.,
                OAK,
            );
            for side in [-1., 1.] {
                let v = x * side;
                s.quad(
                    [v + a * 2.46, v + a * 2.98, v + b * 2.98, v + b * 2.46],
                    side,
                    0xae6434,
                );
                s.quad(
                    [v + a * 2.73, v + a * 2.81, v + b * 2.81, v + b * 2.73]
                        .map(|q| q + Vec3::X * side * 0.014),
                    side,
                    GOLD,
                );
                s.quad(
                    [
                        v + a * 0.21,
                        v + a * 2.54,
                        v + a * 2.54 + b * 0.22,
                        v + a * 0.21 + b * 0.22,
                    ],
                    side,
                    OAK,
                );
            }
        }
        s.block(Vec3::ZERO, vec3(2.09, 0.56, 0.56), GOLD);
        self.moving(s, p, Motion::Wheel);
        let mut axle = Stonework::default();
        axle.block(at(1.25, 0.), vec3(6.46, 0.26, 0.27), WOOD);
        for d in [-1., 1.] {
            axle.block(vec3(d * 1.76, -1.04, 0.), vec3(0.28, 3.76, 0.32), WOOD);
            axle.block(vec3(d * 1.76, 0.12, 0.), vec3(0.5, 0.49, 0.51), GOLD);
        }
        self.pieces.push(Piece {
            mesh: axle,
            pos: p,
            turn: 1.,
            #[cfg(not(headless))]
            cover: None,
            motion: None,
        });
        for i in 0..11 {
            let a = at(33.2, -44.) + vec3(0., 1.9, i as f32 * 0.65);
            self.ground.block(a, vec3(0.91, 0.15, 0.58), OAK);
        }
        for z in [-43.77, -38.] {
            self.ground
                .block(vec3(33.2, 0.73, z), vec3(0.3, 2.68, 0.3), WOOD);
        }
        for j in 0..3 {
            let p = at(43. + j as f32 * 5.2, -31.);
            self.solid(p, 4.4, 0.91, 2.);
            let s = &mut self.ground;
            s.block(p + y(0.43), vec3(4.4, 0.86, 2.), WOOD);
            s.block(p + y(0.85), vec3(4.47, 0.12, 2.12), OAK);
            for i in -3..=3 {
                for d in [-1., 1.] {
                    let q = p + vec3(i as f32 * 0.59, 0.99, d * 0.5);
                    s.block(q, vec3(0.39, 0.16, 0.8), DARK);
                    s.block(q + y(0.09), vec3(0.13, 0.04, 0.19), GOLD);
                }
            }
        }
    }

    pub(super) fn forge(&mut self) {
        let p = at(-52., -6.72);
        self.landmark(Model::Kiln, p);
        for n in -3..=3 {
            let mut s = Stonework::default();
            s.taper(
                Vec3::ZERO,
                vec3(0.17, 1.09, 0.),
                0.34,
                0.01,
                5,
                if n % 2 == 0 { 0xffdc24 } else { 0xff8e13 },
            );
            self.moving(
                s,
                p + vec3(0.31 * n as f32, 0.89, 1.11),
                Motion::Pulse(n as f32),
            );
        }
        for i in 0..5 {
            let mut s = Stonework::default();
            s.crown(Vec3::ZERO, 1., [0x9c9f94, 0xb8b3a3, 0xf0e1bc]);
            self.moving(s, p + y(6.), Motion::Smoke(i as f32 * 0.2));
        }
        self.landmark(Model::Anvil, at(-46., -5.8));
        for z in [-6., 5.8] {
            self.landmark(Model::Rack, at(-39., z));
        }
    }
    pub(super) fn stall(&mut self, p: Vec3, n: usize) {
        self.solid(p, 4.4, 2.8, 2.55);
        let mut s = Stonework::default();
        s.block(y(0.49), vec3(4.47, 0.98, 2.54), WOOD);
        s.block(y(1.), vec3(4.59, 0.13, 2.68), OAK);
        for d in [-1., 1.] {
            for k in [-1., 1.] {
                s.block(
                    vec3(d * 2.08, 1.58, k * 0.8 - 0.4),
                    vec3(0.136, 3.16, 0.136),
                    WOOD,
                );
            }
            lamp(&mut s, vec3(d * 2.07, 2.31, 0.61), 0.61);
        }
        for j in -4..=4 {
            let c = if j % 2 == 0 {
                [GREEN, RED, 0x326181, 0xe49326][n % 4]
            } else {
                PAPER
            };
            let a = vec3(j as f32 * 0.55, 3.43, -0.61);
            for k in [-1., 1.] {
                let b = vec3(0., -0.69, 1.13 * k);
                let v = at(0.275, 0.);
                s.quad([a - v, a - v + b, a + v + b, a + v], k, c);
                s.block(a + b - y(0.17), vec3(0.55, 0.34, 0.052), c);
            }
        }
        for i in -2_i32..=2 {
            let q = vec3(i as f32 * 0.84, 1.14, 0.83);
            s.taper(q - y(0.12), q + y(0.13), 0.27, 0.39, 8, 0xdb9c55);
            let c = [0x92ab38, 0xe76522, 0x8b485d, 0xefa91c, 0x668757][(n + (i + 2) as usize) % 5];
            for j in 0..6 {
                let a = q + y(0.19) + polar(j as f32 * 1.25) * 0.22;
                s.taper(a - y(0.11), a + y(0.1), 0.12, 0.089, 5, c);
            }
            s.taper(q, q + y(0.45), 0.18, 0.09, 5, c);
        }
        self.piece(s, p, 0., vec3(5., 3.46, 3.36));
    }

    pub(super) fn boat(&mut self, x: f32, z: f32, phase: f32) {
        let mut s = Stonework::default();
        for i in -8_i32..=8 {
            let t = i as f32 / 8.;
            let w = 2.46 - 2.08 * t.powi(4);
            let h = 0.14 + 0.38 * t.powi(4);
            let p = vec3(t * 3.74, h, 0.);
            s.block(p - y(0.3), vec3(0.49, 0.58, w), WOOD);
            s.block(p, vec3(0.46, 0.08, w), OAK);
            for d in [-1., 1.] {
                s.block(
                    p + vec3(0., 0.13, w * 0.48 * d),
                    vec3(0.49, 0.22, 0.096),
                    GOLD,
                );
            }
        }
        for i in 0..10 {
            let f = |j| {
                let a = PI * j as f32 / 10.;
                vec3(-0.39, 0.38 + 1.25 * a.sin(), 1.22 * a.cos())
            };
            let (a, b) = (f(i), f(i + 1));
            let x = Vec3::X * 1.72;
            s.quad(
                [a - x, a + x, b + x, b - x],
                1.,
                if i % 2 == 0 { TILE } else { DARK },
            );
            for d in [-1.7, 0., 1.7] {
                let edge = Vec3::X * d;
                s.quad(
                    [a - edge, b - edge, b - edge - y(0.13), a - edge - y(0.13)],
                    if d > 0. { 1. } else { -1. },
                    OAK,
                );
            }
        }
        s.block(vec3(2.38, 0.98, 0.), vec3(0.084, 1.68, 0.084), WOOD);
        lamp(&mut s, vec3(2.41, 1.36, 0.), 0.74);
        self.moving(s, vec3(x, -0.42, z), Motion::Drift(phase));
    }
}
