use super::*;
use crate::town::{
    buildings::{lamp, roof},
    props::crate_box,
};

const WOOD: u32 = 0x703930;
const BRASS: u32 = 0xe2a449;
const INK: u32 = 0x1b323e;
const TILE: u32 = 0x24716b;

pub(super) fn reeds(s: &mut Stonework, p: Vec3) {
    for i in 0..12 {
        let foot = p + polar(i as f32 * 2.4) * (0.14 + s.random() * 0.55) - y(0.09);
        let tip = foot + vec3(0.16 + s.random() * 0.2, 0.44 + s.random() * 0.38, -0.08);
        s.taper(
            foot,
            tip,
            0.055,
            0.012,
            3,
            [0x6e8e43, 0xa8ab52, 0x86a768][i % 3],
        );
        if i % 3 == 0 {
            s.taper(
                tip - y(0.06),
                tip + vec3(0.14, 0.24, -0.06),
                0.095,
                0.025,
                5,
                0xffefca,
            );
        }
    }
}

fn river(s: &mut Stonework, p: Vec3, w: f32, d: f32) {
    let (nx, nz) = ((w / 4.).ceil() as i32, (d / 4.).ceil() as i32);
    let point = |i, j| {
        p + at(
            w * (i as f32 / nx as f32 - 0.5),
            d * (j as f32 / nz as f32 - 0.5),
        ) - y(0.066)
    };
    for i in 0..nx {
        for j in 0..nz {
            let a = point(i, j);
            let b = point(i + 1, j + 1);
            let shade = [0x299093, 0x298b8a, 0x298688][(s.random() * 3.) as usize];
            s.up([a, point(i, j + 1), b], shade);
            s.up([a, b, point(i + 1, j)], 0x2a9390);
            for k in 0..4 {
                let q =
                    a + at(
                        (b.x - a.x) * s.random() * 0.64,
                        (b.z - a.z) * s.random() * 0.96,
                    ) + y(0.007);
                let end = q + at(0.3 + s.random() * 0.94, 0.08);
                s.up(
                    [q, end, q + at(0.29, 0.14)],
                    if k == 0 { 0x9adbc9 } else { 0x4db2af },
                );
            }
        }
    }
}

fn tree(s: &mut Stonework, p: Vec3, h: f32, gold: bool) {
    let lean = polar(p.x * 0.56 + p.z * 2.7);
    let fork = p + lean * h * 0.049 + y(h * 0.42);
    let top = p + y(h * 0.88);
    s.taper(p - y(0.15), fork, 0.33, 0.19, 7, 0x543831);
    s.taper(fork, top, 0.2, 0.09, 6, 0x754837);
    for i in 0..4 {
        let dir = polar(i as f32 * TAU * 0.25 + p.z);
        s.taper(
            p + dir * 0.57 - y(0.1),
            p + y(0.45),
            0.126,
            0.21,
            4,
            0x533630,
        );
    }
    if gold {
        for i in 0..7 {
            let dir = polar(i as f32 * 2.4);
            let q = fork + (dir * 0.245 + y(0.1 + i as f32 * 0.042)) * h;
            s.taper(fork, q, 0.135, 0.065, 5, WOOD);
            let foliage = if i % 3 == 0 {
                [0x974227, 0xcc5b2f, 0xef8428]
            } else {
                [0xc45d1f, 0xed9322, 0xffc52c]
            };
            s.crown(q, h * 0.25, foliage);
        }
        s.crown(top, h * 0.27, [0xd87919, 0xffaf1b, 0xffd545]);
        for _ in 0..24 {
            let q = p + polar(s.random() * TAU) * (0.68 + s.random() * 2.);
            s.up([q, q + at(0.15, 0.03), q + at(0.06, 0.18)], 0xdb9821);
        }
    } else {
        for (i, c) in [0x194d48, 0x205d51, 0x2e745b, 0x498962]
            .into_iter()
            .enumerate()
        {
            let base = fork + y(h * (i as f32 * 0.144 - 0.06));
            let r = h * (0.295 - i as f32 * 0.052);
            let middle = base + lean * r * 0.12;
            s.taper(middle - y(0.2), middle, r * 0.59, r, 8, 0x164944);
            s.taper(middle, middle + y(h * 0.24), r, 0.045, 8, c);
        }
    }
}

