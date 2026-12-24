//! Northern relay fortress. Local X points east and local Z south. Snow and
//! compacted tracks are strictly visual; the walking surface stays level.
use super::{Motion, Site, Stonework, Town, at, buildings, landscape::slab, polar, props, site, y};
use crate::quests::Quest;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(crate) const STATION: Vec2 = vec2(-7.3, -5.4);
pub(crate) const ARRIVAL: Vec2 = vec2(-5.8, -4.2);

pub(crate) const SITES: [Site; 16] = [
    site(
        -10.,
        48.,
        "松灯客栈",
        "Pine Lantern Inn",
        "客栈   ·   柴火尚足。若想把归燕诀改到北溟，就同掌柜登记。",
    ),
    site(
        STATION.x,
        STATION.y,
        "归雁驿",
        "Wild Goose Relay",
        "驿路   ·   军驿停信，客车照发。柜外的三封空袋始终没人敢动。",
    ),
    site(
        2.,
        -51.,
        "烽火台",
        "Signal Tower",
        "军报   ·   烽燧朝南，关外望来的旗影却是倒着的。",
    ),
    site(
        -46.,
        -26.,
        "鸣雪校场",
        "Snow Drill Court",
        "校场   ·   过门演武，找教头重修气功。",
    ),
    site(
        -45.,
        -5.,
        "铁作房",
        "Ironworks",
        "锻炉   ·   关外矿井送来的断剑，炉号早被人磨去了。",
    ),
    site(
        -42.,
        40.,
        "候猎棚",
        "Hunter's Shelter",
        "猎记   ·   寒松林积雪深，只有辙痕不肯被风埋没。",
    ),
    site(
        37.,
        -39.,
        "文案房",
        "Archive",
        "案头   ·   铸印的铜羽有正反，铸铃的铜片却只听声。",
    ),
    site(
        46.,
        -4.,
        "炉边药堂",
        "Hearth Apothecary",
        "药庐   ·   九转还魂丹按气血上限回复，出门前记得选定快捷药。",
    ),
    site(
        48.,
        41.,
        "冰埠",
        "Ice Landing",
        "渔记   ·   从东埠去冰镜湖，冰眼旁的鱼篓总有铜屑。",
    ),
    site(
        41.,
        -3.,
        "军需市",
        "Quartermaster",
        "市集   ·   斥候把军旗卷在货架旁，等着有人看出其中的错处。",
    ),
    site(
        -55.,
        -40.,
        "矿道",
        "Mine Tunnel",
        "西北矿道   ·   断剑矿窟，建议 Lv.120～135。",
    ),
    site(
        51.,
        -43.,
        "关隧",
        "Palace Tunnel",
        "东北关隧   ·   玄冰地宫，建议 Lv.140～150。",
    ),
    site(
        -69.,
        0.,
        "松关",
        "Pine Gate",
        "西门   ·   寒松林，建议 Lv.101～115。",
    ),
    site(
        77.,
        0.,
        "东埠",
        "Lake Gate",
        "东埠   ·   冰镜湖，建议 Lv.110～125。",
    ),
    site(
        0.,
        -46.,
        "烽道",
        "Ridge Pass",
        "北坡   ·   伏龙雪岭，建议 Lv.130～145。",
    ),
    site(
        0.,
        9.,
        "飞羽坪",
        "Feather Court",
        "石刻   ·   雪下是驿卒拼成的铜羽，尖端指向北烽。",
    ),
];

const WALL: u32 = 0x496276;
const BLUE: u32 = 0x1f3c50;
const INK: u32 = 0x172e40;
const SNOW: u32 = 0xd2e5ef;
const FROST: u32 = 0xa9c8d9;
const RED: u32 = 0x953931;
const BRASS: u32 = 0xe1a75e;
const WOOD: u32 = 0x54343a;
const GLOW: u32 = 0xffc269;

