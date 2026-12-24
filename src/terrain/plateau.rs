//! Fourth chapter. Two crossings have the exact widths of the physical
//! openings. Each road branches before the gap and rejoins before the court.
use super::{Camp, Channel, Kind, Plan, Region, Stonework, at, y};
use crate::wild::Kind::*;
use bevy::prelude::*;

pub(super) const GAP: Channel = Channel {
    north: 96.,
    south: 112.,
    bridge: (-24., 10.),
    ford: (24., 9.),
};
macro_rules! mountain {
    ($name:ident, $x:expr,$side:expr, [$low:expr,$mid:expr,$high:expr],
     [$front:ident,$guard:ident,$ranged:ident,$officer:ident],
     [$gate:literal,$left:literal,$right:literal,$far:literal]
     $(,$boss:ident)?) => {
        pub(super) const $name: Plan = {
            const ROAD:&[Vec2]=&[
                vec2(0.,0.),vec2(0.,13.),vec2(0.,36.),vec2($x,62.),
                vec2($x,86.),vec2($x,122.),vec2(0.,152.),vec2(0.,185.),
                vec2(0.,222.),vec2(0.,240.)];
            const OUTER:&[Vec2]=&[ROAD[3],vec2(-$x,62.),vec2(-$x,86.),
                vec2(-$x,122.),vec2($side,152.),vec2($side,185.),ROAD[7]];
            const SPUR:&[Vec2]=&[ROAD[2],vec2(-$side,36.),vec2(-$side,62.),ROAD[3]];
            Plan{
                roads:&[(ROAD,8.),(OUTER,6.6),(SPUR,5.8)],
                stops:&[("天阙城",vec2(0.,8.)),($gate,ROAD[1]),($left,ROAD[3]),
                    ($right,ROAD[5]),($officer.name(),OUTER[4]),($far,ROAD[7]),
                    $(($boss.name(),ROAD[8]),)?],
                camps:&[
                    Camp::new(ROAD[2],$low,6,&[$front,$guard]),
                    Camp::new(SPUR[1],$low+1,6,&[$ranged,$guard]),
                    Camp::new(SPUR[2],$low+2,6,&[$front,$guard]),
                    Camp::new(ROAD[3],$low+3,6,&[$guard,$ranged]),
                    Camp::new(OUTER[1],$mid-2,6,&[$guard,$front]),
                    Camp::new(ROAD[4],$mid-1,6,&[$front,$ranged]),
                    Camp::new(OUTER[2],$mid,6,&[$front,$guard,$ranged]),
                    Camp::new(ROAD[5],$mid,7,&[$front,$guard,$ranged]),
                    Camp::new(OUTER[3],$mid+1,6,&[$guard,$ranged]),
                    Camp::new(ROAD[6],$high-2,7,&[$front,$guard,$ranged]),
                    Camp::new(OUTER[4],$high,1,&[$officer]),
                    Camp::new(OUTER[5],$high-1,7,&[$front,$guard]),
                    Camp::new(ROAD[7],$high,7,&[$front,$guard,$ranged]),
                    $(Camp::new(ROAD[8],$high,1,&[$boss]),)?
                ],
            }
        };
    };
}
mountain!(
    SKYWAY,
    -24.,
    54.,
    [151, 158, 165],
    [CragApe, CliffSaber, StoneSlinger, RopeDart],
    ["云栈茶棚", "背风栈", "封山碑", "落霞台"]
);
mountain!(
    STARS,
    24.,
    -54.,
    [160, 168, 175],
    [WingLizard, RopeGuard, StarSand, TwinKites],
    ["落星台", "架星台", "七星盘", "银河渡"]
);
mountain!(
    TOMBS,
    24.,
    54.,
    [170, 178, 185],
    [BladeDoll, CryptGuard, SwordBox, TabletSlave],
    ["祭剑亭", "断刃沟", "残碑林", "剑祭台"]
);
mountain!(
    CITADEL,
    -24.,
    -54.,
    [180, 188, 195],
    [RedMask, Ruler, Lamplighter, Judge],
    ["值夜房", "侧院", "九重照壁", "朱批案"]
);
mountain!(
    EMPYREAN,
    24.,
    -54.,
    [190, 195, 200],
    [GlassLion, CloudLance, Reflection, MirrorBearer],
    ["观云台", "照影壁", "垂星门", "天衡枢"],
    Arbiter
);

