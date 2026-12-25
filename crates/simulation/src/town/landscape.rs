use super::*;

// The street grid meets the Qing at x=22 and x=34. A quarter circle
// joins the north channel to the east-facing quays, without a seam.
const BRIDGES: [(f32, f32); 3] = [(-21., 5.), (0., 8.), (24., 5.)];
const PIER: [(f32, f32); 3] = [(48., 6.), (60., 8.), (72., 5.)];
const BEND: Vec3 = Vec3::new(45., 0., 32.);
const EARTH: u32 = 0xb9ab83;

pub(super) fn slab(s: &mut Stonework, p: Vec3, w: f32, d: f32, c: u32) {
    let a = Vec3::X * w * 0.5;
    let b = Vec3::Z * d * 0.5;
    s.quad([p - a - b, p - a + b, p + a + b, p + a - b], 1., c);
}

fn paving(s: &mut Stonework, x: f32, z: f32, length: f32, width: f32, vertical: bool) {
    let (u, v) = if vertical {
        (Vec3::Z, Vec3::X)
    } else {
        (Vec3::X, Vec3::Z)
    };
    let base =
        at(x, z) - u * length * 0.5 - v * width * 0.5 - y(if vertical { 0.029 } else { 0.019 });
    let rows = width as usize;
    let size = width / rows as f32;
    for j in 0..rows {
        let mut start = 0.;
        while start < length - 0.03 {
            let span = if start == 0. && j % 2 == 0 { 0.95 } else { 1.9 };
            let len = (length - start).min(span);
            let p = base + u * (start + len * 0.5) + v * ((j as f32 + 0.5) * size);
            let tint = if j == 0 || j + 1 == rows {
                [0x83968e, 0x8e9d93, 0x869c9c, 0x859592]
            } else {
                [0xb2b6a3, 0xacb7ae, 0xb6b9ac, 0xbac0af]
            };
            let c = tint[(s.random() * 4.) as usize];
            let dims = u * (len - 0.023) + v * (size - 0.02);
            slab(s, p, dims.x, dims.z, c);
            start += len;
        }
    }
    for sign in [-1., 1.] {
        let p =
            base + u * length * 0.5 + v * (width * 0.5 + sign * (width * 0.5 - 0.21)) + y(0.004);
        let d = u * length + v * 0.09;
        slab(s, p, d.x, d.z, 0xe5ce99);
    }
}