pub(super) fn layout() -> Town {
    let mut t = Town::default();
    ground(&mut t);
    ramparts(&mut t);
    gate_crests(&mut t.ground);
    for (x, z, w, tint) in [
        (-10., -11.8, 13., RED),
        (-11., 41., 14., 0xb66532),
        (-44., -33., 12., 0x405279),
        (-46., -12., 11., 0xc15429),
        (-42., 34., 11., 0x487467),
        (36., -46., 11., 0x316692),
        (45., -11.6, 16., 0x287a77),
        (49., 34., 13., 0x396b90),
    ] {
        house(&mut t, at(x, z), w, tint, true);
    }
    for (i, (x, z)) in [
        (-65., -43.),
        (-63., -32.),
        (-66., -12.),
        (-57., -12.),
        (-34., -12.),
        (-13., -45.),
        (-13., -33.),
        (12., -46.),
        (12., -33.),
        (13., -12.),
        (38., -32.),
        (63., -44.),
        (69., -31.),
        (64., -12.),
        (-64., 11.),
        (-47., 11.),
        (-34., 11.),
        (-12., 11.),
        (14., 11.),
        (35., 11.),
        (48., 11.),
        (64., 11.),
        (-65., 34.),
        (-55., 34.),
        (-32., 34.),
        (-59., 54.),
        (-37., 54.),
        (-26., 54.),
        (12., 34.),
        (12., 54.),
        (35., 34.),
        (66., 34.),
        (61., 54.),
        (73., 54.),
    ]
    .into_iter()
    .enumerate()
    {
        house(
            &mut t,
            at(x, z),
            7.4 + (i % 3) as f32 * 0.56,
            [BLUE, WOOD, RED][i % 3],
            false,
        );
    }
    for (i, (x, z)) in [
        (-4., -8.5),
        (-17.8, -6.),
        (4.7, -9.),
        (-4.9, 6.5),
        (6.1, 12.),
        (-6., 16.),
        (6., -28.),
        (-5.6, -35.),
        (5.2, 48.),
        (-5., 44.),
        (-19., 43.),
        (-19., 54.),
        (-31., -31.),
        (-51., -34.),
        (-60., -5.),
        (-34., -5.),
        (-61., -30.),
        (-68., 6.),
        (-56., 18.),
        (-62., 40.),
        (-47., 46.),
        (-36., 44.),
        (-29., 17.),
        (-18., 13.),
        (17., 6.),
        (20., -16.),
        (29., -40.),
        (44., -31.),
        (33., -6.),
        (65., -5.),
        (55., 7.),
        (69., 8.),
        (69., 40.),
        (43., 38.),
        (42., 48.),
        (20., 32.),
        (20., 45.),
        (61., 26.),
        (18., -45.),
        (58., -42.),
    ]
    .into_iter()
    .enumerate()
    {
        pine(&mut t, at(x, z), 3.6 + (i % 5) as f32 * 0.65);
    }
    furnish(&mut t);
    t
}

// The compass and the snow paving share the same road axes and widths.
const LANES: [(bool, &[f32]); 2] = [
    (true, &[-69., -55., -24., 0., 26., 51., 77.]),
    (false, &[-40., -23., 0., 24., 41., 49.]),
];

fn lane_width(lane: f32) -> f32 {
    if lane == 0. { 8. } else { 4. }
}

pub(crate) fn on_lane(p: Vec2) -> bool {
    LANES.iter().any(|&(vertical, lanes)| {
        let cross = if vertical { p.x } else { p.y };
        lanes
            .iter()
            .any(|&lane| (cross - lane).abs() <= lane_width(lane) * 0.5)
    })
}

