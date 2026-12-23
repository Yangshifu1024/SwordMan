//! Beiming routes use the same local metres as navigation and spawning.
//! Every branch starts and ends on the main road. The elite lies on a
//! detour, leaving the regular camps accessible to unattended patrols.
mod art;
use super::{Camp, Channel, Kind, Kind::*, Plan, Region, Route};
use crate::wild::{Kind::*, PALACE_HOME};
pub(super) use art::{draw, ground};
use bevy::prelude::*;

pub(super) const MELT: Channel = Channel {
    north: 95.,
    south: 111.,
    bridge: (-27., 10.),
    ford: (55., 8.),
};

const FROST: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 13.),
    vec2(-10., 36.),
    vec2(-34., 60.),
    vec2(-34., 82.),
    vec2(-12., 104.),
    vec2(14., 104.),
    vec2(38., 128.),
    vec2(38., 150.),
    vec2(13., 175.),
    vec2(-11., 175.),
    vec2(-34., 198.),
    vec2(-34., 219.),
    vec2(-34., 240.),
];
const HUNTER: &[Vec2] = &[
    FROST[2],
    vec2(14., 36.),
    vec2(42., 64.),
    vec2(42., 86.),
    vec2(24., 104.),
    FROST[6],
];
const AXE: &[Vec2] = &[
    FROST[4],
    vec2(-61., 82.),
    vec2(-77., 98.),
    vec2(-77., 132.),
    vec2(-56., 153.),
    vec2(-34., 175.),
    FROST[10],
];
pub(super) const FOREST: Plan = Plan {
    roads: &[(FROST, 8.6), (HUNTER, 6.), (AXE, 6.4)],
    stops: &[
        ("北溟关", vec2(0., 9.)),
        ("守松亭", FROST[2]),
        ("雪辙坡", FROST[3]),
        ("猎棚", HUNTER[2]),
        ("伐木场", FROST[5]),
        (BoughAxe.name(), AXE[3]),
        ("风吹林", FROST[7]),
        ("归雁垭", FROST[9]),
        ("雪松台", FROST[12]),
    ],
    camps: &[
        Camp::new(FROST[2], 101, 5, &[FrostWolf]),
        Camp::new(HUNTER[1], 102, 5, &[FrostWolf, Needler]),
        Camp::new(FROST[3], 103, 6, &[Lumberjack, Lumberjack, FrostWolf]),
        Camp::new(HUNTER[2], 104, 5, &[Needler, Lumberjack]),
        Camp::new(FROST[4], 105, 6, &[Lumberjack, FrostWolf]),
        Camp::new(AXE[1], 106, 5, &[Lumberjack, Needler]),
        Camp::new(FROST[5], 107, 7, &[Lumberjack, Needler, FrostWolf]),
        Camp::new(
            FROST[6],
            108,
            7,
            &[FrostWolf, Lumberjack, FrostWolf, Needler],
        ),
        Camp::new(HUNTER[3], 108, 5, &[Needler, Lumberjack]),
        Camp::new(FROST[7], 109, 6, &[Lumberjack, FrostWolf]),
        Camp::new(FROST[8], 110, 7, &[FrostWolf, Needler]),
        Camp::new(FROST[9], 111, 6, &[Lumberjack, FrostWolf]),
        Camp::new(FROST[10], 112, 7, &[FrostWolf, Lumberjack, Needler]),
        Camp::new(FROST[11], 113, 7, &[Lumberjack, Needler]),
        Camp::new(FROST[12], 114, 8, &[FrostWolf, Lumberjack]),
        Camp::new(AXE[3], 115, 1, &[BoughAxe]),
    ],
};