pub(super) fn landmarks(r: Region, add: &mut impl FnMut(Kind, f32, f32, f32, f32, f32)) {
    use Kind::*;
    let marker = match r {
        Region::Skyway => Pine,
        Region::Stars => Crystal,
        Region::Tombs => Tablet,
        Region::Citadel => Wall,
        _ => Pillar,
    };
    for d in [-1., 1.] {
        for z in [25., 48., 74., 134., 165., 200., 226.] {
            add(Cliff, 98. * d, z, 6., 9., 4. + z % 6.);
            add(marker, 68. * d, z, 1.7, 1.7, 4.);
        }
        for z in [17., 27., 146., 173., 199., 214., 231.] {
            let x = if z >= 199. { 18. } else { 9. };
            add(marker, x * d, z, 1.4, 1.4, 3.);
        }
        for z in [56., 78., 128.] {
            add(marker, d * 33., z, 1.4, 1.4, 3.4);
        }
    }
}

// The gap's impassable lots are drawn as a low layer of faceted clouds.
pub(super) fn clouds(s: &mut Stonework, p: Vec3, w: f32, d: f32) {
    s.block(p - y(0.17), vec3(w, 0.3, d), 0x698bb1);
    for j in 0..5 {
        for i in 0..(w / 2.6) as usize {
            let a = (i as f32 * 0.87 + j as f32 * 0.71).sin();
            let x = 2.85 + 2.6 * i as f32 + 0.45 * a;
            if x + 2.52 > w {
                continue;
            }
            let q = p + at(x - w * 0.5, (j as f32 - 2.) * 2.42 + a * 0.85);
            let tone = if j % 2 == 0 {
                [0x5079a2, 0x749fc0, 0x90bed3]
            } else {
                [0x89acc3, 0xabcad5, 0xcbdfe6]
            };
            s.crown(q - y(0.86), 2.05 + 0.42 * a, tone);
        }
    }
}

pub(super) fn draw(s: &mut Stonework, r: Region) {
    if super::channel(r).is_some() {
        for (x, width) in [GAP.bridge, GAP.ford] {
            for i in 0..18 {
                let z = 95.5 + i as f32;
                let color = if r == Region::Empyrean {
                    0xece6d4
                } else if i % 2 == 0 {
                    0x936348
                } else {
                    0xa77b52
                };
                s.block(at(x, z) - y(0.078), vec3(width, 0.15, 0.95), color);
                for side in [-1., 1.] {
                    let edge = at(x + width * 0.5 * side, z);
                    let bolt = edge - at(0.38 * side, 0.);
                    s.taper(bolt - y(0.03), bolt + y(0.013), 0.072, 0.067, 6, 0x3d4142);
                    if i % 3 == 0 {
                        s.block(
                            bolt - at(0.28 * side, 0.),
                            vec3(0.044, 0.015, 0.93),
                            0xc89752,
                        );
                    }
                    let h = 0.6 + 0.006 * (z - 104.).powi(2);
                    if i % 3 == 0 {
                        s.taper(edge, edge + y(h + 0.23), 0.14, 0.1, 6, 0x963a32);
                    }
                    s.block(edge + y(h), vec3(0.13, 0.11, 1.06), 0xe8b76a);
                }
            }
        }
    }
    let emblem = match r {
        Region::Skyway => 0xb77c3f,
        Region::Stars => 0x375980,
        Region::Tombs => 0x395067,
        Region::Citadel => 0x923634,
        _ => 0x24646b,
    };
    for &(_, center) in super::stops(r).iter().skip(2) {
        let p = at(center.x, center.y);
        let ticks = match r {
            Region::Stars => 7,
            Region::Tombs => 12,
            Region::Citadel => 9,
            Region::Skyway => 4,
            _ => 16,
        };
        for i in 0..ticks {
            let a = i as f32 * std::f32::consts::TAU / ticks as f32;
            let dot = p + at(a.cos(), a.sin()) * 2.94;
            s.taper(
                dot - y(0.04),
                dot - y(0.001),
                0.215,
                0.215,
                if r == Region::Citadel { 4 } else { 7 },
                emblem,
            );
        }
        s.ring(p - y(0.002), 2.43, 0.042, 32, emblem);
        for (n, radius) in [4.7, 4.3, 3.8, 3.5].into_iter().enumerate() {
            s.taper(
                p - y(0.1),
                p - y(0.016 - n as f32 * 0.004),
                radius,
                radius,
                12,
                [emblem, 0xe8c579, emblem, 0xddd6be][n],
            );
        }
    }
}