fn ground(t: &mut Town) {
    t.solid(at(4., 3.) - y(1.), 166., 1., 122.);
    let s = &mut t.ground;
    slab(s, -y(1.1), 372., 310., 0x809dac);
    slab(s, at(4., 3.) - y(0.075), 166., 122., 0xb8cedb);
    for i in 0..490 {
        let p = at(-76. + 159. * s.random(), -54. + 114. * s.random()) - y(0.07);
        let v = polar(s.random() * TAU) * (0.4 + s.random() * 1.8);
        s.up(
            [p - v, p + v, p + v.zyx() * 0.45],
            [FROST, 0xc6dae4, 0xb1cad9][i % 3],
        );
    }
    // A packed-snow highway with slate strips and brass lane markers.
    for (vertical, lanes) in LANES {
        for &lane in lanes {
            let length = if vertical { 116 } else { 160 };
            let width = lane_width(lane);
            let o = if vertical {
                at(lane, 3.) - y(0.046)
            } else {
                at(4., lane) - y(0.026)
            };
            let (a, b) = if vertical {
                (Vec3::Z, Vec3::X)
            } else {
                (Vec3::X, Vec3::Z)
            };
            let mut tile = |p: Vec3, l: f32, w: f32, c: u32| {
                let size = a * l + b * w;
                slab(s, p, size.x, size.z, c);
            };
            tile(o, length as f32, width, 0x647f92);
            for i in 0..length / 2 {
                let p = o + a * (i * 2 + 1 - length / 2) as f32 + y(0.005);
                for n in 0..width as usize {
                    tile(
                        p + b * (n as f32 + 0.5 - width * 0.5),
                        1.97,
                        0.982,
                        [0x93adbb, 0x91a6b4, 0x849cab, 0x8da5b4][(i as usize * 7 + n * 3) % 4],
                    );
                }
                for sign in [-1., 1.] {
                    tile(
                        p + b * sign * (width * 0.5 - 0.24) + y(0.004),
                        1.97,
                        0.102,
                        if i % 6 == 0 { BRASS } else { SNOW },
                    );
                }
            }
        }
    }
    let o = -y(0.01);
    s.ring(o, 5.1, 0.22, 48, BLUE);
    s.ring(o, 4.7, 0.11, 48, BRASS);
    for i in 0..6 {
        let a = polar(i as f32 * TAU / 6.);
        let b = at(a.z, -a.x);
        let q = o + a * 1.6;
        s.up([q - b * 0.46, q + b * 0.46, o + a * 4.5], BLUE);
        s.up([o, q - b * 0.45, q + b * 0.45], BRASS);
    }
    for i in 0..50 {
        let d = polar(i as f32 * TAU / 50.);
        let a = at(104. * d.x, 83. * d.z) - y(3.);
        let h = 10. + (i * 17 % 9) as f32;
        let b = a + y(h) + d * 2.;
        s.taper(a, b, 14., 0.9, 6, WALL);
        s.taper(
            a.lerp(b, 0.55),
            b + y(0.6),
            7.9,
            0.27,
            6,
            [SNOW, FROST, 0xbdd6de][i % 3],
        );
    }
}

// A swept roof with broad patches of drifted snow. Exposed dark tile ribs
// keep the eave readable against the white ground from the overhead camera.
fn roof(s: &mut Stonework, o: Vec3, w: f32, d: f32) {
    let p = |u: f32, v: f32| {
        o + vec3(
            u * (w * 0.5 - (1. - v.abs()) * d * 0.23),
            (1. - v.abs()).powi(2) * d * 0.22 + u.powi(6) * (0.16 + 0.48 * v.abs()),
            v * d * 0.5,
        )
    };
    for i in 0..14_i32 {
        let a = i as f32 / 7. - 1.;
        let b = (i + 1) as f32 / 7. - 1.;
        for j in -4..4_i32 {
            let v = j as f32 / 4.;
            let q = v + 0.25;
            let tint = if (i + j * 3).rem_euclid(11) == 0 || i == 0 || i == 13 {
                WALL
            } else {
                [FROST, SNOW, 0xe1eef4, 0xc5dce8][(i + 2 * j + 8) as usize % 4]
            };
            s.quad([p(a, v), p(a, q), p(b, q), p(b, v)], 1., tint);
        }
        for dir in [-1., 1.] {
            let (u, v) = (p(a, dir), p(b, dir));
            s.quad([u, v, v - y(0.26), u - y(0.26)], -dir, BLUE);
            s.quad(
                [u - y(0.26), v - y(0.26), v - y(0.32), u - y(0.32)],
                -dir,
                BRASS,
            );
        }
    }
    for sign in [-1., 1.] {
        let middle = o + at(sign * w * 0.37, 0.);
        for k in -4..4 {
            let u = p(sign, k as f32 / 4.);
            let v = p(sign, (k + 1) as f32 / 4.);
            s.up([u, v, middle], BLUE);
        }
        let tip = p(sign, 0.);
        s.taper(
            tip,
            tip + y(0.5) + at(sign * 0.19, 0.),
            0.18,
            0.03,
            5,
            BRASS,
        );
    }
    s.block(o + y(d * 0.22 + 0.12), vec3(w - 0.4 * d, 0.27, 0.37), INK);
    s.block(o + y(d * 0.22 + 0.31), vec3(w - 0.4 * d, 0.14, 0.41), SNOW);
}