fn outcrop(s: &mut Stonework, p: Vec3, w: f32, h: f32, gorge: bool, crystal: bool) {
    let stone = if gorge {
        [0x28253e, 0x3b3755, 0x494667]
    } else {
        [0x4b565d, 0x637071, 0x839394]
    };
    for i in 0..4 {
        let dir = polar(i as f32 * 2.39 + p.x);
        let r = w * if i == 0 { 0.56 } else { 0.32 };
        let q = p + dir * (w * if i == 0 { 0. } else { 0.37 });
        let peak = q + y(h * [1., 0.61, 0.31, 0.44][i]) + dir * r * 0.22;
        let edge = peak.lerp(q, 0.15);
        s.taper(q - y(0.19), edge, r, r * 0.78, 6, stone[i % 2]);
        s.taper(edge, peak, r * 0.78, r * 0.51, 6, stone[2]);
        if crystal {
            let shard = q + dir * r * 0.83;
            let tip = shard + y(h * (0.23 + i as f32 * 0.12)) + dir * r * 0.73;
            s.taper(shard, tip, r * 0.34, r * 0.21, 5, 0x137390);
            s.taper(
                tip,
                tip + y(0.69) + dir * 0.26,
                r * 0.21,
                0.009,
                5,
                0x69dfdb,
            );
        }
    }
}

fn flag(s: &mut Stonework, p: Vec3, h: f32, cloth: u32) {
    s.taper(p - y(0.14), p + y(h), 0.112, 0.07, 6, WOOD);
    s.taper(p + y(h), p + y(h + 0.41), 0.148, 0.014, 5, BRASS);
    s.block(p + vec3(0.35, h - 0.19, 0.), vec3(1.43, 0.09, 0.083), WOOD);
    // A folded silk pennant, with unequal tails below the border.
    for i in 0..6 {
        let vertex = |j: usize, v: f32| {
            p + vec3(
                0.08 + j as f32 * 0.15,
                h - 0.17 - v,
                0.055 * (j as f32 * 1.6).sin() + v * 0.16,
            )
        };
        for (top, bot, c) in [
            (0., 0.1, BRASS),
            (0.1, 1.11, cloth),
            (1.11, 1.17, BRASS),
            (1.17, 1.3 + (i % 3) as f32 * 0.12, cloth),
        ] {
            let corners = [
                vertex(i, top),
                vertex(i, bot),
                vertex(i + 1, bot),
                vertex(i + 1, top),
            ];
            for side in [-1., 1.] {
                s.quad(corners, side, c);
            }
        }
    }
}

fn pillar(s: &mut Stonework, p: Vec3, w: f32, h: f32, gorge: bool) {
    let metal = if gorge { 0x67d3d4 } else { BRASS };
    s.block(
        p + y(0.5 * h),
        vec3(w * 0.69, h, w * 0.69),
        if gorge { 0x3f3b54 } else { 0x9e3d2e },
    );
    for (height, width, thickness, color) in [
        (0.28, 1.31, 0.74, 0x636e75),
        (0.69, 1.14, 0.13, metal),
        (h - 0.72, 1., 0.14, metal),
        (h - 0.29, 1.34, 0.28, INK),
        (h - 0.14, 1.42, 0.07, metal),
    ] {
        s.block(p + y(height), vec3(width * w, thickness, width * w), color);
    }
    s.taper(
        p + y(h - 0.11),
        p + y(h + 0.45),
        w,
        0.05,
        4,
        if gorge { 0x27667c } else { TILE },
    );
    if !gorge {
        let side = -p.x.signum();
        s.block(
            p + vec3(0.45 * side, h - 0.37, 0.),
            vec3(1.59, 0.14, 0.2),
            WOOD,
        );
        lamp(s, p + vec3(1.04 * side, h - 1.11, 0.), 1.12);
    }
}