const LAKE: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 13.),
    vec2(12., 35.),
    vec2(12., 56.),
    vec2(-11., 79.),
    vec2(-27., 79.),
    vec2(-27., 120.),
    vec2(-7., 140.),
    vec2(16., 140.),
    vec2(42., 166.),
    vec2(42., 193.),
    vec2(20., 215.),
    vec2(-7., 215.),
    vec2(-7., 240.),
];
const REEF: &[Vec2] = &[
    LAKE[3],
    vec2(32., 56.),
    vec2(55., 79.),
    vec2(55., 123.),
    vec2(38., 140.),
    LAKE[8],
];
const DIKE: &[Vec2] = &[
    LAKE[6],
    vec2(-58., 120.),
    vec2(-72., 134.),
    vec2(-72., 177.),
    vec2(-34., 215.),
    LAKE[12],
];
pub(super) const MIRROR: Plan = Plan {
    roads: &[(LAKE, 8.), (REEF, 6.), (DIKE, 6.)],
    stops: &[
        ("北溟关", vec2(0., 9.)),
        ("渔灯台", LAKE[2]),
        ("芦堤", LAKE[3]),
        ("白桥", LAKE[5]),
        ("冰眼浅滩", LAKE[6]),
        ("凿冰口", REEF[3]),
        ("断网台", LAKE[8]),
        (HookElder.name(), DIKE[3]),
        ("鹤洲", LAKE[10]),
        ("回水湾", LAKE[12]),
    ],
    camps: &[
        Camp::new(LAKE[2], 110, 5, &[Otter, IceThief]),
        Camp::new(LAKE[3], 111, 6, &[Netter, Otter]),
        Camp::new(REEF[1], 112, 5, &[Netter, IceThief]),
        Camp::new(LAKE[4], 113, 6, &[Otter, IceThief]),
        Camp::new(LAKE[5], 114, 6, &[Netter, IceThief, Otter]),
        Camp::new(REEF[2], 115, 6, &[Otter, Netter]),
        Camp::new(LAKE[6], 116, 6, &[Netter, Netter, IceThief]),
        Camp::new(LAKE[7], 117, 7, &[Otter, Netter]),
        Camp::new(DIKE[1], 118, 6, &[Netter, Otter]),
        Camp::new(LAKE[8], 119, 6, &[IceThief, Netter]),
        Camp::new(REEF[3], 120, 6, &[IceThief, Otter]),
        Camp::new(LAKE[9], 121, 7, &[IceThief, Otter, Netter]),
        Camp::new(LAKE[10], 122, 7, &[Otter, IceThief]),
        Camp::new(LAKE[11], 123, 7, &[Netter, Otter, Otter]),
        Camp::new(LAKE[12], 124, 8, &[Otter, IceThief]),
        Camp::new(DIKE[3], 125, 1, &[HookElder]),
    ],
};

const MINE: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 13.),
    vec2(0., 34.),
    vec2(-24., 58.),
    vec2(-24., 72.),
    vec2(0., 96.),
    vec2(22., 96.),
    vec2(22., 122.),
    vec2(-4., 148.),
    vec2(-32., 148.),
    vec2(-32., 175.),
    vec2(-4., 203.),
    vec2(18., 203.),
    vec2(36., 221.),
    vec2(36., 240.),
];
const LIFT: &[Vec2] = &[
    MINE[2],
    vec2(30., 34.),
    vec2(54., 58.),
    vec2(54., 76.),
    vec2(54., 88.),
    vec2(54., 116.),
    vec2(54., 128.),
    vec2(54., 146.),
    vec2(30., 146.),
    vec2(22., 138.),
    MINE[7],
];
const SHAFT: &[Vec2] = &[
    MINE[4],
    vec2(-53., 72.),
    vec2(-71., 90.),
    vec2(-71., 129.),
    vec2(-52., 148.),
    MINE[9],
];
pub(super) fn ramp() -> Route {
    (&LIFT[3..=6], 6.)
}
pub(super) const QUARRY: Plan = Plan {
    roads: &[(MINE, 8.), (SHAFT, 6.2), (LIFT, 6.)],
    stops: &[
        ("北溟关", vec2(0., 9.)),
        ("入井台", MINE[2]),
        ("旧磅房", MINE[4]),
        ("升降栈桥", vec2(54., 102.)),
        ("冷铁场", MINE[6]),
        (ChainChief.name(), SHAFT[3]),
        ("断轨台", MINE[9]),
        ("旧炉膛", MINE[11]),
        ("百炼坑", MINE[13]),
    ],
    camps: &[
        Camp::new(MINE[2], 120, 5, &[MineBeast, Pickaxe]),
        Camp::new(LIFT[1], 121, 5, &[Pickaxe, Riveter]),
        Camp::new(MINE[3], 122, 5, &[MineBeast, Riveter]),
        Camp::new(MINE[4], 123, 6, &[Pickaxe, MineBeast]),
        Camp::new(SHAFT[1], 124, 5, &[Pickaxe, Riveter]),
        Camp::new(MINE[5], 125, 6, &[MineBeast, Pickaxe, Riveter]),
        Camp::new(MINE[6], 126, 6, &[Riveter, Pickaxe]),
        Camp::new(LIFT[2], 127, 5, &[MineBeast, Riveter]),
        Camp::new(MINE[7], 128, 7, &[MineBeast, Pickaxe]),
        Camp::new(MINE[8], 129, 7, &[Pickaxe, Riveter, MineBeast]),
        Camp::new(LIFT[7], 130, 6, &[Pickaxe, Riveter]),
        Camp::new(MINE[9], 130, 6, &[MineBeast, Pickaxe]),
        Camp::new(MINE[10], 131, 7, &[Pickaxe, Riveter]),
        Camp::new(MINE[11], 132, 7, &[Riveter, MineBeast, Pickaxe]),
        Camp::new(MINE[12], 133, 7, &[MineBeast, Riveter]),
        Camp::new(MINE[13], 134, 8, &[Pickaxe, MineBeast]),
        Camp::new(SHAFT[3], 135, 1, &[ChainChief]),
    ],
};