fn house(t: &mut Town, pos: Vec3, w: f32, trim: u32, shop: bool) {
    let mut s = Stonework::default();
    let h = if shop { 4.6 } else { 3.2 };
    let d = if shop { 6.4 } else { 5.6 };
    let z = d * 0.5 + 0.04;
    s.block(
        y(h * 0.5),
        vec3(w, h, d),
        if shop { 0x8e6551 } else { 0x647886 },
    );
    for (a, b, size, c) in [
        (0.32, 0.65, 0.39, WALL),
        (0.7, 0.13, 0.43, FROST),
        (h - 0.47, 0.52, 0.31, trim),
        (h - 0.09, 0.21, 0.91, INK),
    ] {
        s.block(y(a), vec3(w + size, b, d + size), c);
    }
    for side in [-1., 1.] {
        for x in [1.23, w * 0.5 - 0.17] {
            let o = at(x * side, z);
            s.block(o + y(h / 2.), vec3(0.32, h, 0.33), WOOD);
            for k in [0.55, h - 0.55] {
                s.block(o + y(k), vec3(0.36, 0.105, 0.39), BRASS);
            }
        }
        let door = at(0.54 * side, z);
        s.block(door + y(1.32), vec3(1.06, 2.64, 0.21), INK);
        for j in 0..4 {
            s.block(
                door + vec3((j as f32 - 1.5) * 0.24, 1.27, 0.11),
                vec3(0.22, 2.45, 0.03),
                trim,
            );
        }
        s.block(
            door + vec3(-0.29 * side, 1.18, 0.17),
            vec3(0.14, 0.18, 0.1),
            BRASS,
        );
        let window = vec3(side * w * 0.31, 1.86, z + 0.1);
        let width = w * 0.28;
        s.block(window, vec3(width, 1.43, 0.13), GLOW);
        for i in -3..=3 {
            s.block(
                window + at(width * i as f32 / 6., 0.09),
                vec3(0.08, 1.54, 0.08),
                WOOD,
            );
        }
        for j in [-0.71, -0.34, 0.34, 0.71] {
            s.block(
                window + vec3(0., j, 0.098),
                vec3(width + 0.15, 0.096, 0.08),
                WOOD,
            );
        }
        s.block(
            window + vec3(0., -0.81, 0.12),
            vec3(width + 0.3, 0.14, 0.41),
            FROST,
        );
        if shop {
            let q = vec3(side * (w / 2. - 0.51), 2.77, z + 0.94);
            buildings::lamp(&mut s, q, 1.);
            s.block(q + vec3(0., 1., -0.29), vec3(0.23, 0.23, 1.8), WOOD);
        }
    }
    if shop {
        let sign = vec3(0., 3.2, z + 0.19);
        s.block(sign, vec3(3.4, 0.98, 0.17), BRASS);
        s.block(sign + at(0., 0.1), vec3(3.25, 0.81, 0.1), BLUE);
        for x in [-0.87, 0., 0.87] {
            let c = sign + at(x, 0.17);
            let (u, v) = (Vec3::X * 0.22, y(0.29));
            s.quad([c - u, c - v, c + u, c + v], 1., GLOW);
        }
    }
    roof(&mut s, y(h + 0.25), w + 2.6, d + 2.7);
    t.solid(pos, w + 0.33, h, d + 0.39);
    t.piece(s, pos, 0., vec3(w + 2.8, h + 2.8, d + 3.));
}

fn pine(t: &mut Town, pos: Vec3, h: f32) {
    let mut s = Stonework::default();
    s.taper(Vec3::ZERO, y(0.83 * h), 0.28, 0.095, 6, WOOD);
    for i in 0..4 {
        let r = h * (0.294 - i as f32 * 0.043);
        let o = y(h * (0.22 + i as f32 * 0.158));
        let peak = o + y(0.32 * h);
        s.taper(
            o,
            peak,
            r,
            0.04,
            7,
            [0x113a45, 0x194952, 0x175159, 0x236461][i],
        );
        s.taper(
            o + y(h * 0.054) + at(0.035, 0.),
            peak + y(h * 0.036),
            r * 0.93,
            0.042,
            7,
            if i == 3 { SNOW } else { FROST },
        );
    }
    t.solid(pos, 0.52, h * 0.89, 0.52);
    t.piece(s, pos, 0., vec3(h * 0.62, h, h * 0.62));
}