impl Town {
    pub(super) fn land(&mut self) {
        self.solid(at(4., 3.) - y(1.), 166., 1., 122.);
        let s = &mut self.ground;
        // Hills, water and rooftops continue beyond the four gates.
        slab(s, at(0., 0.) - y(1.6), 390., 300., 0x779560);
        for (x, z, w, d) in [
            (-28., 3., 100., 122.),
            (39.5, -13., 11., 90.),
            (65.5, -7.5, 41., 101.),
            (33.5, 59.5, 23., 9.),
            (65.5, 59.5, 41., 9.),
        ] {
            slab(s, at(x, z) - y(0.05), w, d, EARTH);
        }
        for (x, z, w, d) in [(28., -34., 12., 132.), (104., 49., 118., 12.)] {
            slab(s, at(x, z) - y(0.64), w, d, LAKE);
        }
        for i in 0..10 {
            let arm = |k| polar(PI - k as f32 * FRAC_PI_2 / 10.);
            let a = arm(i);
            let b = arm(i + 1);
            let p = BEND - y(0.05);
            s.up([p, p + a * 11., p + b * 11.], EARTH);
            s.up([p + at(-23., 23.), p + a * 23., p + b * 23.], EARTH);
            let w = BEND - y(0.64);
            s.quad(
                [w + a * 11., w + a * 23., w + b * 23., w + b * 11.],
                1.,
                LAKE,
            );
        }
        // The outside toe of each quay doubles as the edge of the playable path.
        for x in [22., 34.] {
            for i in -36..16 {
                let p = at(x, (2 * i + 1) as f32);
                s.block(p - y(0.72), vec3(0.38, 1.3, 1.97), BASE);
                s.block(p - y(0.073), vec3(0.55, 0.15, 1.98), STONE);
            }
        }
        for z in [43., 55.] {
            for i in 0..32 {
                let p = at(46. + 2. * i as f32, z);
                s.block(p - y(0.72), vec3(1.98, 1.3, 0.38), BASE);
                s.block(p - y(0.073), vec3(1.98, 0.15, 0.55), STONE);
            }
        }
        for (x, z, l, w, v) in [
            (0., 3., 118., 8., true),
            (-24., -11., 89., 4., true),
            (-65., 2., 82., 4., true),
            (15., -7., 88., 4., true),
            (39., -7., 89., 5., true),
            (76., -7., 82., 4., true),
            (-27., 0., 98., 8., false),
            (59., 0., 50., 8., false),
            (-22.5, -21., 89., 5., false),
            (56., -21., 44., 5., false),
            (-22.5, 24., 89., 5., false),
            (56., 24., 44., 5., false),
            (-14., 49., 22., 4., false),
            (-46., -26., 8., 6., true),
            (58., 40., 42., 4., false),
        ] {
            paving(s, x, z, l, w, v);
        }
        for i in 0..7700 {
            let p = at(s.random() * 157. - 74., s.random() * 115. - 54.);
            if (p.x > 21.5 && p.z > 31.5) || (p.x - 28.).abs() < 6.6 {
                continue;
            }
            let v = polar(s.random() * TAU) * (0.06 + s.random() * 0.27);
            let a = p - y(0.044);
            s.up(
                [a - v, a + v, a + at(-v.z, v.x) * 0.51],
                if i % 2 == 0 { 0xcbbc92 } else { 0xac9c72 },
            );
        }
        // Faceted shallows, rushes and lotus leaves are kept off bridge approaches.
        for i in 0..95 {
            let z = s.random() * 83. - 53.;
            if BRIDGES
                .iter()
                .any(|&(mid, w)| (mid - z).abs() < w * 0.5 + 1.6)
            {
                continue;
            }
            let side = if i % 2 == 0 { 1. } else { -1. };
            let p = at(28. + side * 5.18, z) - y(0.63);
            for j in 0..6 {
                let q = p + at(0.5 - s.random(), s.random() - 0.5);
                let a = q + y(s.random() * 0.76 + 0.34) + at(-0.21 * side, 0.);
                s.taper(
                    q,
                    a,
                    0.065,
                    0.012,
                    4,
                    if j % 2 == 0 { 0x6f9439 } else { 0x95a93d },
                );
            }
            for j in 0..3 {
                let q = p + at(-side * (0.7 + s.random() * 1.3), s.random() * 1.65 - 0.75);
                let r = 0.16 + s.random() * 0.24;
                s.taper(q, q + y(0.036), r, r, 8, 0x44965e);
                if i % 3 == 0 && j == 1 {
                    s.crown(q + y(0.081), 0.18, [0xf48c81, 0xffada1, 0xffdfb0]);
                }
            }
        }
        let mut stream = Stonework::default();
        for _ in 0..140 {
            let p =
                BEND + polar(PI - s.random() * FRAC_PI_2) * (11.6 + 10.1 * s.random()) - y(0.59);
            let l = s.random() + 0.3;
            stream.up([p, p + at(l, 0.), p + at(0.24, 0.08)], 0x6ccab6);
        }
        for i in 0..720 {
            let p = if i < 470 {
                at(22.6 + s.random() * 10.8, s.random() * 97. - 66.)
            } else {
                at(45. + s.random() * 52., 44. + s.random() * 10.)
            } - y(0.612);
            let l = 0.1 + s.random() * 1.8;
            stream.up(
                [p, p + at(l, 0.), p + at(l * 0.4, 0.08)],
                if i % 4 == 0 { 0xa2e1c0 } else { 0x45b4a7 },
            );
        }
        self.moving(stream, Vec3::ZERO, Motion::Stream);
        for i in 0..10 {
            let a = FRAC_PI_2 * (i as f32 + 0.5) / 10.;
            let arm = at(-a.cos(), a.sin());
            let p = BEND + arm * 17.;
            self.blocks.push((p + y(4.), vec3(11.85, 9., 3.35), a));
            for r in [11., 23.] {
                let mut edge = Stonework::default();
                let l = r * 2. * (FRAC_PI_2 / 20.).sin();
                edge.block(-y(0.68), vec3(0.44, 1.3, l + 0.03), BASE);
                edge.block(-y(0.067), vec3(0.56, 0.15, l), STONE);
                self.pieces.push(Piece {
                    mesh: edge,
                    pos: BEND + arm * r,
                    turn: a,
                    #[cfg(not(headless))]
                    cover: None,
                    motion: None,
                });
            }
        }
        let mut last = -60.;
        for (z, w) in BRIDGES {
            let low = z - w * 0.5;
            self.solid(at(28., (low + last) * 0.5), 11.95, 10., low - last);
            last = z + w * 0.5;
            self.bridge(z, w);
        }
        self.solid(at(28., (last + 32.) * 0.5), 11.95, 10., 32. - last);
        let mut last = 45.;
        for (x, len) in PIER {
            let start = x - 1.8;
            self.solid(at((start + last) * 0.5, 49.), start - last, 10., 12.);
            self.solid(at(x, 49. + len * 0.5), 3.6, 10., 12. - len);
            last = x + 1.8;
            let s = &mut self.ground;
            for n in 0..(len * 2.) as i32 {
                let p = at(x, 43.22 + n as f32 * 0.5);
                s.block(
                    p - y(0.084),
                    vec3(3.65, 0.16, 0.48),
                    [0xb47140, 0xc1854b, 0xd29255][n as usize % 3],
                );
            }
            for side in [-1., 1.] {
                for z in [43., 42.7 + len * 0.5, 42.7 + len] {
                    let p = at(x + side * 1.76, z);
                    s.taper(p - y(1.), p + y(0.53), 0.16, 0.155, 8, WOOD);
                    s.taper(p + y(0.26), p + y(0.43), 0.175, 0.175, 8, PAPER);
                }
            }
        }
        self.solid(at((last + 86.) * 0.5, 49.), 86. - last, 10., 12.);
    }
    fn bridge(&mut self, z: f32, w: f32) {
        let s = &mut self.ground;
        let c = at(28., z);
        for i in 0..28 {
            s.block(
                c + at((i as f32 - 13.5) * 0.46, 0.) - y(0.13),
                vec3(0.444, 0.26, w + 0.22),
                [0xb1754d, 0xbc8052, 0xb47747, 0xc18c61][i % 4],
            );
        }
        for d in [-1., 1.] {
            let p = c + at(0., d * w * 0.5);
            for (h, thick, col) in [
                (-0.27, 0.49, DARK),
                (0.27, 0.09, WOOD),
                (0.79, 0.16, RED),
                (0.89, 0.047, GOLD),
            ] {
                s.block(p + y(h), vec3(12.75, thick, 0.2), col);
            }
            for i in -4_i32..=4 {
                let q = p + at(i as f32 * 1.54, 0.);
                s.block(q + y(0.4), vec3(0.26, 1.34, 0.26), WOOD);
                s.block(q + y(0.96), vec3(0.32, 0.13, 0.32), GOLD);
                s.taper(q + y(1.06), q + y(1.26), 0.255, 0.045, 4, DARK);
                if i.abs() == 4 {
                    if z == 0. {
                        super::props::fish(s, q + y(1.43), 0.24);
                    } else {
                        super::buildings::lamp(s, q + y(1.58), 0.86);
                    }
                }
            }
        }
    }
}