// Landmarks share occlusion and collision volumes with the physical lot.
// Leave the floor pattern visible when the player walks behind the prop.
pub(super) fn monument(s: &mut Stonework, r: Region, p: Vec3, w: f32, h: f32) {
    let stone = 0x33475a;
    let brass = 0xd39c49;
    let pale = 0xe2ebdf;
    s.taper(p, p + y(0.42), w * 0.57, w * 0.48, 8, stone);
    s.taper(p + y(0.42), p + y(0.5), w * 0.5, w * 0.5, 8, brass);
    match r {
        Region::Tombs => {
            for (d, tilt) in [(0., 0.), (-1., -0.22), (1., 0.28)] {
                let base = p + at(w * d * 0.24, d * 0.22) + y(0.43);
                let dir = vec3(tilt, 1., 0.).normalize();
                let guard = base + dir * (h * (0.66 - d.abs() * 0.18));
                s.taper(
                    base,
                    guard,
                    0.08,
                    0.24,
                    4,
                    if d == 0. { pale } else { 0x85abb9 },
                );
                s.taper(
                    guard - Vec3::X * 0.46,
                    guard + Vec3::X * 0.46,
                    0.091,
                    0.091,
                    5,
                    brass,
                );
                s.taper(guard, guard + dir * 0.58, 0.1, 0.068, 6, 0x7f3037);
                s.crown(guard + dir * 0.58, 0.12, [brass, brass, pale]);
            }
        }
        Region::Citadel => {
            for d in [-1., 1.] {
                let post = p + at(w * d * 0.4, 0.);
                s.taper(post, post + y(h * 0.82), 0.136, 0.114, 8, 0x883433);
                s.block(post + y(h * 0.76), vec3(0.34, 0.14, 0.47), brass);
            }
            s.block(p + y(h * 0.45), vec3(w * 0.72, h * 0.66, 0.38), 0xb04c3a);
            for i in 0..4 {
                let q = p + y(h * (0.36 + i as f32 * 0.093));
                s.block(q, vec3(w * 0.46, 0.076, 0.43), brass);
            }
            for i in 0..4 {
                s.block(
                    p + y(h * 0.81 + i as f32 * 0.1),
                    vec3(w * (1.27 - i as f32 * 0.23), 0.13, 1.34 - 0.28 * i as f32),
                    if i == 0 { brass } else { stone },
                );
            }
        }
        Region::Stars | Region::Empyrean => {
            let dir = if r == Region::Stars {
                vec3(0.83, 0., 0.55)
            } else {
                Vec3::X
            };
            let center = p + y(h * 0.63);
            s.taper(p, center, 0.32, 0.097, 7, 0x336783);
            let rim = w * 0.53;
            for i in 0..20 {
                let point = |n: i32| {
                    let a = n as f32 * std::f32::consts::TAU / 20.;
                    center + (dir * a.cos() + y(a.sin())) * rim
                };
                s.taper(point(i), point(i + 1), 0.067, 0.067, 6, brass);
                if i % 5 == 0 {
                    s.crown(point(i), 0.12, [brass, pale, pale]);
                }
            }
            for d in [-1., 1.] {
                s.taper(
                    center,
                    center + y(d * rim * 0.8),
                    rim * 0.45,
                    0.023,
                    5,
                    if d > 0. { 0x9fe2eb } else { 0x4190a5 },
                );
            }
        }
        _ => unreachable!(),
    }
}