// Emblems lie flush with the transfer circles, facing the fixed camera.
// They stay visible when the roof between the camera and actor fades.
fn gate_crests(s: &mut Stonework) {
    use crate::scene::Region::{Frost, Lake, Mine, Palace, Ridge};
    for (r, color) in [
        (Frost, 0x20625b),
        (Lake, 0x4a82a0),
        (Mine, 0x925531),
        (Ridge, RED),
        (Palace, 0x4c5376),
    ] {
        let pos = r.gate();
        let center = at(pos.x, pos.y);
        s.ring(center, 1.84, 0.134, 24, BRASS);
        for i in 0..24 {
            let edge = |k: i32| center + polar(k as f32 * TAU / 24.) * 1.76;
            s.up([center, edge(i), edge(i + 1)], color);
        }
        let p = |x, z| center + vec3(x, 0.015, z);
        match r {
            Frost => {
                slab(s, p(0., 0.), 0.119, 2.2, GLOW);
                for i in 0..3 {
                    let z = i as f32 * 0.52 - 0.37;
                    let w = 0.68 + i as f32 * 0.18;
                    s.up([p(-w, z), p(0., z - 0.77), p(w, z)], SNOW);
                }
            }
            Lake => {
                for i in 0..6 {
                    let a = polar(i as f32 * TAU / 6.);
                    let b = at(a.z, -a.x);
                    let q = p(0., 0.);
                    s.up(
                        [q, q + a * 1.31 + b * 0.087, q + a * 1.31 - b * 0.087],
                        SNOW,
                    );
                    for dir in [-1., 1.] {
                        s.up(
                            [q + a * 0.39, q + a * 0.72, q + a * 1.09 + b * dir * 0.51],
                            SNOW,
                        );
                    }
                }
            }
            Mine => {
                s.quad(
                    [
                        p(-1.17, -0.68),
                        p(-0.77, 0.41),
                        p(0.77, 0.41),
                        p(1.17, -0.68),
                    ],
                    1.,
                    SNOW,
                );
                for dir in [-1., 1.] {
                    s.ring(p(0.58 * dir, 0.768), 0.22, 0.12, 9, GLOW);
                }
            }
            Ridge => {
                slab(s, p(-0.66, 0.), 0.154, 2.38, GLOW);
                s.up([p(-0.56, -1.03), p(-0.56, 0.554), p(1.22, -0.375)], SNOW);
            }
            Palace => {
                s.quad(
                    [p(-0.57, -0.76), p(-0.9, 0.41), p(0.9, 0.41), p(0.57, -0.76)],
                    1.,
                    GLOW,
                );
                slab(s, p(0., 0.53), 2.14, 0.18, SNOW);
                s.ring(p(0., 0.93), 0.192, 0.136, 9, GLOW);
                s.ring(p(0., -1.01), 0.204, 0.118, 9, SNOW);
            }
            _ => unreachable!(),
        }
    }
}