// Alternating red fabric panels and bamboo ribs on the broken tea wagon.
fn cart(s: &mut Stonework, p: Vec3) {
    let tilt = Quat::from_rotation_z(-0.49);
    let corner = |x: f32, h: f32, z: f32| p + y(0.51) + tilt * vec3(x, h, z);
    for sign in [-1., 1.] {
        let foot = corner(0.69 * sign, 0., 0.74);
        s.taper(
            p + at(0.74 * sign, 2.06) - y(0.05),
            foot,
            0.072,
            0.095,
            5,
            WOOD,
        );
        for z in [-1.1, 0.86] {
            s.taper(
                corner(0.78 * sign, -0.21, z),
                corner(0.78 * sign, 0.88, z),
                0.08,
                0.06,
                5,
                WOOD,
            );
        }
    }
    for i in 0..7 {
        s.block(
            corner((i as f32 - 3.) * 0.24, 0., -0.11),
            vec3(0.234, 0.19, 2.18),
            0xa96539,
        );
    }
    let arch = |i: usize, z: f32| {
        let angle = i as f32 * TAU / 16.;
        corner(angle.cos() * 0.92, 0.79 + angle.sin() * 0.61, z)
    };
    for i in 0..8 {
        for (a, b, c) in [
            (-1.29, -1.21, BRASS),
            (-1.21, -0.52, 0xb34021),
            (-0.52, -0.42, 0x823222),
            (-0.42, 0.47, 0xd65725),
            (0.47, 0.55, BRASS),
        ] {
            s.quad(
                [arch(i, a), arch(i + 1, a), arch(i + 1, b), arch(i, b)],
                1.,
                c,
            );
        }
    }
    crate_box(s, p + at(-0.21, 0.82) + y(0.58), 0.66);
    let hub = p + at(-1.66, -0.38) + y(0.04);
    s.ring(hub, 0.68, 0.13, 14, 0x663423);
    s.ring(hub + y(0.007), 0.64, 0.041, 14, 0xd39348);
    s.taper(hub - y(0.12), hub + y(0.16), 0.17, 0.15, 8, WOOD);
    for i in 0..10 {
        let dir = polar(i as f32 * TAU / 10.);
        let w = at(-dir.z, dir.x) * 0.038;
        s.quad(
            [hub - w, hub + w, hub + w + dir * 0.61, hub - w + dir * 0.61],
            1.,
            WOOD,
        );
        let q = p + at(-1.82 + s.random() * 2., 1.78 + s.random() * 1.24);
        s.block(q, vec3(0.27, 0.18, 0.14), 0x936042);
    }
}

fn shelter(s: &mut Stonework, p: Vec3, w: f32, d: f32, h: f32, arch: bool) {
    s.block(p + y(0.06), vec3(w, 0.27, d), 0x707975);
    let eaves = h - 0.74;
    for side in [-1., 1.] {
        let post = p + at((w * 0.5 - 0.18) * side, 0.);
        for end in [-1., 1.] {
            let q = post + at(0., end * (d * 0.5 - 0.16));
            s.block(q + y(eaves * 0.5), vec3(0.21, eaves, 0.21), WOOD);
            s.block(q + y(0.29), vec3(0.34, 0.64, 0.34), 0x636f71);
            s.block(q + y(0.65), vec3(0.29, 0.1, 0.29), BRASS);
        }
        lamp(
            s,
            post + vec3(-side * 0.21, eaves - 0.62, d * 0.5 + 0.23),
            0.83,
        );
        if !arch {
            for row in 0..(d / 2.6).ceil() as i32 {
                let q = p + at(side * (w * 0.5 - 0.76), row as f32 * 2.6 + 1.15 - d * 0.5);
                crate_box(s, q + y(0.21), 1.06);
            }
        }
    }
    if arch {
        s.block(p + y(1.58), vec3(w - 0.48, 2.28, 0.22), 0x9e5e35);
        for i in -2..=2 {
            let q = p + vec3(i as f32 * 0.67, 1.53 + i as f32 * 0.04, 0.14);
            s.block(q, vec3(0.5, 1.34, 0.04), 0xe9ce9b);
            s.block(
                q + vec3(0.11, -0.42, 0.04),
                vec3(0.15, 0.15, 0.05),
                0xb7482c,
            );
        }
    } else {
        s.block(p + y(0.53), vec3(1.93, 0.68, 0.86), 0x9b5d3c);
        for i in -1..=1 {
            let q = p + at(i as f32 * 0.44, 0.) + y(0.87);
            s.taper(q, q + y(0.17), 0.097, 0.201, 8, 0xc0e1cc);
            s.taper(q + y(0.17), q + y(0.178), 0.16, 0.16, 8, 0x7c4020);
        }
    }
    s.block(p + y(eaves - 0.13), vec3(w, 0.25, d), WOOD);
    if d > w {
        for sign in [-1., 1.] {
            roof(
                s,
                p + at(0., sign * d * 0.244) + y(eaves),
                w + 1.26,
                d * 0.5 + 0.85,
                0.9,
                TILE,
            );
        }
    } else {
        roof(s, p + y(eaves), w + 1.26, d + 1.04, 0.81, TILE);
    }
}

