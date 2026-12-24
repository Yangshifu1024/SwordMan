//! Reinforcement is drawn in the blade frame and does not change the blade.
use super::*;

// A narrow strip just inside each bevel leaves the white cutting edge readable.
// The second, drifting layer uses blade-space coordinates, never a ground halo.
const LIGHT: [u32; 20] = [
    0xf2ffff, 0xdcf4ff, 0x78ceff, 0x348eff, 0x1bfdcf, 0x25f9a0, 0x81d9ff, 0x3296ff, 0xb05bff,
    0x972aff, 0xd531ff, 0xff183e, 0xff3621, 0xff7a19, 0xffcc2d, 0xffeb5e, 0x355cff, 0x6074ff,
    0xffe7a6, 0xfffbce,
];

pub(super) fn light(glow: u8) -> [Mesh; 2] {
    let mut edge = Stonework::default();
    let mut sparks = Stonework::default();
    let color = LIGHT[usize::from(glow - 1)];
    let width = 0.007 + f32::from(glow) * 0.0011;
    for side in [-1., 1.] {
        let z = Vec3::Z * side;
        let x = Vec3::X;
        for face in [-1., 1.] {
            let y = Vec3::Y * face;
            let a = x * 0.461 + y * 0.051 + z * 0.109;
            let b = x * 1.34 + y * 0.048 + z * 0.079;
            let w = z * width;
            edge.quad([a, b, b - w, a - w], 1., color);
            let end = x * 1.554 + y * 0.026 + z * 0.02;
            edge.quad([b, end, end - w * 0.32, b - w], 1., color);
            // On an additive material a closed crystal would brighten every
            // pixel twice. Use thin, two-sided ribbons with deliberate gaps.
            let mut leaf = |p: Vec3, d: Vec3, h: Vec3, tint| {
                sparks.quad([p - d, p + h, p + d, p - h], 1., tint);
            };
            let at = |t: f32, r: f32| x * (0.5 + 0.902 * t) + y * 0.078 + z * (r - 0.035 * t);
            match glow {
                1 | 2 => {}
                3 | 4 | 9 | 15 => {
                    let span = match glow {
                        3 => 0.09,
                        4 => 0.135,
                        9 => 0.164,
                        _ => 0.185,
                    };
                    for i in 0..3 {
                        let p = at(0.134 + i as f32 * 0.34, 0.139);
                        leaf(p, x * span - z * 0.008, z * width, color);
                        if glow > 3 {
                            leaf(
                                p + z * 0.038,
                                x * (span * 0.62) - z * 0.024,
                                z * 0.01,
                                color,
                            );
                        }
                        if glow == 15 {
                            leaf(p + z * 0.092, x * 0.042, z * 0.017, 0xfff4c0);
                        }
                    }
                }
                5 | 6 | 12 => {
                    let count = if glow == 6 { 2 } else { 1 };
                    for i in 0..count {
                        let point =
                            |t: f32| at(t, 0.144 + 0.033 * (TAU * (t + i as f32 * 0.5)).sin());
                        for j in 0..9 {
                            let q = point(j as f32 / 9.);
                            let r = point((j + 1) as f32 / 9.);
                            sparks.quad([q, r, r - w, q - w], 1., color);
                        }
                    }
                }
                7 | 17 | 18 => {
                    for i in 0..6 {
                        let t = (i as f32 + 0.5) / 6.;
                        let p = at(t, 0.164 + 0.039 * (13. * t + face).sin());
                        let size = if glow == 7 || i % 2 == 0 {
                            0.017
                        } else {
                            0.041
                        };
                        leaf(p, x * size, z * size * 0.42, color);
                        if glow > 7 {
                            leaf(p, z * size, x * size * 0.31, 0xbfdcff);
                        }
                        if glow == 18 && i % 2 == 1 {
                            leaf(p + z * 0.061, x * 0.108 - z * 0.026, z * 0.008, color);
                        }
                    }
                }
                8 | 10 => {
                    let point = |i: i32| {
                        at(
                            i as f32 / 8.,
                            0.157 + if i % 2 == 0 { 0.027 } else { -0.019 },
                        )
                    };
                    for i in 0..8 {
                        let (a, b) = (point(i), point(i + 1));
                        sparks.quad([a, b, b - w, a - w], 1., color);
                        if i % 2 == 0 {
                            let c = a + x * 0.076 + z * 0.047;
                            sparks.quad([a, c, c - z * 0.004, a - w], 1., 0xb9dafa);
                        }
                    }
                }
                11 | 13 | 14 | 19 => {
                    for i in 0..5 {
                        let p = at(i as f32 * 0.2, 0.134);
                        let h = if i % 2 == 0 { 0.084 } else { 0.052 };
                        let q = p + x * 0.081 + z * h;
                        let tip = q + x * 0.126 - z * h * 0.57;
                        sparks.quad([p, q, tip, q + x * 0.02 - z * 0.034], 1., color);
                        if matches!(glow, 14 | 19) {
                            let p = q + x * 0.063 + z * 0.021;
                            sparks.quad(
                                [p - x * 0.027, p + z * 0.011, p + x * 0.027, p - z * 0.011],
                                1.,
                                if glow == 14 { 0xffd444 } else { 0xffffe8 },
                            );
                        }
                    }
                }
                16 | 20 => {
                    for i in 0..3 {
                        let p = at(0.116 + i as f32 * 0.377, 0.223);
                        let u = x * 0.067;
                        let v = z * 0.048;
                        let rune = [u, v, -u, -v, u];
                        for d in rune.windows(2) {
                            sparks.quad(
                                [p + d[0], p + d[1], p + d[1] * 0.58, p + d[0] * 0.58],
                                1.,
                                color,
                            );
                        }
                        if glow == 20 {
                            // Floating central strokes and a white-gold tail.
                            let t = x * 0.113;
                            sparks.quad([p - t, p + w * 0.4, p + t, p - w * 0.4], 1., 0xffffda);
                            let q = p - z * 0.072;
                            sparks.quad([q - t, q + w * 0.25, q + t, q - w * 0.25], 1., 0xffd47b);
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
    }
    [edge.finish(), sparks.finish()]
}