fn ramparts(t: &mut Town) {
    // Four retaining walls close the extent of the floor. Every transfer gate
    // stands inside the perimeter, leaving its landing clear for both directions.
    for (o, l, axis) in [
        (at(4., -56.), 164., Vec3::X),
        (at(4., 62.), 164., Vec3::X),
        (at(-77., 3.), 118., Vec3::Z),
        (at(85., 3.), 118., Vec3::Z),
    ] {
        let size = axis * l + axis.zyx() * 2.8;
        t.solid(o, size.x, 5.2, size.z);
        let s = &mut t.ground;
        s.block(o + y(2.1), size + y(4.2), WALL);
        s.block(o + y(4.1), size + y(0.21) + at(0.47, 0.47), INK);
        s.block(o + y(4.34), size + y(0.27) + at(0.6, 0.6), FROST);
        for i in 0..l as usize / 3 {
            let a = o + axis * (i as f32 * 3. + 1.43 - l * 0.5);
            s.block(a + y(4.94), vec3(1.62, 1.01, 1.62), BLUE);
            s.block(a + y(5.52), vec3(1.76, 0.19, 1.76), SNOW);
        }
    }
    for (x, z, turn, tint) in [
        (-73., 0., FRAC_PI_2, 0x20625b),
        (81., 0., -FRAC_PI_2, 0x4a82a0),
        (-55., -46., 0., 0x925531),
        (0., -50., 0., RED),
        (51., -49., 0., 0x4c5376),
    ] {
        let o = at(x, z);
        let mut s = Stonework::default();
        for side in [-1., 1.] {
            let q = at(side * 4.1, 0.);
            s.block(q + y(2.6), vec3(2., 5.2, 2.4), WALL);
            s.block(q + y(0.62), vec3(2.26, 1.24, 2.62), BLUE);
            s.block(q + y(3.2) + at(0., 1.25), vec3(1.42, 3.5, 0.14), tint);
            s.block(q + y(1.7) + at(0., 1.35), vec3(1.39, 0.11, 0.09), BRASS);
            buildings::lamp(&mut s, q + vec3(-side * 1.46, 3.5, 0.), 1.2);
            let foot = o + if turn == 0. { q } else { q.zyx() };
            t.solid(foot, 2.5, 5.2, 2.5);
        }
        s.block(y(4.95), vec3(10.6, 1.02, 2.58), WOOD);
        s.block(y(4.57), vec3(11., 0.15, 2.68), BRASS);
        s.block(vec3(0., 4.9, 1.34), vec3(3.4, 0.82, 0.11), tint);
        roof(&mut s, y(5.6), 12., 4.8);
        t.piece(s, o, turn, vec3(12., 7.5, 5.));
    }
    for (x, z) in [
        (-72., -51.),
        (-72., 56.),
        (80., 56.),
        (80., -51.),
        (-9., -50.),
        (9., -50.),
    ] {
        let o = at(x, z);
        let mut s = Stonework::default();
        for (h, w, b, c) in [
            (2.5, 6.4, 5., BLUE),
            (5., 6.9, 0.27, FROST),
            (6.8, 4.9, 3.3, RED),
            (6.9, 5.1, 1.58, GLOW),
        ] {
            s.block(y(h), vec3(w, b, w), c);
        }
        for i in -2..=2 {
            for side in [-1., 1.] {
                let q = vec3(i as f32 * 1.15, 6.8, side * 2.58);
                s.block(q, vec3(0.23, 3.52, 0.23), WOOD);
                s.block(q.zyx(), vec3(0.23, 3.52, 0.23), WOOD);
            }
        }
        roof(&mut s, y(8.4), 8.1, 7.7);
        t.solid(o, 6.41, 10., 6.41);
        t.piece(s, o, 0., vec3(8.2, 10.7, 7.8));
    }
}