// Joined cross-sections give the pack horse a continuous chest, neck and muzzle.
fn horse(s: &mut Stonework, p: Vec3) {
    let bay = if p.x < 5. { 0x94543a } else { 0x63382a };
    let sections = [
        (-0.93, 0.95, 0.09, 0.13),
        (-0.67, 0.96, 0.39, 0.38),
        (-0.22, 0.91, 0.34, 0.31),
        (0.31, 0.94, 0.36, 0.39),
        (0.55, 1.14, 0.24, 0.31),
        (0.68, 1.41, 0.21, 0.36),
        (0.88, 1.51, 0.213, 0.22),
        (1.16, 1.33, 0.144, 0.16),
        (1.22, 1.31, 0.11, 0.079),
    ];
    let point = |(z, h, r, v), i| {
        let a = i as f32 * TAU / 8.;
        p + vec3(a.cos() * r, h + a.sin() * v, z)
    };
    for (k, pair) in sections.windows(2).enumerate() {
        for i in 0..8 {
            let c = match (k, i) {
                (7, _) | (4 | 5, 1 | 2) => 0x34262a,
                (2, 0..=3) => 0xb52e22,
                (_, 5 | 6) => 0x553027,
                _ => bay,
            };
            s.quad(
                [
                    point(pair[0], i),
                    point(pair[0], i + 1),
                    point(pair[1], i + 1),
                    point(pair[1], i),
                ],
                1.,
                c,
            );
        }
    }
    s.block(p + vec3(0., 1.32, 1.21), vec3(0.2, 0.15, 0.05), 0x302626);
    s.block(p + y(1.27), vec3(0.54, 0.19, 0.53), 0x49322a);
    for side in [-1., 1.] {
        for leg in [-1., 1.] {
            let ankle = p + vec3(side * 0.23, 0.15, 0.51 * leg + 0.064 * side);
            let knee = ankle + vec3(0., 0.33, 0.076 * leg);
            s.taper(ankle - y(0.22), ankle, 0.091, 0.069, 6, 0x2f2527);
            s.taper(ankle, knee, 0.056, 0.078, 6, 0x50302a);
            s.taper(knee, knee + y(0.45), 0.07, 0.151, 6, bay);
        }
        let ear = p + vec3(side * 0.13, 1.66, 0.74);
        s.taper(
            ear,
            ear + vec3(0.038 * side, 0.23, 0.045),
            0.068,
            0.014,
            5,
            bay,
        );
        s.block(
            p + vec3(side * 0.196, 1.54, 0.93),
            Vec3::splat(0.053),
            0x1e1720,
        );
        s.block(
            p + vec3(side * 0.334, 0.99, 0.06),
            vec3(0.08, 0.48, 0.52),
            0x9c271d,
        );
        s.block(
            p + vec3(side * 0.336, 0.79, 0.06),
            vec3(0.084, 0.043, 0.56),
            BRASS,
        );
    }
    let tail = p + vec3(0., 0.86, -1.);
    s.taper(tail, p + vec3(0., 1.18, -0.74), 0.091, 0.13, 6, 0x36252a);
    s.taper(tail - y(0.57), tail, 0.128, 0.093, 6, 0x32222a);
}

