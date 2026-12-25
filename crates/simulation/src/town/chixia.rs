//! Chixia, a caravan city built around an old watercourse. Geometry and
//! colliders use the same east/south local metres as the other city.
mod aqueduct;
mod architecture;
mod ground;
mod market;

use super::{
    Motion, Site, Stonework, Town, Townsperson, at, buildings, landscape::slab, polar, props, site,
    y,
};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[cfg(not(headless))]
pub(crate) use aqueduct::install;

pub(crate) const STATION: Vec2 = vec2(-7.3, -5.4);
pub(crate) const ARRIVAL: Vec2 = vec2(-5.8, -4.2);

pub(crate) const SITES: [Site; 16] = [
    site(
        -8.,
        48.,
        "迎沙客栈",
        "Sands Inn",
        "客栈   ·   驿路漫长，想在赤霞城落脚，记得向掌柜登记。",
    ),
    site(
        STATION.x,
        STATION.y,
        "赤霞驿",
        "Chixia Relay",
        "驿路   ·   驿车往返青墨镇。车厢里装满了空水囊。",
    ),
    site(
        0.,
        -51.,
        "日轮关",
        "Sun Gate",
        "北关   ·   古碑记着日轮遗址的引水法，刻痕里积满了细沙。",
    ),
    site(
        -46.,
        -28.,
        "飞沙武馆",
        "Sand Court",
        "武馆   ·   风沙把练武桩磨得透亮。教头可重修气功。",
    ),
    site(
        -47.,
        -5.,
        "赤炉坊",
        "Red Forge",
        "炉记   ·   近来打的尽是水闸铜钉。强化兵刃仍要备齐淬锋砂。",
    ),
    site(
        -49.5,
        40.,
        "胡杨里",
        "Poplar Lane",
        "井栏   ·   绞绳上接了三回麻绳，水桶还是够不到井底。",
    ),
    site(
        40.,
        -39.,
        "量水台",
        "Water Gauge",
        "水尺   ·   渠壁留有三道旧水印，最深的一道比今日高出半丈。",
    ),
    site(
        46.,
        0.,
        "绿洲药市",
        "Oasis Market",
        "药幡   ·   褐纸包里封着药材，青布袋里是从绿洲带来的种子。",
    ),
    site(
        48.,
        40.,
        "行商栈",
        "Caravan Hall",
        "商栈   ·   货箱上印有双鱼纹，封泥里夹着一层赤沙。",
    ),
    site(
        28.,
        -21.,
        "铜尺桥",
        "Gauge Bridge",
        "北桥   ·   往北可看水尺，向西过街就是飞沙武馆。",
    ),
    site(
        28.,
        0.,
        "驼铃桥",
        "Bell Bridge",
        "中桥   ·   向东是药市，向西去赤霞驿。",
    ),
    site(
        28.,
        24.,
        "晒沙桥",
        "Sand Bridge",
        "南桥   ·   东往行商栈，西南可到迎沙客栈。",
    ),
    site(
        -73.,
        0.,
        "赤岩门",
        "Canyon Gate",
        "西门   ·   前往赤岩峡道，留神两侧高台。",
    ),
    site(
        81.,
        0.,
        "流沙门",
        "Dune Gate",
        "东门   ·   通往流沙古道，路旁有废弃的引水渠。",
    ),
    site(
        0.,
        57.,
        "南市",
        "South Market",
        "南市   ·   行商趁夜凉才出发，空摊上还挂着防沙布。",
    ),
    site(
        -22.,
        -21.,
        "绛石街",
        "Jasper Street",
        "绛石街   ·   顺着路旁的蓝幡向西走，便到飞沙武馆。",
    ),
];

const BRIDGES: [(f32, f32); 3] = [(-21., 5.), (0., 8.), (24., 5.)];
const OCHRE: u32 = 0xb7653a;
const SAND: u32 = 0xe0af6c;
const LIME: u32 = 0xf4d599;
const RUST: u32 = 0x8e442c;
const TIMBER: u32 = 0x663932;
const NIGHT: u32 = 0x182c48;
const INDIGO: u32 = 0x1d4978;
const BLUE: u32 = 0x2c6590;
const BRASS: u32 = 0xe9ae49;
const WATER: u32 = 0x287b80;
const WELL: Vec2 = vec2(-47., 41.);

pub(crate) fn water(local: Vec2) -> bool {
    (local.x - 28.).abs() < 6.
        && (-56. ..62.).contains(&local.y)
        && !BRIDGES.iter().any(|&(z, w)| (local.y - z).abs() <= w * 0.5)
}

pub(super) fn layout() -> Town {
    let mut town = Town::default();
    ground::draw(&mut town);
    architecture::build(&mut town);
    market::furnish(&mut town);
    town
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passable(town: &Town, p: Vec2) -> bool {
        !town.blocks.iter().any(|&(center, size, rotation)| {
            if center.y + size.y * 0.5 < 0.1 {
                return false;
            }
            let local = Vec2::from_angle(rotation).rotate(p - center.xz());
            local.abs().cmple(size.xz() * 0.5 + Vec2::splat(0.4)).all()
        })
    }

    #[test]
    fn station_all_service_lanes_and_gates_fit_a_walking_capsule() {
        let town = layout();
        assert!(STATION.distance(ARRIVAL) < 2.2);
        for site in SITES {
            assert!(passable(&town, site.p), "inaccessible {}", site.name);
        }
        let check = |points: &[Vec2]| {
            for segment in points.windows(2) {
                let [a, b] = [segment[0], segment[1]];
                let steps = (a.distance(b) * 4.).ceil().max(1.) as usize;
                for i in 0..=steps {
                    let p = a.lerp(b, i as f32 / steps as f32);
                    assert!(passable(&town, p), "obstacle on {a} → {b} at {p}");
                }
            }
        };
        check(&[STATION, ARRIVAL, Vec2::ZERO]);
        check(&[vec2(-69., 0.), vec2(77., 0.)]);
        check(&[
            vec2(0., 57.),
            vec2(0., -46.),
            vec2(0., -52.6),
            vec2(2.3, -52.6),
        ]);
        check(&[super::super::SPAWN, vec2(-10.2, 49.), vec2(-10.2, 47.6)]);
        for (x, z) in [(-44.32, -4.63), (45.4, -3.9), (41.6, -3.55)] {
            check(&[vec2(x, 0.), vec2(x, z)]);
        }
        check(&[
            vec2(-37.2, -26.),
            vec2(-37.2, -21.),
            vec2(39., -21.),
            vec2(39., -39.2),
            vec2(37.3, -39.2),
        ]);
        check(&[
            vec2(-42., 40.7),
            vec2(-24., 40.7),
            vec2(-24., 24.),
            vec2(39., 24.),
            vec2(39., 41.3),
            vec2(48., 41.3),
        ]);
    }

    #[test]
    fn canal_matches_the_map_and_leaves_only_three_crossings() {
        let town = layout();
        for z in -54..=60 {
            let p = vec2(28., z as f32 + 0.5);
            let edge = BRIDGES
                .iter()
                .any(|&(center, w)| ((center - p.y).abs() - w * 0.5).abs() < 0.4);
            if !edge {
                assert_ne!(water(p), passable(&town, p), "mismatch at {p}");
            }
        }
    }
}