fn furnish(t: &mut Town) {
    // Three open, empty leather courier bags, each with a red wax seal. The
    // investigation point is on the south side of the counter, at (-14,-4).
    for (index, (x, z)) in [
        (-14., -5.42),
        (45.3, -6.1),
        (40.6, -6.2),
        (-42., 38.),
        (46., 38.5),
        (36., -41.8),
    ]
    .into_iter()
    .enumerate()
    {
        let o = at(x, z);
        let mut s = Stonework::default();
        s.block(y(0.47), vec3(3.4, 0.93, 1.04), WOOD);
        s.block(y(0.97), vec3(3.62, 0.13, 1.17), 0xad7752);
        s.block(
            vec3(0., 0.61, 0.55),
            vec3(3.25, 0.44, 0.07),
            [RED, 0x187063, BLUE][index % 3],
        );
        for i in -1..=1 {
            let p = vec3(i as f32 * 0.98, 1.04, 0.);
            if index == 0 {
                s.block(p + y(0.07), vec3(0.79, 0.14, 0.63), 0xb58c58);
                s.block(p + y(0.15), vec3(0.68, 0.05, 0.47), INK);
                s.block(p + vec3(0., 0.18, -0.33), vec3(0.78, 0.32, 0.08), BRASS);
                s.taper(
                    p + at(0., 0.29),
                    p + at(0., 0.29) + y(0.19),
                    0.09,
                    0.12,
                    7,
                    RED,
                );
            } else {
                s.taper(
                    p,
                    p + y(0.39),
                    0.22,
                    0.32,
                    8,
                    if index == 1 { 0x39767b } else { 0x825449 },
                );
                s.taper(p + y(0.39), p + y(0.48), 0.33, 0.27, 8, BRASS);
                s.crown(p + y(0.48), 0.25, [RED, GLOW, SNOW]);
            }
        }
        t.piece(s, o, 0., vec3(3.62, 1.72, 1.17));
        t.solid(o, 3.62, 1.31, 1.17);
    }
    for (x, z) in [
        (-18., -4.),
        (-4.4, 14.),
        (-4.5, 47.),
        (4.5, 43.),
        (-4.8, -16.),
        (4.8, -16.),
        (49., -5.),
        (56., -37.),
        (-61., -37.),
        (-36., -24.),
        (-48., -5.),
        (40., 39.),
        (-53., 41.),
    ] {
        let p = at(x, z);
        let mut s = Stonework::default();
        props::lightpost(&mut s, Vec3::ZERO, if x > 0. { -1. } else { 1. });
        t.piece(s, p, 0., vec3(1.96, 3.53, 1.));
        t.solid(p, 0.45, 3.46, 0.45);
    }
    for (x, z) in [
        (-11., -5.),
        (51., -6.),
        (-50., 37.),
        (-55., -7.),
        (57., 36.),
        (-27., -32.),
    ] {
        let p = at(x, z);
        for i in -1..=1 {
            props::crate_box(&mut t.ground, p + at(i as f32 * 1.02, 0.), 0.96);
        }
        props::crate_box(&mut t.ground, p + y(0.97), 0.76);
        t.solid(p, 3., 1.43, 1.);
    }
    for (x, z) in [
        (-41., -6.),
        (35., -5.),
        (-15., 46.),
        (9., -46.),
        (-9., -46.),
    ] {
        let o = at(x, z);
        for (a, b, r, v, c) in [
            (0., 0.29, 0.91, 0.72, WALL),
            (0.3, 1.07, 0.45, 0.51, INK),
            (1., 1.55, 0.62, 0.89, WOOD),
            (1.55, 1.65, 0.9, 0.93, BRASS),
        ] {
            t.ground.taper(o + y(a), o + y(b), r, v, 8, c);
        }
        t.solid(o, 1.61, 1.75, 1.61);
        for i in 0..5 {
            let p = polar(i as f32 * 2.4);
            let mut s = Stonework::default();
            s.taper(
                Vec3::ZERO,
                y(0.47 + 0.13 * i as f32) + p * 0.17,
                0.28,
                0.021,
                5,
                if i % 2 == 0 { 0xff7314 } else { GLOW },
            );
            t.moving(s, o + y(1.61) + p * 0.35, Motion::Pulse(i as f32 * 1.2));
        }
    }
    for (i, (x, z, l, name, level)) in [
        (-3., -2., 1.2, "雁生", 103),
        (13., -2., 2.1, "姜遥", 109),
        (-30., 1.7, 1.1, "鲁元", 107),
        (53., -2., 1.8, "迟晚", 116),
        (-10., 51., 2.6, "柳娘", 106),
        (-33., -23., 1.6, "段衡", 118),
        (32., -40., 1.2, "翁良", 121),
        (-36., 39., 2.3, "林绣", 107),
        (51., 42., 1.6, "芦梢", 115),
        (1.2, -34., 1.5, "裴甲", 137),
    ]
    .into_iter()
    .enumerate()
    {
        t.resident(at(x, z), i, l, super::Townsperson { name, level });
    }
}

#[derive(Component)]
struct Signal(Quest);
pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, build_signals)
        .add_systems(Update, light_signals);
}

fn build_signals(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    finishes: Res<super::occlusion::Finishes>,
) {
    let scene = crate::scene::Scene::Beiming;
    let mut show = |quest, offset: Vec3, s: Stonework| {
        cmd.spawn((
            Signal(quest),
            Mesh3d(meshes.add(s.finish())),
            MeshMaterial3d(finishes.solid(scene).clone()),
            Transform::from_translation(scene.origin() + offset),
            Visibility::Hidden,
        ));
    };
    let mut lamp = Stonework::default();
    lamp.block(y(1.33), vec3(0.12, 2.65, 0.12), WOOD);
    lamp.block(vec3(0.41, 2.64, 0.), vec3(0.96, 0.12, 0.14), BRASS);
    buildings::lamp(&mut lamp, vec3(0.8, 1.62, 0.), 1.13);
    show(Quest::SnowTracks, vec3(-43.58, 1.04, 38.), lamp);

    let mut seal = Stonework::default();
    seal.block(y(0.74), vec3(1.35, 1.48, 0.15), INK);
    seal.block(vec3(0., 0.74, 0.114), vec3(0.068, 1.19, 0.089), BRASS);
    for side in [-1., 1.] {
        for i in 0..3 {
            let base = vec3(0., 0.169 + i as f32 * 0.29, 0.157);
            seal.quad(
                [
                    base,
                    base + vec3(side * 0.44, 0.34, 0.),
                    base + vec3(side * 0.44, 0.53, 0.),
                    base + y(0.164),
                ],
                side,
                BRASS,
            );
        }
    }
    show(Quest::MirrorSeal, vec3(47.31, 1.04, 38.83), seal);

    let mut flags = Stonework::default();
    for side in [-1., 1.] {
        let pole = at(side * 2.81, 0.);
        flags.block(pole + y(1.53), vec3(0.12, 3.06, 0.12), INK);
        flags.block(pole + y(3.17), vec3(0.193, 0.193, 0.193), BRASS);
        for (i, w) in [1.11, 0.94, 0.77, 0.59, 0.4].into_iter().enumerate() {
            let p = pole + vec3(-side * w * 0.5, 2.89 - i as f32 * 0.257, 0.);
            flags.block(p, vec3(w, 0.259, 0.087), if i == 1 { BRASS } else { RED });
        }
    }
    show(Quest::Beacons, vec3(0., 5.79, -48.82), flags);
    for x in [-9., 9.] {
        let mut s = Stonework::default();
        for i in 0..8 {
            let d = polar(i as f32 * 2.4);
            s.taper(
                d * 0.87,
                d * 0.36 + y(2.8 + (i % 3) as f32),
                0.66,
                0.027,
                6,
                if i % 2 == 0 { 0xff5211 } else { 0xffb126 },
            );
        }
        show(Quest::NorthernFire, vec3(x, 10.2, -50.), s);
    }
}

