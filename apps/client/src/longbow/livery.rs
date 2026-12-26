//! Four staggered slots per region. Each silhouette replaces its predecessor.
//! X points along the arrow, Y up, Z towards the drawing arm.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Livery {
    head: usize,
    guard: usize,
    quiver: usize,
    coat: usize,
    glow: u8,
    light: u32,
}

const DYE: [u32; 11] = [
    INDIGO, 0x236975, 0x803b2a, 0x109989, 0xb83523, 0x19325f, 0x94bddd, 0x326ace, 0xf7ebd2,
    0x582cb1, 0x152d61,
];
const EDGE: [u32; 11] = [
    TEAL, 0xf6d8a1, 0xfba05a, 0x96f3cc, 0xff9847, 0xf0b459, 0xf7fdff, 0x77ffff, 0xffbf52, 0xd9a5ff,
    0xffce5f,
];
const ICE: u32 = 0x67ffef;

// An angular folded plate. Use a contrasting bevel on either side so the
// silhouette survives the over-the-shoulder camera and the reverse view.
pub(super) fn vane(s: &mut Stonework, a: Vec3, b: Vec3, span: Vec3, main: u32, trim: u32) {
    let d = b - a;
    let normal = d.cross(span).normalize_or(Vec3::Z) * span.length() * 0.31;
    let spine = a.lerp(b, 0.39);
    for side in [-1., 1.] {
        let wing = span * side;
        let rim = spine + wing;
        let seed = a + wing * 0.4;
        for face in [-1., 1.] {
            let ridge = spine + normal * face;
            let foot = a + normal * 0.45 * face;
            s.quad([foot, seed, rim, ridge], side * face, main);
            s.quad(
                [ridge, rim, rim.lerp(b, 0.68), b],
                side * face,
                if side > 0. { trim } else { main },
            );
        }
    }
}

pub(super) fn arc(
    s: &mut Stonework,
    c: Vec3,
    u: Vec3,
    v: Vec3,
    angles: [f32; 2],
    width: f32,
    colors: [u32; 2],
) {
    let ring = |t: f32| {
        let (sn, cs) = (angles[0] + (angles[1] - angles[0]) * t).sin_cos();
        let radial = u * cs + v * sn;
        let half =
            radial.normalize_or(Vec3::Y) * width * (0.07 + 0.93 * (t * std::f32::consts::PI).sin());
        let p = c + radial;
        [p - half, p + half * 0.48, p + half]
    };
    let mut last = ring(0.);
    for i in 1..=10 {
        let next = ring(i as f32 / 10.);
        for j in 0..2 {
            s.quad([last[j], last[j + 1], next[j + 1], next[j]], 1., colors[j]);
        }
        last = next;
    }
}

pub(super) fn star(s: &mut Stonework, c: Vec3, x: Vec3, y: Vec3, color: u32) {
    for axis in [x, y] {
        let side = if axis == x { y } else { x };
        s.quad(
            [c + axis, c + side * 0.24, c - axis, c - side * 0.24],
            1.,
            color,
        );
    }
    s.block(c, Vec3::splat(x.length() * 0.37), WHITE);
}