const RIDGE: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 13.),
    vec2(0., 34.),
    vec2(-18., 52.),
    vec2(-18., 74.),
    vec2(4., 96.),
    vec2(26., 96.),
    vec2(26., 112.),
    vec2(4., 134.),
    vec2(-18., 156.),
    vec2(-18., 176.),
    vec2(8., 202.),
    vec2(30., 202.),
    vec2(50., 222.),
    vec2(50., 240.),
];
const SCOUT: &[Vec2] = &[
    RIDGE[2],
    vec2(28., 34.),
    vec2(58., 64.),
    vec2(58., 112.),
    vec2(42., 128.),
    vec2(26., 128.),
    RIDGE[7],
];
const WIND: &[Vec2] = &[
    RIDGE[4],
    vec2(-43., 74.),
    vec2(-67., 98.),
    vec2(-67., 149.),
    vec2(-40., 176.),
    RIDGE[10],
];
pub(super) const SUMMIT: Plan = Plan {
    roads: &[(RIDGE, 8.5), (SCOUT, 6.), (WIND, 6.)],
    stops: &[
        ("北溟关", vec2(0., 9.)),
        ("斥候营", RIDGE[2]),
        ("一烽台", RIDGE[3]),
        ("踏雪坡", SCOUT[2]),
        ("二烽台", RIDGE[7]),
        (BannerChief.name(), WIND[3]),
        ("三烽台", RIDGE[10]),
        ("下风脊", RIDGE[11]),
        ("飞雪隘", RIDGE[13]),
    ],
    camps: &[
        Camp::new(RIDGE[2], 130, 5, &[Ibex, Pikeman]),
        Camp::new(RIDGE[3], 131, 5, &[Ibex, FlagGuard]),
        Camp::new(SCOUT[1], 132, 6, &[Pikeman, FlagGuard]),
        Camp::new(RIDGE[4], 133, 6, &[Ibex, Pikeman]),
        Camp::new(WIND[1], 134, 5, &[FlagGuard, Ibex]),
        Camp::new(RIDGE[5], 135, 6, &[Pikeman, FlagGuard]),
        Camp::new(RIDGE[6], 136, 6, &[Ibex, Pikeman]),
        Camp::new(SCOUT[2], 137, 6, &[FlagGuard, Ibex]),
        Camp::new(RIDGE[7], 137, 7, &[Ibex, Pikeman, FlagGuard]),
        Camp::new(RIDGE[8], 138, 6, &[Pikeman, FlagGuard]),
        Camp::new(RIDGE[9], 139, 6, &[Ibex, Pikeman]),
        Camp::new(RIDGE[10], 140, 7, &[FlagGuard, Pikeman]),
        Camp::new(RIDGE[11], 141, 7, &[Ibex, FlagGuard, Pikeman]),
        Camp::new(SCOUT[3], 142, 6, &[Ibex, FlagGuard]),
        Camp::new(RIDGE[12], 143, 7, &[Ibex, Pikeman]),
        Camp::new(RIDGE[13], 144, 8, &[Pikeman, Ibex]),
        Camp::new(WIND[3], 145, 1, &[BannerChief]),
    ],
};