fn ferry(s: &mut Stonework, p: Vec3) {
    for i in 0..24 {
        let t = (i as f32 - 11.5) / 12.;
        let q = p + vec3(0., 0.12 + t.powi(4) * 0.48, t * 3.24);
        let span = (1. - t * t * 0.82) * 1.2;
        s.block(
            q,
            vec3(2. * span, 0.55, 0.27),
            if i % 2 == 0 { 0x895134 } else { 0xa3693d },
        );
        for sign in [-1., 1.] {
            s.block(
                q + vec3(sign * (span - 0.04), 0.35, 0.),
                vec3(0.13, 0.27, 0.29),
                WOOD,
            );
        }
    }
    for i in 0..10 {
        let sheet = |j, z| {
            let a = TAU * j as f32 / 20.;
            p + vec3(a.cos() * 1.06, 0.58 + 1.08 * a.sin(), z)
        };
        let tin = if i % 3 == 0 { 0x243640 } else { 0x3d4a55 };
        s.quad(
            [
                sheet(i, -1.48),
                sheet(i + 1, -1.48),
                sheet(i + 1, 1.),
                sheet(i, 1.),
            ],
            1.,
            tin,
        );
    }
    crate_box(s, p + vec3(0.14, 0.46, 1.56), 0.68);
    lamp(s, p + vec3(-0.15, 1.08, 1.08), 0.65);
    flag(s, p + at(-0.57, -1.72), 2.83, 0x9c281e);
}

fn kiln(s: &mut Stonework, p: Vec3) {
    for (base, top, r, end, c) in [
        (-0.16, 0.34, 2.44, 2.27, 0x534d43),
        (0.34, 1.36, 2.19, 2.06, 0x905741),
        (1.36, 2.61, 2.06, 0.96, 0x9e6751),
        (2.61, 3.44, 0.94, 0.72, 0x674339),
        (3.44, 3.62, 0.88, 0.86, 0x443439),
        (3.62, 3.63, 0.64, 0.61, 0x27252a),
    ] {
        s.taper(p + y(base), p + y(top), r, end, 10, c);
    }
    s.block(p + vec3(0., 0.71, 2.04), vec3(1.23, 1.54, 0.39), 0x392c2b);
    s.block(p + vec3(0., 0.52, 2.25), vec3(0.93, 0.37, 0.06), 0xbd4019);
    for i in -1..=1 {
        let q = p + vec3(i as f32 * 0.22, 0.44, 2.31);
        s.taper(q, q + vec3(0.13, 0.47, -0.03), 0.135, 0.02, 4, 0xff9b28);
    }
    for i in 0..5 {
        let q = p + at(1.6 + (i % 2) as f32 * 0.33, 1.3 + (i / 2) as f32 * 0.33);
        s.taper(q, q + y(0.89), 0.196, 0.182, 6, WOOD);
        s.taper(q + y(0.89), q + y(0.91), 0.16, 0.16, 6, 0xc69453);
    }
}

