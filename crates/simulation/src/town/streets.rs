use super::*;
use landscape::slab;
use props::{crate_box, lightpost};

const FOREST: [u32; 3] = [0x124844, 0x21675a, 0x3c885d];
const MAPLE: [u32; 3] = [0x98322c, 0xd74b25, 0xf28628];
const LEAF: [u32; 3] = [0x276450, 0x609647, 0xa9bd50];

impl Town {
    pub(super) fn districts(&mut self) {
        self.square();
        // South street, Rain Inn and the covered service lane.
        self.landmark(Model::Inn, at(-11.9, 42.1));
        self.house(-13., 33., 9.5, 5.45, TILE, 1);
        self.house(-23.3, 43.1, 6.4, 5.6, GREEN, 1);
        for x in [10., 18.] {
            self.house(x, if x < 15. { 35. } else { 42. }, 6.3, 5.8, TILE, 1);
        }
        self.house(11.2, 53.1, 8.3, 6.2, GREEN, 1);
        self.house(-13., 56., 10., 5.7, TILE, 1);
        for n in 0..5 {
            let z = 53. - n as f32 * 9.5;
            for sign in [-1., 1.] {
                let p = at(4.54 * sign, z);
                lightpost(&mut self.ground, p, -sign);
                self.solid(p, 0.42, 3.41, 0.42);
            }
        }
        // A roadside tea table with benches and ceramic cups.
        for x in [-17., -7.] {
            let p = at(x, 47.84);
            let s = &mut self.ground;
            s.taper(p, p + y(0.68), 0.22, 0.16, 8, WOOD);
            s.taper(p + y(0.68), p + y(0.78), 0.82, 0.82, 10, OAK);
            for d in [-1., 1.] {
                let q = p + at(0.47 * d, 0.);
                s.taper(q + y(0.78), q + y(0.95), 0.075, 0.11, 8, PAPER);
                let q = p + at(1.11 * d, 0.);
                s.taper(q, q + y(0.46), 0.22, 0.25, 7, WOOD);
            }
            self.solid(p, 2.53, 0.79, 1.28);
        }
        self.training_gate();
        for (x, z, c) in [
            (-51., -27.6, GREEN),
            (-41., -27.6, GREEN),
            (-5.6, -52., RED),
            (5.6, -52., RED),
            (41.7, -8., GREEN),
            (-19.2, 46., RED),
            (41., -33., TILE),
            (-35.5, -7.6, RED),
            (76., 38., TILE),
        ] {
            self.banner(at(x, z), c);
        }
        // Western artisans and the old residential courtyards.
        self.landmark(Model::Smithy, at(-48., -13.));
        self.house(-32., -11.7, 8.6, 6.1, TILE, 1);
        self.house(-58., -13., 5.3, 6.2, TILE, 1);
        self.forge();
        for (x, z) in [
            (-57., 12.),
            (-45., 12.),
            (-33., 12.),
            (-57., 31.),
            (-43., 31.),
            (-31., 34.),
            (-61., 44.),
            (-36., 46.),
            (-51., 53.),
            (-28., 54.),
            (10., -36.),
            (-12., -37.),
            (-14., -47.),
            (11., -47.),
            (-34., -48.),
            (52., -49.),
            (65., -47.),
            (68., -34.),
            (69., -13.),
            (66., 12.),
            (50., 13.),
            (69., 32.),
            (51., 32.),
        ] {
            if (x, z) == (-57., 31.) {
                self.house_with_height(x, z, 8.42, 5.86, TILE, 1, 3.35, true);
            } else {
                self.house(
                    x,
                    z,
                    8.42,
                    5.86,
                    if (x as i32) % 3 == 0 { GREEN } else { TILE },
                    1,
                );
            }
        }
        self.well();
        // Ink mill, market, docks.
        self.house(48., -39., 13., 7.8, GREEN, 1);
        self.house(50., -13.7, 12.6, 6., GREEN, 2);
        self.wheel();
        for i in 0..4 {
            for d in [-1., 1.] {
                self.stall(at(45. + 7.72 * i as f32, d * 6.58), i + usize::from(d > 0.));
            }
        }
        for (x, z, phase) in [
            (54., 48.2, 0.),
            (66., 49., 1.4),
            (78., 47., 2.6),
            (40., 48., 2.2),
        ] {
            self.boat(x, z, phase);
        }
        for (x, z) in [
            (44., 36.),
            (56., 36.),
            (65., 41.2),
            (74., 37.),
            (-56., -6.),
            (-21., 46.7),
            (46., -26.),
        ] {
            for j in 0..3 {
                let p = vec3(x + j as f32 * 1.05, 0., z);
                crate_box(&mut self.ground, p, 1.);
                if j == 1 {
                    crate_box(&mut self.ground, p + y(1.), 0.92);
                }
                self.solid(p, 1., if j == 1 { 1.92 } else { 1. }, 1.);
            }
        }
        for (i, (x, z, l, name, level)) in [
            (-6., 46.8, 0., "阿牛", 3),
            (-1.9, 36., 1.1, "沈小满", 5),
            (6., 4.5, 1.9, "陆遥", 7),
            (-5.6, -4., 0., "林逸", 4),
            (-2., -49., 0., "张叔", 9),
            (-42., -27., 0., "江远", 16),
            (-47.6, -5.3, 0., "石虎", 13),
            (-49., 42., 0., "小禾", 3),
            (44., -29., 0., "程砚", 8),
            (40., -35., 0., "墨童", 3),
            (58., 2.5, 4.4, "唐安", 7),
            (48., -4.5, 0., "苏荷", 5),
            (67., -4.5, 0., "王五", 8),
            (54., 4.6, 0., "李婶", 6),
            (60., 38., 3., "老邵", 14),
            (48., 44., 0., "江芦", 11),
            (-33., 2., 6., "陈方", 8),
            (16., -19., 3., "柳青", 6),
            (-22., 25., 2.5, "崔九", 7),
            (15., 1.95, 3., "赵平", 5),
        ]
        .into_iter()
        .enumerate()
        {
            self.resident(at(x, z), i, l, Townsperson { name, level });
        }
    }
    fn banner(&mut self, p: Vec3, tint: u32) {
        let mut s = Stonework::default();
        s.block(y(0.25), vec3(0.54, 0.5, 0.55), BASE);
        s.block(y(2.04), vec3(0.134, 4.08, 0.134), WOOD);
        s.block(y(3.97), vec3(1.77, 0.1, 0.14), GOLD);
        s.taper(y(4.08), y(4.5), 0.16, 0.015, 5, GOLD);
        for i in 0..5 {
            let a = (i as f32 - 2.) * 0.28;
            let h = 1.95 + 0.32 * a.abs();
            let d = 0.19 + 0.078 * (a * 6.).sin();
            s.block(vec3(a, 3.87 - h * 0.5, d), vec3(0.29, h, 0.13), tint);
            s.block(vec3(a, 4.02 - h, d), vec3(0.29, 0.078, 0.145), GOLD);
        }
        let mid = vec3(0., 2.93, 0.351);
        let v = Vec3::X * 0.41;
        s.quad([mid - v, mid - y(0.58), mid + v, mid + y(0.58)], 1., GOLD);
        s.quad(
            [mid - v * 0.6, mid - y(0.33), mid + v * 0.6, mid + y(0.33)].map(|q| q + at(0., 0.016)),
            1.,
            tint,
        );
        self.piece(s, p, 0., vec3(1.68, 4.5, 0.52));
        self.solid(p, 0.48, 4.4, 0.48);
    }
    fn training_gate(&mut self) {
        let p = at(-46., -39.);
        let s = &mut self.ground;
        slab(s, p - y(0.021), 29., 19.8, 0x779394);
        for i in -7..=7 {
            for j in -5..=5 {
                slab(
                    s,
                    p + vec3(i as f32 * 1.89, -0.008, j as f32 * 1.74),
                    1.86,
                    1.71,
                    0x90a8a6,
                );
            }
        }
        for (r, col) in [(5.3, GREEN), (5., GOLD), (3.9, GREEN)] {
            s.ring(p, r, 0.15, 32, col);
        }
        for j in 0..8 {
            let v = polar(j as f32 * TAU / 8.);
            let a = at(-v.z, v.x);
            s.up(
                [p + v * 4.7, p + a * 0.72, p - a * 0.72].map(|q| q + y(0.01)),
                if j % 2 == 0 { GOLD } else { TILE },
            );
        }
        for d in [-1., 1.] {
            for j in 0..=7 {
                let q = p + at(d * 13.9, j as f32 * 2.71 - 9.5);
                s.block(q + y(0.69), vec3(0.29, 1.38, 0.29), RED);
                s.block(q + y(1.31), vec3(0.37, 0.12, 0.37), GOLD);
            }
            s.block(p + vec3(13.9 * d, 0.55, 0.), vec3(0.24, 0.88, 19.), WOOD);
            s.block(
                p + vec3(8.31 * d, 0.68, 9.6),
                vec3(11.46, 1.37, 0.61),
                STONE,
            );
            s.block(p + vec3(8.31 * d, 1.38, 9.6), vec3(11.71, 0.19, 0.74), TILE);
        }
        self.solid(p, 28.1, 10., 19.51);
        self.gatehouse(at(-46., -29.4), 0.);
        for (r, c) in [(1.49, GREEN), (1.33, GOLD)] {
            self.ground.ring(at(-46., -26.), r, 0.092, 24, c);
        }
        for d in [-1., 1.] {
            for j in 0..3 {
                let p = at(-46. + d * 10., -44. + 4.45 * j as f32);
                self.ground.taper(p, p + y(1.89), 0.31, 0.29, 8, WOOD);
                self.ground.block(p + y(1.17), vec3(1.45, 0.13, 0.21), OAK);
                self.ground.taper(p + y(1.6), p + y(2.), 0.39, 0.29, 8, RED);
            }
        }
    }
    fn well(&mut self) {
        let p = at(-44.6, 40.8);
        let s = &mut self.ground;
        s.taper(p, p + y(0.81), 1.38, 1.41, 10, BASE);
        s.taper(p + y(0.81), p + y(0.96), 1.48, 1.48, 10, STONE);
        s.taper(p + y(0.96), p + y(0.98), 1.12, 1.12, 10, LAKE);
        for d in [-1., 1.] {
            s.block(p + vec3(d * 1.29, 1.28, 0.), vec3(0.16, 2.56, 0.16), WOOD);
        }
        s.block(p + y(2.47), vec3(3.19, 0.19, 0.26), WOOD);
        s.block(p + y(1.92), vec3(0.06, 1.16, 0.06), OAK);
        s.taper(p + y(1.13), p + y(1.39), 0.21, 0.31, 8, OAK);
        self.solid(p, 2.8, 1., 2.7);
        for n in 0..3 {
            let p = at(-63. + n as f32 * 13., 36.);
            self.ground
                .block(p + y(0.49), vec3(5.87, 0.98, 0.44), 0xcfbb8e);
            self.ground.block(p + y(1.), vec3(5.96, 0.21, 0.61), TILE);
            self.solid(p, 5.96, 1.105, 0.61);
        }
    }
    pub(super) fn resident(&mut self, p: Vec3, i: usize, length: f32, person: Townsperson) {
        let mut s = Stonework::default();
        let c = [0x96532c, 0x38706b, 0x405276, 0x87354a, 0x577249][i % 5];
        for d in [-1., 1.] {
            s.block(vec3(d * 0.13, 0.13, 0.03), vec3(0.16, 0.26, 0.27), DARK);
            s.taper(
                vec3(d * 0.34, 0.6, 0.17),
                vec3(d * 0.235, 1., 0.),
                0.124,
                0.118,
                6,
                c,
            );
            s.taper(
                vec3(d * 0.34, 0.52, 0.17),
                vec3(d * 0.34, 0.63, 0.17),
                0.08,
                0.09,
                6,
                0xd49768,
            );
        }
        for (h, b, r, k, tint) in [
            (0.17, 0.49, 0.39, 0.24, c),
            (0.63, 0.11, 0.27, 0.28, WOOD),
            (0.74, 0.28, 0.27, 0.32, c),
            (1., 0.1, 0.26, 0.19, PAPER),
            (1.1, 0.36, 0.195, 0.26, 0xdb9c6d),
            (1.38, 0.19, 0.285, 0.19, DARK),
        ] {
            s.taper(y(h), y(h + b), r, k, 8, tint);
        }
        if i.is_multiple_of(3) {
            s.taper(y(1.48), y(1.79), 0.49, 0.052, 10, 0xd79b4d);
        } else {
            s.taper(y(1.46), y(1.71), 0.14, 0.1, 7, DARK);
            s.block(y(1.61), vec3(0.32, 0.06, 0.18), GOLD);
        }
        for sign in [-1., 1.] {
            s.block(
                vec3(sign * 0.096, 1.28, 0.206),
                vec3(0.063, 0.042, 0.046),
                DARK,
            );
        }
        self.moving(
            s,
            p,
            Motion::Stroll {
                person,
                length,
                phase: i as f32 * 1.71,
            },
        );
    }
    pub(super) fn gardens(&mut self) {
        let s = &mut self.ground;
        for i in 0..185 {
            let a = i as f32 * TAU / 185.;
            let p = at(a.cos() * 118., a.sin() * 91.) - y(1.32);
            if p.z.abs() < 6.
                || (p.x > 0. && (p.z - 49.).abs() < 8.)
                || (p.z < 0. && (p.x - 28.).abs() < 9.)
            {
                continue;
            }
            let k = 7. + s.random() * 13.;
            s.taper(
                p,
                p + vec3(1., k, 0.),
                k * 0.73,
                1.,
                6,
                [0x396c65, 0x4e806a, 0x639068][i % 3],
            );
            s.crown(p + y(0.72 * k), k * 0.43, FOREST);
        }
        for (p, sz) in [
            (at(0., -71.), (7., 27.)),
            (at(0., 77.), (7., 28.)),
            (at(-96., 0.), (39., 7.)),
            (at(104., 0.), (39., 7.)),
        ] {
            slab(s, p - y(1.39), sz.0, sz.1, 0xcbb384);
        }
        for i in 0..285 {
            let p = at(s.random() * 275. - 134., s.random() * 171. - 84.);
            if p.x.abs() < 104. && p.z.abs() < 71.
                || (p.x > 0. && (p.z - 49.).abs() < 6.)
                || p.z.abs() < 4.
            {
                continue;
            }
            let h = 3.4 + s.random() * 6.;
            s.crown(p - y(0.93), h, if i % 3 == 0 { LEAF } else { FOREST });
        }
        for _ in 0..1430 {
            let p = at(s.random() * 218. - 107., s.random() * 161. - 79.);
            if p.x > -79. && p.x < 87. && p.z > -59. && p.z < 65.
                || (p.x - 28.).abs() < 7.
                || (p.z - 49.).abs() < 7. && p.x > 0.
                || p.x.abs() < 4.5
                || p.z.abs() < 4.5
            {
                continue;
            }
            let h = 1.7 + s.random() * 3.;
            s.crown(p, h, [0x426452, 0x65835b, 0x849965]);
            s.taper(p, p + y(1.84 * h), h * 0.62, 0.02, 7, FOREST[1]);
            s.taper(p + y(h * 0.64), p + y(2.34 * h), h * 0.51, 0.02, 7, LEAF[1]);
        }
        for (x, z, h, k) in [
            (-53., 41., 6.4, 0),
            (-37., 38., 4., 1),
            (-61., 51., 4., 0),
            (-30., 42., 3., 2),
            (-18., -7., 4., 1),
            (11., 10., 4.1, 1),
            (-11., -10., 4.3, 1),
            (11., -11., 3.8, 2),
            (-10., 12., 4., 2),
            (-6., 28., 3.5, 1),
            (8., 44., 4.3, 1),
            (18., 54., 4.6, 0),
            (-5.7, 56., 3.5, 2),
            (-23., 54., 4.8, 1),
            (-30., 7., 3.8, 1),
            (-55., 5.7, 4., 2),
            (-63., -5.7, 3.9, 1),
            (19., 18., 4.5, 0),
            (19., 29., 4.6, 0),
            (37., 30., 4., 0),
            (42., 38., 4., 0),
            (18., -27., 4., 2),
            (-7., -46., 4.9, 1),
            (6., -48., 5., 1),
            (-13., -27., 3.6, 2),
            (46., -24., 3.4, 0),
            (63., -25., 4.3, 1),
            (73., -6., 3.6, 1),
            (42., 9., 3.6, 2),
            (73., 17., 3.5, 0),
            (62., 35., 3.6, 1),
            (18., -8., 3.7, 0),
            (35.9, -14., 3.3, 1),
            (-61., -25., 4., 1),
            (-31., -25., 4., 1),
            (-60., -35., 5., 2),
            (-31., -36., 4., 2),
            (-63., 17., 3.8, 2),
            (-27., 17., 3.5, 0),
        ] {
            self.tree(at(x, z), h, k);
        }
        for i in 0..9 {
            self.tree(at(-63. + 4.1 * i as f32, -51.), 4.6, 2);
        }
        for (x, z) in [
            (-70., 19.),
            (-18., 19.),
            (9., -29.),
            (15., 43.),
            (37., 17.),
            (-32., -38.),
            (71., -23.),
            (-44., 48.),
            (-11., -12.),
            (11., 13.),
            (-19., 34.),
            (8., 44.),
            (-23., -10.),
            (17., -14.),
            (-56., 42.),
            (-68., -30.),
        ] {
            let s = &mut self.ground;
            for i in 0..32 {
                let p = at(x + s.random() * 4. - 2., z + s.random() * 3. - 1.);
                let size = s.random() * 0.47 + 0.28;
                s.crown(p, size, if i % 2 == 0 { LEAF } else { FOREST });
                if i % 4 == 0 {
                    s.crown(p + y(size * 0.61), 0.145, [PAPER, 0xffbb31, PAPER]);
                }
            }
        }
    }
    fn tree(&mut self, p: Vec3, h: f32, k: usize) {
        let mut s = Stonework::default();
        let colors = [LEAF, MAPLE, FOREST][k];
        let fork = y(h * 0.51);
        s.taper(Vec3::ZERO, fork, 0.32, 0.18, 7, WOOD);
        for n in 0..7 {
            let v = polar(n as f32 * 2.4 + p.x) * h * 0.323 + y(h * (0.94 - n as f32 * 0.044));
            s.taper(fork, v, 0.14, 0.038, 6, WOOD);
            s.crown(v, h * 0.29, colors);
            if k == 0 {
                for i in 0..4 {
                    let a = v + polar(v.x + i as f32 * 1.5) * h * 0.19;
                    s.taper(
                        a - y(h * (0.29 + 0.06 * i as f32)),
                        a,
                        0.032,
                        0.16,
                        4,
                        colors[1],
                    );
                }
            }
        }
        s.crown(y(h), h * 0.36, colors);
        self.piece(s, p, 0., vec3(h * 1.2, h * 1.24, h * 1.2));
        self.solid(p, 0.51, 7., 0.51);
        let s = &mut self.ground;
        for i in 0..62 {
            let a = s.random() * TAU;
            let q = p + polar(a) * s.random() * h * 0.96 + y(0.007);
            let v = polar(a * 2.) * (0.059 + 0.09 * s.random());
            s.up(
                [q - v, q + v, q + at(v.z, -v.x) * 0.56],
                if i % 3 == 0 { GOLD } else { colors[1] },
            );
        }
    }
}