impl Livery {
    pub(super) fn new(p: &Progress) -> Self {
        let n = usize::from(p.look());
        let glow = p.glow();
        Self {
            head: n.div_ceil(4),
            guard: (n + 2) / 4,
            quiver: (n + 1) / 4,
            coat: n / 4,
            glow,
            light: [0x64ffdd, 0x42bbff, 0xe6fdff, 0xc096ff, 0xffdb72]
                [usize::from(glow.saturating_sub(1) / 4)],
        }
    }
    pub(super) fn cloth(self) -> u32 {
        DYE[self.coat]
    }
    pub(super) fn collar(self) -> u32 {
        EDGE[self.coat]
    }
    pub(super) fn bracer(self, s: &mut Stonework, elbow: Vec3, hand: Vec3, side: f32) {
        let n = self.guard;
        if n == 0 {
            return;
        }
        let d = hand - elbow;
        limb(s, elbow + d * 0.19, hand - d * 0.12, 0.097, 0.076, DYE[n]);
        limb(s, elbow + d * 0.66, elbow + d * 0.79, 0.089, 0.087, EDGE[n]);
        let c = elbow + d * 0.55 + Vec3::Z * 0.075 * side;
        if n >= 3 {
            vane(
                s,
                c,
                c - d * 0.6 + vec3(-0.03, 0.10, 0.065 * side),
                Vec3::Y * 0.052,
                EDGE[n],
                WHITE,
            );
        }
        if n >= 9 {
            star(
                s,
                c + Vec3::Z * side * 0.022,
                Vec3::X * 0.065,
                Vec3::Y * 0.080,
                if n == 9 { EDGE[n] } else { ICE },
            );
        }
    }
    pub(super) fn dress(self, s: &mut Stonework, face: Vec3, chest: Vec3, hips: Vec3, tube: Vec3) {
        let (h, b, q, k) = (self.head, self.guard, self.quiver, self.coat);
        let crown = face + Vec3::Y * 0.176;
        if h > 0 {
            s.taper(crown - Vec3::Y * 0.082, crown, 0.247, 0.221, 8, DYE[h]);
            s.taper(crown, crown + Vec3::Y * 0.025, 0.223, 0.217, 8, EDGE[h]);
            let gem = crown + vec3(0.224, -0.027, 0.);
            vane(
                s,
                gem - Vec3::Y * 0.061,
                gem + Vec3::Y * 0.095,
                Vec3::Z * 0.055,
                EDGE[h],
                WHITE,
            );
        }
        let cord = hips + vec3(0., 0.035, 0.21);
        limb(
            s,
            cord,
            cord + vec3(-0.21, -0.22, 0.065),
            0.038,
            0.021,
            0xd23e29,
        );
        for side in [-1., 1.] {
            let z = Vec3::Z * side;
            let root = crown + z * 0.15;
            let feather = |s: &mut Stonework, x, y, tint| {
                vane(
                    s,
                    root,
                    root + vec3(x, y, 0.091 * side),
                    vec3(0.044, 0.044, 0.),
                    tint,
                    WHITE,
                )
            };
            match h {
                0 => {}
                1 => feather(s, -0.21, 0.32, WHITE),
                2 | 4 | 6 => {
                    let knot = root - Vec3::X * 0.18;
                    let end = knot
                        + vec3(
                            if h == 4 { -0.56 } else { -0.34 },
                            if h == 6 { -0.28 } else { -0.12 },
                            0.10 * side,
                        );
                    vane(s, knot, end, Vec3::Y * 0.093, DYE[h], EDGE[h]);
                    if h == 4 {
                        feather(s, -0.13, 0.25, GOLD);
                    }
                    if h == 6 {
                        limb(
                            s,
                            root - Vec3::X * 0.15,
                            root + Vec3::X * 0.10,
                            0.103,
                            0.083,
                            WHITE,
                        );
                    }
                }
                3 | 5 | 7 | 8 | 9 => {
                    let count = match h {
                        3 | 7 => 3,
                        5 => 1,
                        8 => 2,
                        _ => 4,
                    };
                    for i in 0..count {
                        let j = i as f32;
                        feather(
                            s,
                            -0.08 - 0.098 * j - if h == 5 { 0.43 } else { 0. },
                            0.33 - 0.067 * j,
                            if i % 2 == 0 { EDGE[h] } else { DYE[h] },
                        );
                    }
                    if h == 8 || h == 9 {
                        star(
                            s,
                            root + vec3(0.01, 0.30, 0.083 * side),
                            Vec3::X * 0.065,
                            Vec3::Y * 0.113,
                            EDGE[h],
                        );
                    }
                }
                _ => {
                    arc(
                        s,
                        root + vec3(-0.012, 0.24, 0.029 * side),
                        Vec3::X * 0.224,
                        Vec3::Y * 0.206,
                        [1.12, 5.64],
                        0.051,
                        [GOLD, WHITE],
                    );
                    feather(s, -0.43, 0.16, WHITE);
                    star(
                        s,
                        root + vec3(0.06, 0.234, 0.051 * side),
                        Vec3::X * 0.084,
                        Vec3::Y * 0.132,
                        ICE,
                    );
                }
            }
            if b >= 2 && (side > 0. || b >= 4) {
                let plate = chest + z * 0.208 + Vec3::Y * 0.014;
                let layers = [0, 0, 1, 3, 3, 1, 2, 4, 2, 3, 3][b];
                for i in 0..layers {
                    let j = i as f32;
                    let start = plate + vec3(0.02, -0.046 * j, 0.042 * side * j);
                    let rise = [
                        0., 0., -0.07, 0.115, 0.024, 0.0, 0.12, 0.19, 0.12, 0.25, 0.25,
                    ][b];
                    let end =
                        start + vec3(-0.12 - 0.021 * b as f32, rise - j * 0.061, 0.154 * side);
                    vane(
                        s,
                        start + Vec3::X * 0.056,
                        end,
                        vec3(0.042, 0.088, 0.015 * side),
                        if b == 10 || b == 6 { WHITE } else { DYE[b] },
                        EDGE[b],
                    );
                }
                if b >= 5 {
                    vane(
                        s,
                        plate,
                        chest + vec3(0.219, -0.198, 0.035 * side),
                        Vec3::Y * 0.085,
                        DYE[b],
                        EDGE[b],
                    );
                }
            }
            if k > 0 {
                let a = hips + vec3(-0.105, 0.04, side * 0.142);
                let length = [
                    0., 0.27, 0.19, 0.39, 0.44, 0.27, 0.40, 0.52, 0.56, 0.63, 0.74,
                ][k];
                let drop = [
                    0., 0.27, 0.43, 0.21, 0.40, 0.49, 0.37, 0.51, 0.30, 0.48, 0.27,
                ][k];
                let count = [0, 1, 2, 1, 2, 1, 2, 2, 3, 2, 3][k];
                for i in 0..count {
                    let j = i as f32;
                    let tip = a + vec3(
                        -length + 0.126 * j,
                        -drop - j * 0.098,
                        side * (0.146 + j * 0.065),
                    );
                    let base = a + vec3(0.045 * j, 0., 0.033 * j * side);
                    let edge = if k == 10 && i == 1 { ICE } else { EDGE[k] };
                    vane(
                        s,
                        base,
                        tip,
                        vec3(-0.076, 0.101, 0.031 * side),
                        if k == 10 && i == 0 { WHITE } else { DYE[k] },
                        edge,
                    );
                    limb(s, base + z * 0.072, tip, 0.017, 0.005, edge);
                }
                if matches!(k, 3 | 6 | 7 | 8 | 9 | 10) {
                    let root = chest + vec3(-0.069, 0.06, 0.167 * side);
                    let end = a + vec3(-length * 0.8, 0.13, 0.095 * side);
                    vane(
                        s,
                        root,
                        end,
                        vec3(-0.132, 0.076, 0.041 * side),
                        if k == 6 || k == 10 { WHITE } else { DYE[k] },
                        EDGE[k],
                    );
                }
                if k >= 8 {
                    let p = a + vec3(-length * 0.86, -drop * 0.8, 0.175 * side);
                    star(s, p, Vec3::X * 0.054, Vec3::Y * 0.082, EDGE[k]);
                }
            }
        }
        if q == 0 {
            return;
        }
        let bottom = hips + vec3(-0.19, 0., -0.16);
        let width = [
            0., 0.17, 0.18, 0.19, 0.205, 0.18, 0.20, 0.15, 0.215, 0.22, 0.205,
        ][q];
        let shape = if matches!(q, 4 | 8 | 10) { 4 } else { 7 };
        for i in 0..if q == 7 { 2 } else { 1 } {
            let d = Vec3::X * (-0.192 * i as f32);
            s.taper(bottom + d, tube + d, 0.112, width, shape, DYE[q]);
            s.taper(
                tube + d - Vec3::Y * 0.063,
                tube + d + Vec3::Y * 0.015,
                width + 0.014,
                width + 0.026,
                shape,
                EDGE[q],
            );
            if q == 2 || q == 5 || q == 8 {
                vane(
                    s,
                    tube + d,
                    tube + d + vec3(-0.256, 0.144, 0.052),
                    Vec3::Y * 0.088,
                    EDGE[q],
                    WHITE,
                );
            }
        }
        for i in -2..=2 {
            let j = i as f32;
            let root = tube + vec3(-0.045, 0.01, j * 0.032 + 0.064);
            let x = [
                0., 0.06, 0.12, 0.19, 0.03, 0.24, 0.094, 0.31, 0.20, 0.36, 0.43,
            ][q];
            let tip = root + vec3(-x - j * 0.064, 0.34 + 0.06 * j, 0.055 * j);
            vane(
                s,
                root,
                tip,
                vec3(0.038, 0.026, 0.),
                if i % 2 == 0 { WHITE } else { EDGE[q] },
                DYE[q],
            );
        }
        if q >= 9 {
            let center = tube + vec3(-0.10, -0.068, 0.216);
            for d in [0., std::f32::consts::PI] {
                arc(
                    s,
                    center,
                    Vec3::X * 0.364,
                    Vec3::Y * 0.395,
                    [d + 0.24, d + 2.80],
                    0.041,
                    [EDGE[q], WHITE],
                );
            }
            star(
                s,
                center,
                Vec3::X * 0.093,
                Vec3::Y * 0.142,
                if q == 10 { ICE } else { EDGE[q] },
            );
        }
    }
    pub(super) fn bow(
        self,
        s: &mut Stonework,
        points: [Vec3; 5],
        sign: f32,
        tick: f64,
        charged: bool,
        flash: bool,
    ) {
        let [grip, a, b, tip, nock] = points;
        let (h, k, q, r) = (self.head, self.coat, self.quiver, self.guard);
        let x = (grip - nock).normalize_or(Vec3::X);
        let y = vec3(-x.y, x.x, 0.).normalize_or(Vec3::Y) * sign;
        let z = Vec3::Z;
        if h > 0 {
            let flare = [
                0., 0.102, 0.078, 0.18, 0.09, 0.23, 0.145, 0.20, 0.224, 0.16, 0.23,
            ][h];
            let end = tip + x * flare + y * if h.is_multiple_of(2) { 0.025 } else { 0.14 };
            vane(s, b, end, x * 0.054, DYE[h], EDGE[h]);
            if matches!(h, 2 | 4 | 6) {
                limb(s, b, tip, 0.057, 0.048, EDGE[h]);
            }
            if matches!(h, 3 | 5 | 7 | 8 | 9) {
                vane(
                    s,
                    tip - x * 0.025,
                    end - x * 0.096 + y * 0.06,
                    x * 0.036,
                    EDGE[h],
                    WHITE,
                );
            }
            if h == 9 {
                star(s, end, x * 0.085, y * 0.132, EDGE[h]);
            }
            if h == 10 {
                arc(
                    s,
                    tip + x * 0.127 - y * 0.018,
                    x * 0.162,
                    y * 0.148,
                    [0.45, 4.60],
                    0.049,
                    [GOLD, WHITE],
                );
                star(s, tip + x * 0.18, x * 0.068, y * 0.083, ICE);
            }
        }
        if r > 0 {
            let rest = grip.lerp(a, 0.32);
            limb(s, grip, rest, 0.055, 0.076, DYE[r]);
            let end = rest + x * (0.052 + 0.015 * r as f32);
            vane(s, rest, end + y * 0.069, y * 0.059, EDGE[r], WHITE);
            if matches!(r, 5 | 8 | 9 | 10) {
                arc(
                    s,
                    grip + x * 0.12,
                    x * 0.153,
                    y * 0.182,
                    [-0.02, 2.1],
                    0.026,
                    [EDGE[r], DYE[r]],
                );
            }
            if r >= 7 {
                star(
                    s,
                    end,
                    x * 0.062,
                    y * 0.091,
                    if r == 10 { ICE } else { EDGE[r] },
                );
            }
        }
        let bend = [
            0., 0.056, 0.096, 0.135, 0.17, 0.112, 0.15, 0.18, 0.21, 0.25, 0.30,
        ][k];
        let mid = a.lerp(b, 0.28) + x * bend;
        if k > 0 {
            let blade = if k >= 8 { WHITE } else { DYE[k] };
            let base = grip.lerp(a, 0.27);
            vane(s, base, mid, x * 0.059, blade, EDGE[k]);
            vane(s, mid, b, x * 0.063, blade, EDGE[k]);
            if k >= 3 {
                let spur = mid + x * 0.04 - y * 0.17;
                vane(s, mid, spur, x * 0.043, EDGE[k], WHITE);
            }
            if k >= 6 {
                arc(
                    s,
                    mid - x * 0.19,
                    x * 0.205,
                    y * 0.273,
                    [-1.55, 1.92],
                    0.035,
                    [EDGE[k], WHITE],
                );
            }
            if k >= 9 {
                arc(
                    s,
                    grip - x * 0.144,
                    x * 0.59,
                    y * 0.87,
                    [0.13, 1.56],
                    0.042,
                    [DYE[k], EDGE[k]],
                );
            }
            if k == 10 {
                arc(
                    s,
                    grip - x * 0.161,
                    x * 0.68,
                    y * 0.92,
                    [0.22, 1.74],
                    0.029,
                    [GOLD, WHITE],
                );
                vane(s, mid, mid + x * 0.10 + y * 0.284, x * 0.05, ICE, WHITE);
            }
        }
        if q > 0 {
            let rib = mid + x * 0.014 + z * 0.042;
            let rails = if q >= 7 { 2 } else { 1 };
            for i in 0..rails {
                let off = x * (0.037 * i as f32);
                let base = a + off + z * 0.039;
                let ridge = rib + off;
                limb(s, base, ridge, 0.025, 0.021, EDGE[q]);
                limb(s, ridge, b + off, 0.021, 0.009, EDGE[q]);
            }
            for i in 0..match q {
                1 | 5 | 9 => 3,
                3 | 7 | 10 => 2,
                _ => 1,
            } {
                let t = i as f32;
                let p = rib.lerp(b, 0.18 + t * 0.24);
                vane(
                    s,
                    p,
                    p + x * (0.067 + 0.009 * q as f32) + y * (0.105 - t * 0.018),
                    x * 0.034,
                    EDGE[q],
                    DYE[q],
                );
            }
        }

        // The string stays on the physical limb. Light travels on a separate
        // outer rail so it remains visible against every material and angle.
        let g = self.glow;
        if g == 0 && !charged {
            return;
        }
        let lit = if charged { 0xfffbd5 } else { self.light };
        let white = if charged { 0xffed86 } else { WHITE };
        let outer = mid + x * (if k >= 9 { 0.157 } else { 0.11 }) + z * 0.024;
        let point = tip + x * 0.05 + z * 0.039;
        let width = if charged { 0.033 } else { 0.021 };
        let flash_len = if flash { 0.32 } else { 0.095 };
        let phase = (tick.rem_euclid(42.)) as f32 / 42.;
        let jewel = point + y * 0.066;
        star(s, jewel, x * 0.079, y * 0.113, lit);
        if g >= 2 || charged {
            limb(s, point, b + x * 0.036 + z * 0.045, width, width, lit);
        }
        if g >= 3 || charged {
            limb(s, b + x * 0.036 + z * 0.045, outer, width, width, lit);
        }
        if g >= 4 || charged {
            limb(s, outer, grip + z * 0.065, width, width, lit);
        }
        if g >= 5 {
            star(
                s,
                grip + x * 0.112 + y * 0.092 + z * 0.065,
                x * 0.093,
                y * 0.075,
                lit,
            );
        }
        if g >= 6 {
            vane(
                s,
                outer,
                outer + x * 0.117 + y * 0.19,
                x * 0.049,
                lit,
                white,
            );
        }
        if g >= 7 || charged {
            limb(s, tip, nock, 0.014, 0.012, lit);
        }
        if g >= 8 {
            vane(s, nock, nock - x * 0.18 + y * 0.115, y * 0.05, lit, white);
        }
        if g >= 9 {
            vane(
                s,
                jewel,
                jewel - x * 0.166 + y * 0.081,
                y * 0.046,
                white,
                lit,
            );
        }
        if g >= 10 {
            limb(s, a + z * 0.075, b + z * 0.075, width, 0.01, lit);
        }
        if g >= 11 {
            vane(
                s,
                grip + x * 0.15,
                grip + x * (0.26 + flash_len) + y * 0.15,
                y * 0.037,
                white,
                lit,
            );
        }
        if g >= 12 {
            vane(s, nock, nock - x * 0.32 - y * 0.008, y * 0.03, lit, white);
        }
        if g >= 13 {
            arc(
                s,
                jewel + x * 0.046,
                x * 0.197,
                y * 0.14,
                [-0.8, 2.26],
                0.042,
                [lit, white],
            );
        }
        if g >= 14 {
            star(
                s,
                outer.lerp(point, phase) + z * 0.045,
                x * 0.104,
                y * 0.126,
                white,
            );
        }
        if g >= 15 {
            limb(
                s,
                outer + y * 0.042,
                outer + x * (0.123 + flash_len) + y * 0.006,
                0.03,
                0.004,
                lit,
            );
        }
        if g >= 16 {
            star(s, outer + x * 0.13 + y * 0.203, x * 0.107, y * 0.136, white);
        }
        if g >= 17 {
            arc(
                s,
                point + y * 0.01,
                x * 0.244,
                y * 0.21,
                [0.18, 2.54],
                0.022,
                [GOLD, white],
            );
        }
        if g >= 18 {
            for i in 0..3 {
                let t = (i as f32 + phase) * 0.32;
                let p = outer.lerp(jewel, t) + x * 0.096;
                vane(s, p, p + y * 0.10 - x * 0.036, x * 0.022, white, GOLD);
            }
        }
        if g >= 19 {
            limb(s, nock - x * 0.31, nock + y * 0.237, 0.012, 0.005, lit);
        }
        if g == 20 || charged {
            let a = if flash || charged { 0.13 } else { 0.43 };
            arc(
                s,
                grip - x * 0.245 + z * 0.075,
                x * 0.49,
                y * 0.682,
                [a, 1.95],
                if charged { 0.041 } else { 0.023 },
                [white, if charged { GOLD } else { ICE }],
            );
        }
    }
}