pub(super) fn draw(s: &mut Stonework, lot: Lot, region: Region) {
    let p = at(lot.center.x, lot.center.y);
    let (w, d, h) = (lot.size.x, lot.size.y, lot.height);
    let gorge = region == Region::Gorge;
    let cloth = match region {
        Region::Chama => 0xad3722,
        Region::Pine => 0xd47731,
        Region::Reed => 0x256589,
        Region::Gorge => 0x663451,
        Region::Canyon => 0x214f86,
        Region::Dunes => 0x457c79,
        Region::Sun => 0x9e3824,
        Region::Frost => 0x4a8078,
        Region::Lake => 0x9e542f,
        Region::Mine => 0xb67937,
        Region::Ridge => 0x9e3655,
        Region::Palace => 0x4a90ac,
        Region::Skyway => 0x247568,
        Region::Stars => 0x53397a,
        Region::Tombs => 0x453358,
        Region::Citadel => 0x9e2142,
        Region::Empyrean => 0x2c798b,
    };
    match lot.kind {
        Crystal | Tablet | Wall | Pillar
            if matches!(
                region,
                Region::Stars | Region::Tombs | Region::Citadel | Region::Empyrean
            ) =>
        {
            plateau::monument(s, region, p, w, h)
        }
        SnowFir | IceShard | Brazier | MineLift | BronzeBells | Watchtower => {
            north::draw(s, lot, region)
        }
        Water if region == Region::Dunes => dunes::pool(s, p, w, d),
        Water if region.city() == crate::scene::Scene::Tianque => plateau::clouds(s, p, w, d),
        Water => river(s, p, w, d),
        Palm => dunes::palm(s, p, h),
        Sluice => sun::sluice(s, p, w, d, h),
        SunColumn => sun::column(s, p, w, h),
        WaterJar => canyon::vessel(s, p, h),
        Pine | Gold => tree(s, p, h, lot.kind == Gold),
        Rock | Crystal | Stone => outcrop(s, p, w, h, gorge, lot.kind == Crystal),
        Tablet => super::gorge::tablet(s, p, w, d, h),
        Tea => {
            s.block(p + y(0.09), vec3(w, 0.34, d), 0x74745d);
            for i in 0..9 {
                let t = (i as f32 - 4.) * 0.25;
                let q = p + vec3(t * (w * 0.5 - 0.49), 0.51, 0.24 - t * t * 0.48);
                s.crown(q, 0.86, [0x354e24, 0x628229, 0x8fa737]);
                s.crown(
                    q + vec3(-0.13, 0.28, 0.18),
                    0.49,
                    [0x698c2c, 0x9ebd38, 0xbed352],
                );
            }
        }
        Terrace => {
            s.block(p + y(h * 0.5 - 0.11), vec3(w, h, d), 0x73776d);
            for i in -2..=2 {
                s.block(
                    p + vec3(i as f32 * w / 5., h - 0.09, 0.),
                    vec3(w / 5. - 0.026, 0.17, d),
                    0xb7b58d,
                );
            }
            crate_box(s, p + y(h) + at(-2., 1.), 0.94);
            crate_box(s, p + y(h) + at(-3., 1.), 0.79);
        }
        Steps => {
            for i in 0..18 {
                let tread = h * (i as f32 + 0.5) / 18.;
                let q = p + vec3(0., tread * 0.5 - 0.05, d * ((i as f32 + 0.5) / 18. - 0.5));
                s.block(
                    q,
                    vec3(w, tread + 0.1, d / 18. - 0.01),
                    [0x989984, 0xa9ae93, 0xb6b298][i % 3],
                );
            }
        }
        Cart => cart(s, p),
        Cargo => {
            crate_box(s, p, h * 0.93);
            if h > 1. {
                crate_box(s, p + at(0.49, 0.47) + y(0.06), 0.61);
            }
        }
        Shed | Arch => shelter(s, p, w, d, h, lot.kind == Arch),
        Flag => flag(s, p, h, cloth),
        Wall => {
            s.block(p + y(0.18), vec3(w, 0.52, d), 0x72665a);
            for i in 0..24 {
                let q = p + at(w * ((i as f32 + 0.5) / 24. - 0.5), 0.);
                s.block(
                    q + y(0.89),
                    vec3(w / 24. - 0.04, h - 0.14, d * 0.6),
                    [0x964e30, 0x914931, 0x723827][i % 3],
                );
            }
            for height in [0.59, h] {
                s.block(p + y(height), vec3(w, 0.13, d), INK);
            }
        }
        Kiln => kiln(s, p),
        Horse => horse(s, p),
        Pillar => pillar(s, p, w, h, gorge),
        Ferry => ferry(s, p),
        Cliff if region == Region::Dunes => dunes::ridge(s, p, w, d, h),
        Cliff => structures::cliff(s, p, w, d, h, region),
        Timber => structures::timber(s, p, w, d, h),
        RampUp | RampDown | Deck if region == Region::Canyon => canyon::platform(s, p, lot),
        RampUp | RampDown | Deck => structures::walkway(s, p, lot),
        Railing => structures::rail(s, p, d, h),
        Reeds => reeds(s, p),
    }
}
