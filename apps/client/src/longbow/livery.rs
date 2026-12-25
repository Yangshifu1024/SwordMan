use super::*;
// Heads and tips, guards and grips, quivers and ribs, tails and limbs
// advance independently. Later themes replace the corresponding pieces.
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
    WOOD, 0xbe8149, 0xc67b44, 0x50bba8, 0xc44935, 0x315684, 0xcce4ef, 0x5cbedd, 0xe8c682, 0x8058c6,
    0xf1e2b3,
];
impl Livery {
    pub(super) fn new(p: &Progress) -> Self {
        let n = usize::from(p.look());
        let glow = p.glow();
        let light = [0x6cd8c9, 0x279ae5, 0xd5f1ff, 0x9b88ff, 0xffde88]
            [usize::from(glow.saturating_sub(1) / 4)];
        Self {
            head: n.div_ceil(4),
            guard: (n + 2) / 4,
            quiver: (n + 1) / 4,
            coat: n / 4,
            glow,
            light,
        }
    }
    pub(super) fn dress(self, s: &mut Stonework, face: Vec3, chest: Vec3, hips: Vec3, tube: Vec3) {
        let (h, b, q, k) = (self.head, self.guard, self.quiver, self.coat);
        let crown = face + Vec3::Y * 0.22;
        if h > 0 {
            let feather = match h {
                1 | 3 | 5 => 0.25,
                6 => 0.05,
                _ => 0.14,
            };
            for side in [-1., 1.] {
                let root = crown + vec3(0., -0.024, side * 0.095);
                let tip = root + vec3(-0.08, feather, side * if h >= 7 { 0.145 } else { 0.03 });
                limb(
                    s,
                    root,
                    tip,
                    if h == 6 { 0.115 } else { 0.068 },
                    0.009,
                    if h == 1 { WHITE } else { DYE[h] },
                );
                if h >= 8 {
                    limb(
                        s,
                        tip,
                        tip + vec3(0.035, 0.056, -0.07 * side),
                        0.026,
                        0.006,
                        GOLD,
                    );
                }
                if matches!(h, 2 | 4 | 6) {
                    limb(
                        s,
                        root,
                        root + vec3(-0.34, -0.175, 0.),
                        0.048,
                        0.022,
                        DYE[h],
                    );
                }
            }
        }
        limb(
            s,
            hips + vec3(0., 0.024, 0.195),
            hips + vec3(-0.22, -0.23, 0.255),
            0.036,
            0.02,
            0xd23e29,
        );
        for side in [-1., 1.] {
            if b > 0 && (side < 0. || b > 3) {
                let plate = chest + vec3(0., 0.01, 0.23 * side);
                for i in 0..=b % 3 {
                    let p = plate + vec3(0., -0.044 * i as f32, 0.041 * side * i as f32);
                    s.taper(p, p + Vec3::Y * 0.078, 0.143, 0.09, 6, DYE[b]);
                }
                if b >= 5 {
                    limb(s, plate, chest + vec3(0.2, -0.19, 0.), 0.075, 0.043, DYE[b]);
                }
            }
            if k > 0 {
                let a = hips + vec3(-0.12, 0., 0.104 * side);
                let end = a + vec3(
                    -0.155 - 0.019 * k as f32,
                    -0.29 - 0.06 * (k % 3) as f32,
                    side * 0.118,
                );
                limb(s, a, end, 0.126, 0.089, DYE[k]);
                limb(
                    s,
                    end,
                    end + vec3(-0.06, -0.05, side * 0.028),
                    0.091,
                    0.012,
                    if k >= 8 { GOLD } else { INDIGO },
                );
                if matches!(k, 3 | 6 | 7 | 9 | 10) {
                    let collar = chest + vec3(-0.07, 0.068, 0.166 * side);
                    limb(
                        s,
                        collar,
                        a + vec3(-0.24, 0.09, side * 0.04),
                        0.12,
                        0.062,
                        if k == 6 { WHITE } else { DYE[k] },
                    );
                }
            }
        }
        if q > 0 {
            let bottom = hips + vec3(-0.19, 0., -0.16);
            let n = if q == 7 { 2 } else { 1 };
            for i in 0..n {
                let offset = Vec3::X * (i as f32 * -0.142);
                s.taper(
                    bottom + offset,
                    tube + offset,
                    0.108,
                    0.154,
                    if q == 4 || q >= 8 { 4 } else { 7 },
                    DYE[q],
                );
            }
            if matches!(q, 3 | 6 | 9 | 10) {
                for i in -2..=2 {
                    let root = tube + vec3(0., 0.05, i as f32 * 0.055);
                    limb(
                        s,
                        root,
                        root + vec3(-0.06, 0.21 + (i + 2) as f32 * 0.032, i as f32 * 0.055),
                        0.043,
                        0.012,
                        WHITE,
                    );
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bow(
        self,
        s: &mut Stonework,
        points: [Vec3; 5],
        sign: f32,
        tick: u64,
        charged: bool,
        flash: bool,
    ) {
        let [grip, a, b, tip, nock] = points;
        let h = self.head;
        let bright = if charged { 0xfffbc8 } else { self.light };
        if h > 0 {
            let hook = tip
                + vec3(
                    0.065 + 0.012 * (h % 4) as f32,
                    sign * (0.02 + 0.008 * h as f32),
                    0.,
                );
            limb(s, b, hook, 0.041, 0.012, DYE[h]);
            if h >= 7 {
                limb(
                    s,
                    hook,
                    hook + vec3(0.055, -0.068 * sign, 0.),
                    0.023,
                    0.004,
                    GOLD,
                );
            }
        }
        if self.guard > 0 {
            let rest = grip.lerp(a, 0.24);
            limb(s, grip, rest, 0.048, 0.068, DYE[self.guard]);
            limb(
                s,
                rest,
                rest + vec3(0.04 + 0.006 * self.guard as f32, 0., 0.),
                0.043,
                0.012,
                GOLD,
            );
        }
        if self.quiver > 0 {
            for off in if self.quiver >= 7 {
                &[-0.039, 0.039][..]
            } else {
                &[0.][..]
            } {
                let v = vec3(0.047, 0., *off);
                limb(s, a + v, b + v, 0.024, 0.011, DYE[self.quiver]);
            }
        }
        if self.coat > 0 {
            let off = vec3(0.045 + 0.018 * (self.coat % 4) as f32, 0., 0.);
            let mid = grip.lerp(b, 0.64) + off + Vec3::X * 0.115;
            limb(s, grip, mid, 0.04, 0.04, DYE[self.coat]);
            limb(s, mid, b, 0.04, 0.02, DYE[self.coat]);
        }
        let g = self.glow;
        if g > 0 || charged {
            let offset = vec3(0.028, 0., 0.042);
            let r = if charged { 0.032 } else { 0.016 };
            limb(
                s,
                tip + offset,
                tip.lerp(b, if g >= 2 { 1. } else { 0.35 }) + offset,
                r * 1.4,
                r,
                bright,
            );
            if g >= 3 || charged {
                limb(
                    s,
                    b + offset,
                    b.lerp(a, if g >= 4 || charged { 1. } else { 0.5 }) + offset,
                    r,
                    r,
                    bright,
                );
            }
            if g >= 4 || charged {
                limb(s, a + offset, grip + offset, r, r, bright);
            }
            if g >= 5 {
                s.block(
                    grip + vec3(0.069, sign * 0.09, 0.01),
                    Vec3::splat(0.045),
                    bright,
                );
            }
            if g >= 6 {
                limb(s, a + offset * 2., b, 0.013, 0.005, bright);
            }
            if g >= 7 || charged {
                limb(s, tip, nock, 0.012, 0.009, bright);
            }
            if g >= 8 {
                s.block(nock + Vec3::Y * sign * 0.024, Vec3::splat(0.041), bright);
            }
            if g >= 9 {
                s.block(tip, Vec3::splat(0.047), WHITE);
            }
            if g >= 10 {
                limb(s, a - offset, b - offset, r, r, bright);
            }
            if g >= 11 {
                let p = grip.lerp(a, 0.45);
                limb(
                    s,
                    p,
                    p + Vec3::X * if flash { 0.25 } else { 0.04 },
                    0.023,
                    0.006,
                    bright,
                );
            }
            if g >= 12 {
                limb(s, nock, nock - Vec3::X * 0.098, r, 0.003, bright);
            }
            if g >= 13 {
                limb(s, b, tip + Vec3::X * 0.092, 0.033, 0.005, bright);
            }
            if g >= 14 {
                let phase = (tick % 36) as f32 / 36.;
                let p = a.lerp(b, phase) + offset;
                limb(s, p, p + vec3(-0.018, 0.08 * sign, 0.), 0.029, 0.006, WHITE);
            }
            if g >= 15 {
                limb(
                    s,
                    b + offset,
                    b + vec3(if flash { 0.3 } else { 0.066 }, 0.036 * sign, 0.),
                    0.018,
                    0.004,
                    bright,
                );
            }
            if g >= 16 {
                s.block(a + offset, Vec3::splat(0.056), WHITE);
            }
            if g >= 17 {
                limb(s, tip, tip + vec3(0.125, -sign * 0.044, 0.), r, 0.005, GOLD);
            }
            if g >= 18 {
                for i in 0..3 {
                    let p = a.lerp(b, i as f32 / 3.) + 2. * offset;
                    limb(s, p, p + Vec3::Y * sign * 0.055, r, r, WHITE);
                }
            }
            if g >= 19 {
                limb(
                    s,
                    nock,
                    nock + vec3(0.1, sign * 0.044, 0.),
                    0.018,
                    0.005,
                    bright,
                );
            }
            if g >= 20 {
                limb(
                    s,
                    grip.lerp(a, 0.5),
                    b.lerp(nock, if flash { 0.43 } else { 0.22 }),
                    r,
                    0.008,
                    bright,
                );
            }
        }
    }
}