fn light_signals(
    time: Res<Time>,
    actor: Query<(&super::Visit, &crate::quests::Quests), With<crate::character::LocalPlayer>>,
    mut lights: Query<(&Signal, &mut Transform, &mut Visibility)>,
) {
    let current = actor
        .single()
        .ok()
        .filter(|(v, _)| v.scene == crate::scene::Scene::Beiming);
    for (signal, mut tr, mut vis) in &mut lights {
        let lit = current.is_some_and(|(_, q)| {
            q.stage(signal.0, signal.0.details().level) == crate::quests::Stage::Done
        });
        vis.set_if_neq(if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if lit && signal.0 == Quest::NorthernFire {
            tr.scale.y = 0.96 + 0.17 * (time.elapsed_secs() * 7. + tr.translation.x).sin();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{quests::Npc, scene::Scene};
    #[test]
    fn northern_stops_do_not_block_the_courier_desk_court_or_pharmacy() {
        use crate::{auto::navigation::passable, scene::Region};
        let route = |points: &[Vec2]| {
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(passable(Scene::Beiming, a, b), "blocked from {a} to {b}");
            }
        };
        assert!(!crate::town::navigation_blocks(Scene::Beiming).is_empty());
        assert!(ARRIVAL.distance(STATION) < 2.2);
        for site in SITES {
            assert!(passable(Scene::Beiming, site.p, site.p), "{}", site.name);
        }
        for npc in Npc::ALL {
            assert!(Scene::Beiming.gate_at(npc.position()).is_none(), "{npc:?}");
            assert!(
                passable(Scene::Beiming, npc.position(), npc.position()),
                "{npc:?}"
            );
        }
        route(&[STATION, ARRIVAL, Vec2::ZERO]);
        route(&[vec2(-14., 0.), vec2(-14., -4.)]);
        route(&[Region::Frost.gate(), Region::Lake.gate()]);
        route(&[
            super::super::SPAWN,
            Region::Ridge.gate(),
            vec2(0., -52.6),
            Npc::Keeper.position(),
        ]);
        route(&[super::super::SPAWN, vec2(-10.2, 49.), Npc::Inn.position()]);
        for npc in [Npc::Smith, Npc::Herbalist, Npc::Trader] {
            route(&[vec2(npc.position().x, 0.), npc.position()]);
        }
        for (x, gate) in [(-24., Region::Mine), (26., Region::Palace)] {
            route(&[
                vec2(x, 0.),
                vec2(x, -23.),
                vec2(gate.gate().x, -23.),
                gate.gate(),
            ]);
        }
        route(&[vec2(-24., -23.), vec2(-46., -23.), super::super::COURT]);
        route(&[vec2(-24., -23.), vec2(-37.2, -23.), Npc::Coach.position()]);
        route(&[vec2(51., -40.), vec2(37.3, -40.), Npc::Ink.position()]);
        for (x, npc) in [(-24., Npc::Granny), (26., Npc::Boatman)] {
            route(&[vec2(x, 0.), vec2(x, 41.), npc.position()]);
        }
    }
}
