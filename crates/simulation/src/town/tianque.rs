//! The upper archive and lower relay share a walkable plane. The stepped
//! paving, galleries and double roofs indicate levels without camera jumps.
use super::{Site, Town, at, buildings, landscape::slab, site, y};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(crate) const ARRIVAL: Vec2 = vec2(-5.8, -4.2);
pub(crate) const SITES: [Site; 16] = [
    site(
        -10.,
        48.,
        "栖霞客栈",
        "Cloud Inn",
        "可在掌柜处将归燕诀改绑栖霞客栈。",
    ),
    site(
        -7.3,
        -5.4,
        "迎云驿",
        "Cloud Relay",
        "案牍在驿正西侧。驿车往返四城，不改客栈。",
    ),
    site(
        2.,
        -52.,
        "掌牍阁",
        "Registry",
        "两份封关令，落款竟相差了整整十年。",
    ),
    site(
        -46.,
        -26.,
        "问剑坪",
        "Sword Terrace",
        "入坪演武，向东找教头重修气功。",
    ),
    site(
        -44.,
        -5.,
        "铸剑台",
        "Sword Forge",
        "残碑上的铁粉与守军的断剑同炉。",
    ),
    site(
        -42.,
        41.,
        "寄书亭",
        "Letter Kiosk",
        "一封寄往北溟的信，在云栈滞留了十年。",
    ),
    site(
        37.,
        -39.,
        "司星台",
        "Star Tower",
        "星官说，七星盘指的并非今夜的北辰。",
    ),
    site(45., -4., "云芝堂", "Cloud Pharmacy", "行前备齐九转还魂丹。"),
    site(48., 41., "飞舟埠", "Sky Pier", "云海之外的楼阁只是倒影。"),
    site(
        41.,
        -4.,
        "行商廊",
        "Cloud Market",
        "旧案的证人如今在此摆摊。",
    ),
    site(-55., -40., "北陵门", "Tomb Gate", "万剑冢    Lv.170～185"),
    site(
        51.,
        -43.,
        "东北廊",
        "Hall of Lamps",
        "九霄禁庭    Lv.180～195",
    ),
    site(-69., 0., "西栈门", "West Gate", "云栈古道    Lv.151～165"),
    site(77., 0., "东索桥", "East Bridge", "悬星群岛    Lv.160～175"),
    site(
        0.,
        -46.,
        "北天门",
        "Sky Gate",
        "天外秘境    野外    Lv.190～200",
    ),
    site(
        0.,
        9.,
        "天衡台",
        "Meridian",
        "向北上阶至掌牍阁，沿西街可达迎云驿。",
    ),
];
const EW: [f32; 5] = [-41., -26., 0., 40., 49.];
const NS: [f32; 5] = [-55., -45., 0., 43., 51.];
pub(crate) fn on_lane(p: Vec2) -> bool {
    EW.iter().any(|z| (p.y - z).abs() < 3.) || NS.iter().any(|x| (p.x - x).abs() < 3.)
}
pub(super) fn layout() -> Town {
    let mut t = Town::default();
    // Navigation, jumping and re-entry use one continuous walking surface.
    t.solid(at(4., 3.) - y(1.), 166., 1., 122.);
    for (p, axis, len) in [
        (at(4., -56.), Vec3::X, 164.),
        (at(4., 62.), Vec3::X, 164.),
        (at(-77., 3.), Vec3::Z, 118.),
        (at(85., 3.), Vec3::Z, 118.),
    ] {
        let size = axis * len + axis.zyx() * 1.8;
        t.solid(p, size.x, 5.2, size.z);
        let s = &mut t.ground;
        for (h, d, tint) in [
            (0.38, 0.76, 0x42636c),
            (0.86, 0.2, 0xcaa060),
            (1.54, 0.17, 0xe8d8bd),
        ] {
            s.block(p + y(h), size + y(d), tint);
        }
        for i in 0..=(len / 4.) as i32 {
            let foot = p + axis * (i as f32 * 4. - len * 0.5);
            s.taper(foot, foot + y(1.8), 0.38, 0.32, 6, 0x28717b);
            s.taper(foot + y(1.8), foot + y(2.2), 0.38, 0.04, 6, 0xe4b250);
            let cloud = foot + axis.zyx() * (if (p.x + p.z) > 0. { 6. } else { -6. });
            s.crown(cloud - y(2.), 3.8, [0xadc3cf, 0xbcdadf, 0xf4edda]);
        }
    }
    // The two papers are visible from the interaction point.
    let desk = at(-14., -5.8);
    t.solid(desk, 3., 1., 1.25);
    let s = &mut t.ground;
    s.block(desk + y(0.44), vec3(2.6, 0.88, 1.), 0x854137);
    s.block(desk + y(0.94), vec3(3., 0.12, 1.25), 0x512b36);
    for d in [-1., 1.] {
        let paper = desk + at(d * 0.59, 0.);
        s.block(paper + y(1.02), vec3(0.81, 0.04, 1.), 0xffe1a0);
        s.block(
            paper + at(0.2, 0.28) + y(1.05),
            vec3(0.18, 0.03, 0.22),
            0xb43629,
        );
        for i in 0..4 {
            s.block(
                paper + at(-0.29 + 0.14 * i as f32, -0.12) + y(1.05),
                vec3(0.036, 0.02, 0.52),
                0x4f4140,
            );
        }
    }
    // Broken bronze meridian above the central court.
    for i in 0..32 {
        if [6, 7, 18, 23, 24].contains(&i) {
            continue;
        }
        let point = |j: i32| {
            let a = j as f32 * TAU / 32.;
            at(2.54 * a.cos(), 9.) + y(3.95 + 2.54 * a.sin())
        };
        s.taper(
            point(i),
            point(i + 1),
            0.14,
            0.14,
            6,
            if i % 4 == 0 { 0xe9b44d } else { 0x2d6a72 },
        );
    }
    for d in [-1., 1.] {
        s.taper(
            at(d * 2.8, 9.),
            at(d * 2.54, 9.) + y(4.),
            0.34,
            0.17,
            7,
            0xa6633c,
        );
    }
    for d in [-1., 1.] {
        t.solid(at(d * 2.8, 9.), 0.55, 4., 0.55);
    }
    let s = &mut t.ground;
    slab(s, at(4., 3.) - y(0.1), 176., 129., 0xabcada);
    for i in -9..=10 {
        for j in -6..=7 {
            let p = at(i as f32 * 8., j as f32 * 8.);
            slab(
                s,
                p - y(0.08),
                7.98,
                7.98,
                if j < 0 { 0x719697 } else { 0x85ac99 },
            );
        }
    }
    for z in EW {
        slab(s, at(4., z) - y(0.06), 160., 6., 0xeee2c3);
        for d in [-2.85, 2.85] {
            slab(s, at(4., z + d) - y(0.054), 160., 0.19, 0xc08b47);
        }
    }
    for x in NS {
        slab(s, at(x, 3.) - y(0.04), 6., 116., 0xe5d7b7);
        for d in [-2.85, 2.85] {
            slab(s, at(x + d, 3.) - y(0.033), 0.19, 116., 0xb39359);
        }
    }
    // Staggered sandstone joints and small brass studs stay below the combat plane.
    for z in EW {
        for i in -37..=41 {
            let x = i as f32 * 2.;
            for j in -1..=1 {
                let pos = at(x + (j as f32).abs(), z + j as f32 * 1.8);
                let tint = [0xc7bea6, 0xd1c5a6, 0xbab597, 0xd2c4a5][(s.random() * 4.) as usize];
                slab(s, pos - y(0.051), 1.968, 1.77, tint);
            }
            for d in [-1., 1.] {
                slab(s, at(x, z + d * 2.84) - y(0.049), 0.28, 0.14, 0x5f5341);
            }
        }
    }
    for x in NS {
        for i in -25..=29 {
            for j in -1..=1 {
                let pos = at(x + j as f32 * 1.8, i as f32 * 2. + (j as f32).abs());
                let tint = [0xd2c8ab, 0xc9b898, 0xcfc4a4][(s.random() * 3.) as usize];
                slab(s, pos - y(0.03), 1.77, 1.963, tint);
            }
        }
    }
    for i in -37..=41 {
        for j in -27..=30 {
            let p = at(i as f32 * 2., j as f32 * 2.);
            if !on_lane(p.xz()) {
                let tint = if j < 0 {
                    [0x739794, 0x769f9a, 0x739193]
                } else {
                    [0x7aa28c, 0x84a08f, 0x83a997]
                };
                let choice = (s.random() * 3.) as usize;
                slab(s, p - y(0.072), 1.97, 1.97, tint[choice]);
            }
        }
    }
    for (x, z) in [
        (-13., -6.),
        (-5., -6.),
        (-16., 7.),
        (14., -7.),
        (18., 24.),
        (-18., 32.),
        (-57., 22.),
        (42., 16.),
        (55., -37.),
    ] {
        for _ in 0..54 {
            let a = s.random() * TAU;
            let r = s.random() * 4.8;
            let p = at(x + r * a.cos(), z + r * a.sin()) - y(0.017);
            let tip = at(a.sin(), a.cos()) * 0.13;
            s.up(
                [p - tip, p + tip, p + at(tip.z, -tip.x) * 0.82],
                if r > 2.3 { 0xe9aba3 } else { 0xe68684 },
            );
        }
    }
    for i in 0..12 {
        slab(
            s,
            at(0., -9. - i as f32 * 0.65) - y(0.02),
            10.,
            0.62,
            if i % 3 == 0 { 0xc59847 } else { 0xf4eed8 },
        );
    }
    for center in [at(0., 9.), at(-46., -26.)] {
        for (r, colour, h) in [
            (6.8, 0x436078, 0.017),
            (6.5, 0xe6bb6b, 0.014),
            (6.2, 0x6f9faa, 0.011),
            (5.7, 0xf3e6c9, 0.008),
        ] {
            s.taper(center - y(0.15), center - y(h), r, r, 12, colour);
        }
        for n in 0..12 {
            let a = n as f32 * TAU / 12.;
            let p = center + at(a.cos(), a.sin()) * 4.7;
            s.taper(p - y(0.04), p, 0.33, 0.32, 4, 0xb6813b);
        }
    }
    // Keep the gate, service desks and pharmacy clear on both approaches.
    for (x, z, w, d, n) in [
        (-11., -13., 13., 7., 2),
        (-11., 41., 12., 6., 2),
        (-35., -11., 10., 7., 1),
        (43., -12., 13., 7., 2),
        (34., -48., 11., 7., 2),
        (-35., 34., 10., 6., 1),
        (59., 34., 9., 6., 1),
        (-10., -51., 13., 7., 3),
        (13., -51., 12., 7., 2),
        (20., 16., 11., 8., 1),
        (-25., 18., 14., 8., 2),
        (66., -22., 10., 8., 2),
        (-67., 25., 10., 6., 2),
        (-34., -34., 10., 6., 1),
        (25., 32., 9., 7., 2),
    ] {
        t.house(x, z, w, d, if n > 1 { 0x245268 } else { 0x3a7476 }, n);
    }
    for (x, z, a) in [
        (-70., 0., FRAC_PI_2),
        (78., 0., FRAC_PI_2),
        (-55., -43., 0.),
        (51., -46., 0.),
        (0., -49., 0.),
        (-46., -31., 0.),
    ] {
        t.gatehouse(at(x, z), a);
    }
    for d in [-1., 1.] {
        for z in [-34., -19., -7., 5., 15., 26., 35., 45., 56.] {
            let p = at(4.5 * d, z);
            buildings::lamp(&mut t.ground, p + y(1.8), 1.);
            t.ground.taper(p, p + y(2.3), 0.18, 0.12, 6, 0x8e3a33);
            t.solid(p, 0.38, 2.3, 0.38);
        }
    }
    for (x, z) in [
        (-18., -6.),
        (11., -20.),
        (-18., -31.),
        (21., -33.),
        (64., -36.),
        (-58., -26.),
        (32., 9.),
        (11., 37.),
        (-56., 45.),
        (-65., 36.),
        (-25., -40.),
        (70., 27.),
        (-64., -18.),
        (-27., -18.),
        (-14., 8.),
        (12., -8.),
        (57., 11.),
        (26., -27.),
        (-51., 15.),
        (15., 55.),
        (-27., 54.),
    ] {
        let p = at(x, z);
        t.solid(p, 0.7, 3., 0.7);
        t.ground.taper(p, p + y(3.3), 0.34, 0.18, 7, 0x593748);
        for d in [-1., 0., 1.] {
            t.ground.crown(
                p + at(d * 1.15, 0.) + y(3.9 - d * d),
                1.65,
                [0xac536b, 0xf39c9f, 0xffd6ae],
            );
        }
    }
    t
}