const PALACE: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 13.),
    vec2(0., 35.),
    vec2(21., 56.),
    vec2(21., 76.),
    vec2(-3., 100.),
    vec2(-30., 100.),
    vec2(-30., 124.),
    vec2(-30., 147.),
    vec2(-9., 168.),
    vec2(0., 177.),
    vec2(0., 198.),
    PALACE_HOME,
    vec2(0., 240.),
];
const DRUM: &[Vec2] = &[
    PALACE[2],
    vec2(-30., 35.),
    vec2(-60., 65.),
    vec2(-60., 100.),
    PALACE[6],
];
const RING: &[Vec2] = &[
    PALACE[4],
    vec2(51., 76.),
    vec2(68., 93.),
    vec2(68., 155.),
    vec2(40., 183.),
    vec2(16., 183.),
    vec2(10., 177.),
    PALACE[10],
];
pub(super) const TEMPLE: Plan = Plan {
    roads: &[(PALACE, 8.), (DRUM, 6.), (RING, 7.)],
    stops: &[
        ("北溟关", vec2(0., 9.)),
        ("暖石龛", PALACE[2]),
        ("铜鼓门", DRUM[2]),
        ("凝霜殿", PALACE[4]),
        ("铜羽廊", PALACE[7]),
        ("玄甲营", RING[2]),
        ("外环东壁", RING[4]),
        (BronzeGiant.name(), PALACE[10]),
        ("内殿", PALACE[11]),
        (Puppeteer.name(), PALACE_HOME),
    ],
    camps: &[
        Camp::new(PALACE[2], 140, 6, &[IceGuard, Golem]),
        Camp::new(PALACE[3], 141, 6, &[Golem, IceGuard]),
        Camp::new(DRUM[1], 142, 6, &[Golem, BellCaster]),
        Camp::new(PALACE[4], 143, 7, &[IceGuard, BellCaster]),
        Camp::new(PALACE[5], 144, 7, &[IceGuard, Golem]),
        Camp::new(PALACE[6], 145, 7, &[BellCaster, IceGuard, Golem]),
        Camp::new(DRUM[2], 145, 7, &[Golem, IceGuard]),
        Camp::new(RING[1], 146, 7, &[IceGuard, BellCaster]),
        Camp::new(PALACE[7], 146, 7, &[Golem, IceGuard]),
        Camp::new(RING[2], 147, 7, &[Golem, BellCaster]),
        Camp::new(PALACE[8], 148, 7, &[IceGuard, Golem, BellCaster]),
        Camp::new(RING[3], 149, 7, &[BellCaster, IceGuard]),
        Camp::new(RING[4], 150, 8, &[IceGuard, Golem]),
        Camp::new(PALACE[10], 150, 1, &[BronzeGiant]),
        Camp::new(PALACE_HOME, 150, 1, &[Puppeteer]),
    ],
};

pub(super) fn landmarks(region: Region, mut add: impl FnMut(Kind, f32, f32, f32, f32, f32)) {
    match region {
        Region::Frost => {
            add(Shed, -22., 34., 6., 4., 3.8);
            add(Cart, -39., 59., 2.3, 3.4, 1.65);
            add(Cargo, -38.7, 62.2, 1.2, 1.2, 1.05);
            add(Timber, -43., 75., 5., 3.2, 1.9);
            add(Shed, 50., 64., 6., 5., 3.8);
            add(Timber, 49., 70., 5., 3.4, 1.6);
            add(Horse, 47., 59., 1., 2.1, 1.7);
            add(Timber, -7., 95., 6., 3.2, 1.65);
            add(Timber, -1., 96., 5., 3.7, 2.3);
            add(Timber, 5., 111., 7., 3., 2.);
            add(Shed, -85., 132., 6., 4., 3.4);
            add(Flag, -82., 126., 0.28, 0.28, 3.);
            add(Arch, 45., 148., 5., 1., 4.);
            for (x, z) in [
                (-49., 40.),
                (-50., 46.),
                (2., 56.),
                (27., 90.),
                (36., 172.),
                (32., 179.),
                (-5., 210.),
                (-42., 206.),
            ] {
                add(SnowFir, x, z, 0.79, 0.79, 6.4);
            }
        }
        Region::Lake => {
            add(Shed, 20., 34., 6., 4., 3.8);
            add(Brazier, 17., 29., 1.3, 1.3, 1.8);
            add(Shed, -65., 139., 6., 3., 3.4);
            add(Ferry, -42., 98.5, 2.5, 6.5, 2.3);
            add(Cargo, -34., 114.7, 1., 1., 0.9);
            add(Flag, -34., 125., 0.3, 0.3, 3.3);
            for x in [-33., -21., 50., 60.] {
                for z in [94., 112.] {
                    add(Brazier, x, z, 1.1, 1.1, 1.5);
                }
            }
            for (x, z, w, d) in [
                (-46., 58., 34., 21.),
                (16., 119., 32., 16.),
                (-33., 170., 46., 24.),
                (77., 183., 34., 43.),
            ] {
                add(Water, x, z, w, d, 10.);
            }
            for (x, z) in [
                (-58., 46.),
                (-28., 53.),
                (-17., 117.),
                (34., 120.),
                (34., 125.),
                (-41., 185.),
                (58., 178.),
                (57., 186.),
            ] {
                add(IceShard, x, z, 1.8, 1.8, 3.8);
            }
        }
        Region::Mine => {
            add(Shed, -34., 64., 6., 5., 3.9);
            add(Cargo, -29., 77., 1.1, 1.1, 1.);
            add(Cart, -39., 65., 2.3, 3., 1.9);
            add(MineLift, 62., 58., 5., 4., 6.);
            add(MineLift, -79., 128., 4.8, 4.8, 5.6);
            add(MineLift, -42., 157., 5., 4., 6.2);
            add(RampUp, 54., 82., 6., 12., 2.4);
            add(Deck, 54., 102., 6., 28., 2.4);
            add(RampDown, 54., 122., 6., 12., 2.4);
            for x in [50.8, 57.2] {
                add(Railing, x, 102., 0.26, 28., 3.3);
            }
            for (x, z, w, d) in [
                (-20., 26., 15., 20.),
                (15., 62., 15., 29.),
                (-46., 111., 27., 18.),
                (-6., 121., 16., 12.),
                (37., 90., 15., 39.),
                (73., 101., 17., 45.),
                (26., 172., 46., 15.),
                (-39., 204., 18., 26.),
            ] {
                add(Cliff, x, z, w, d, 6.);
            }
            for (x, z) in [
                (16., 88.),
                (14., 84.),
                (-65., 125.),
                (-39., 173.),
                (-2., 211.),
            ] {
                add(IceShard, x, z, 1.9, 1.9, 2.8);
            }
            add(Kiln, -9., 209., 4., 4., 3.4);
        }
        Region::Ridge => {
            add(Shed, 8., 27., 6., 4., 3.6);
            for (x, z) in [(-25., 52.), (33., 112.), (-25., 168.)] {
                add(Watchtower, x, z, 4.8, 4.8, 6.);
                add(Flag, x + 3., z - 2., 0.28, 0.28, 4.1);
            }
            for (x, z, w, d) in [
                (18., 56., 20., 21.),
                (-37., 104., 28., 24.),
                (-43., 134., 20., 22.),
                (42., 90., 12., 34.),
                (18., 160., 27., 26.),
                (-19., 208., 14., 23.),
            ] {
                add(Cliff, x, z, w, d, 8.);
            }
            for (x, z) in [
                (-71., 143.),
                (-59., 146.),
                (-63., 142.),
                (10., 89.),
                (19., 102.),
                (-6., 156.),
                (22., 196.),
                (51., 213.),
            ] {
                add(Flag, x, z, 0.32, 0.32, 3.8);
            }
            add(Watchtower, -76., 152., 4.8, 4.8, 5.6);
        }
        Region::Palace => {
            for (x, z, w, d) in [
                (-14., 53., 10., 23.),
                (-47., 29., 8., 20.),
                (-5., 72., 8., 16.),
                (-43., 84., 8., 23.),
                (42., 39., 9., 30.),
                (49., 119., 16., 55.),
                (-51., 151., 13., 45.),
                (-10., 132., 8., 31.),
                (31., 161., 36., 7.),
                (-25., 214., 8., 46.),
                (25., 219., 8., 37.),
            ] {
                add(Cliff, x, z, w, d, 6.4);
            }
            for x in [-36., -24.] {
                for z in [116., 124., 132.] {
                    add(BronzeBells, x, z, 1.8, 1.8, 4.2);
                }
            }
            for side in [-1., 1.] {
                for z in [22., 28., 158., 189., 200., 217., 232.] {
                    let x = if z < 200. { 7. } else { 17. };
                    add(IceShard, x * side, z, 1.6, 1.6, 3.8);
                }
                add(Brazier, 4.7 * side, 31., 1.1, 1.1, 1.5);
                add(BronzeBells, 6.4 * side, 197., 1.8, 1.8, 5.3);
                add(Brazier, 18. * side, 224., 1.8, 1.8, 2.);
            }
            for (x, z) in [
                (-66., 65.),
                (-53., 66.),
                (27., 55.),
                (27., 65.),
                (62., 98.),
                (62., 113.),
                (62., 128.),
                (62., 143.),
                (47., 188.),
            ] {
                add(BronzeBells, x, z, 2., 2., 4.7);
            }
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{height, plan, water};

    #[test]
    fn return_from_bell_corridor_clears_the_northwest_corner() {
        let origin = vec2(-14.323, 105.81);
        assert!(Region::Palace.walkable(vec2(-12., 105.81)));
        assert!(Region::Palace.clear_line(origin, vec2(-3., 100.)));
    }

    #[test]
    fn frozen_lake_has_two_openings_and_the_mine_ramp_meets_its_deck() {
        for z in 95..=111 {
            for x in [-27., 55.] {
                let p = vec2(x, z as f32);
                assert!(Region::Lake.walkable(p) && !water(Region::Lake, p));
            }
            let p = vec2(0., z as f32);
            assert!(!Region::Lake.walkable(p) && water(Region::Lake, p));
        }
        for (z, h) in [
            (76., 0.),
            (82., 1.2),
            (88., 2.4),
            (102., 2.4),
            (116., 2.4),
            (122., 1.2),
            (128., 0.),
        ] {
            let p = vec2(54., z);
            assert!(Region::Mine.walkable(p) && !Region::Mine.spawnable(p));
            assert!((height(Region::Mine, p) - h).abs() < 0.001);
        }
    }

    #[test]
    fn northern_signposts_and_lone_enemy_markers_match_their_encounters() {
        for region in [
            Region::Frost,
            Region::Lake,
            Region::Mine,
            Region::Ridge,
            Region::Palace,
        ] {
            let map = plan(region).unwrap();
            assert!(map.roads[0].0.contains(&vec2(0., 13.)));
            for camp in map.camps.iter().filter(|camp| camp.count == 1) {
                assert!(map.stops.contains(&(camp.kinds[0].name(), camp.center)));
            }
        }
        assert!(
            TEMPLE
                .camps
                .iter()
                .any(|camp| camp.count > 1 && camp.level == 150)
        );
        for i in 0..48 {
            let angle = std::f32::consts::TAU * i as f32 / 48.;
            let p = PALACE_HOME + Vec2::from_angle(angle) * 14.;
            assert!(Region::Palace.walkable(p) && Region::Palace.clear_line(PALACE_HOME, p));
        }
    }
}
