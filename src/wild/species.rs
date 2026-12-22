//! Field combat profiles. All lengths are in metres and all times are fixed ticks.
//! The selected area is used for targeting, telegraphing and damage alike.
use super::Kind::{self, *};
use crate::{
    enemy::{Demon, THREAT},
    inventory::EnemyRank,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Area {
    Sector(f32),
    Lane(f32),
    Ring(f32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Attack {
    pub area: Area,
    pub reach: f32,
    pub charge: u8,
    pub recovery: u8,
    pub projectile: bool,
    pub braced: bool,
}

impl Attack {
    pub const fn new(area: Area, reach: f32, charge: u8, recovery: u8) -> Self {
        Self {
            area,
            reach,
            charge,
            recovery,
            projectile: false,
            braced: false,
        }
    }
    fn projectile(mut self) -> Self {
        self.projectile = true;
        self
    }
    pub fn braced(mut self) -> Self {
        self.braced = true;
        self
    }
}

impl Kind {
    // The render cache follows the enum's order. All non-court entries need
    // five rigid meshes, including those first encountered after travelling.
    pub const FIELD: [Kind; 32] = [
        Wolf,
        Fox,
        Bandit,
        Archer,
        Raider,
        Armored,
        WolfKing,
        Chief,
        Iron,
        Beast,
        Wraith,
        Boss,
        Tusk,
        Charcoal,
        AxeChief,
        Hook,
        ReedBow,
        Claw,
        InkHound,
        Stele,
        InkSpirit,
        Warden,
        CliffBlade,
        CliffDart,
        CliffChief,
        SandRam,
        Blowgun,
        DuneChief,
        BronzeGuard,
        SunMirror,
        SealKeeper,
        SunLord,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Guard => "演武守卫",
            BronzeGuard => "铜枢卫",
            SunMirror => "镜轮傀儡",
            SealKeeper => "镇闸力士",
            SunLord => "日轮闸主",
            SandRam => "盘角沙羚",
            Blowgun => "绿洲吹箭客",
            DuneChief => "逐沙双月将",
            CliffBlade => "赤岩双刃客",
            CliffDart => "崖哨掷矛手",
            CliffChief => "断辕寨主",
            Wolf => "灰脊狼",
            Fox => "赤尾狐",
            Bandit => "环刀匪",
            Archer => "短弓手",
            Raider => "水匪",
            Armored => "重甲山匪",
            WolfKing => "狼王",
            Chief => "山匪头目",
            Iron => "铁辕",
            Beast => "山兽",
            Wraith => "墨妖",
            Boss => "沉砚妖王",
            Tusk => "獠牙山豕",
            Charcoal => "炭窑刀客",
            AxeChief => "负炭寨主",
            Hook => "芦笠钩匪",
            ReedBow => "水寨弩手",
            Claw => "螯甲水将",
            InkHound => "墨羽獒",
            Stele => "负碑甲士",
            Warden => "镇碑卫",
            InkSpirit => "墨灯灵",
        }
    }

    pub(crate) const fn is_boss(self) -> bool {
        matches!(self.rank(), EnemyRank::Boss)
    }

    pub const fn rank(self) -> EnemyRank {
        match self {
            Armored | Beast | Tusk | Stele | SandRam | SunMirror => EnemyRank::Enhanced,
            WolfKing | Chief | Iron | AxeChief | Claw | Warden | CliffChief | DuneChief
            | SealKeeper => EnemyRank::Elite,
            Boss | SunLord => EnemyRank::Boss,
            _ => EnemyRank::Normal,
        }
    }
}

impl Demon {
    /// Both the 3D bar and the projected label clear helmets and carried gear.
    pub fn bar_height(&self) -> f32 {
        let h = match self.kind {
            AxeChief => 2.63,
            ReedBow => 2.19,
            Claw => 2.11,
            Tusk => 1.64,
            Stele => 2.24,
            Warden => 2.56,
            Boss => 2.52,
            CliffBlade => 1.94,
            CliffDart => 2.12,
            CliffChief => 2.41,
            SandRam => 1.59,
            Blowgun => 1.91,
            DuneChief => 2.13,
            BronzeGuard => 1.9,
            SunMirror => 2.13,
            SealKeeper => 2.3,
            SunLord => 2.71,
            _ => 1.86,
        };
        h * self.scale()
    }

    pub(crate) fn attack(&self) -> Attack {
        use Area::*;
        let scale = self.scale();
        match self.kind {
            CliffBlade => Attack::new(Sector(126.), 1.94, 23, 39),
            CliffDart => Attack::new(Lane(0.39), 8.8, 47, 55).projectile(),
            CliffChief => Attack::new(
                if self.overhead {
                    Lane(0.81)
                } else {
                    Sector(164.)
                },
                3.23,
                43,
                54,
            )
            .braced(),
            SandRam => Attack::new(Lane(0.64), 3.54, 31, 49),
            Blowgun => Attack::new(Lane(0.28), 7.77, 32, 45).projectile(),
            DuneChief => Attack::new(
                if self.overhead {
                    Sector(108.)
                } else {
                    Sector(202.)
                },
                3.12,
                35,
                47,
            )
            .braced(),
            BronzeGuard => Attack::new(Sector(125.), 2.04, 27, 38),
            SunMirror => Attack::new(Lane(0.44), 8.47, 50, 52).projectile(),
            SealKeeper => Attack::new(
                if self.overhead {
                    Lane(0.91)
                } else {
                    Sector(153.)
                },
                3.23,
                43,
                53,
            )
            .braced(),
            SunLord => self.sequence.pattern.attack(),
            Wolf | WolfKing => Attack::new(Lane(0.54 * scale), 2.4 * scale, 22, 46),
            Fox => Attack::new(Sector(75.), 1.62 * scale, 18, 46),
            Archer => Attack::new(Lane(0.35), 7.6, 44, 46).projectile(),
            Chief => Attack::new(Sector(145.), 1.62 * scale, 29, 46),
            Boss => self.sequence.pattern.attack(),
            Iron => Attack::new(
                if self.overhead {
                    Lane(0.72)
                } else {
                    Sector(145.)
                },
                2.8,
                42,
                46,
            )
            .braced(),
            Tusk => Attack::new(Lane(0.68), 3.15, 34, 56),
            Charcoal => Attack::new(Sector(112.), 1.88, 26, 40),
            AxeChief => Attack::new(
                if self.overhead {
                    Lane(0.78)
                } else {
                    Sector(168.)
                },
                3.1,
                46,
                62,
            )
            .braced(),
            Hook => Attack::new(Sector(86.), 2.24, 26, 39),
            ReedBow => Attack::new(Lane(0.29), 8.65, 40, 57).projectile(),
            Claw => Attack::new(
                if self.overhead {
                    Sector(96.)
                } else {
                    Sector(176.)
                },
                2.85,
                34,
                42,
            )
            .braced(),
            InkHound => Attack::new(Lane(0.48), 3.4, 25, 43),
            Warden => Attack::new(
                if self.overhead {
                    Lane(0.84)
                } else {
                    Sector(151.)
                },
                2.93,
                44,
                51,
            )
            .braced(),
            Stele => Attack::new(Sector(121.), 2.1, 47, 58).braced(),
            InkSpirit => Attack::new(Lane(0.51), 7.2, 51, 52).projectile(),
            Guard | Bandit | Raider | Armored | Beast | Wraith => Attack::new(
                Sector(THREAT),
                1.62 * scale,
                if self.elite() { 29 } else { 34 },
                46,
            ),
        }
    }

    pub fn reach(&self) -> f32 {
        self.attack().reach
    }
    pub fn charge(&self) -> u8 {
        self.attack().charge
    }
    pub fn line_width(&self) -> Option<f32> {
        match self.attack().area {
            Area::Lane(w) => Some(w),
            _ => None,
        }
    }
    pub fn threat(&self) -> f32 {
        match self.attack().area {
            Area::Sector(angle) => angle,
            Area::Ring(_) => 360.,
            _ => THREAT,
        }
    }
}

#[test]
fn registered_attacks_match_their_ground_telegraph_and_role() {
    use crate::{enemy::Arena, scene::Region};
    for (index, k) in Kind::FIELD.into_iter().enumerate() {
        assert_eq!(k as usize, index + 1);
        assert!(!k.name().is_empty());
        let mut d = Demon::new(0., 0., 100, 0);
        d.kind = k;
        for overhead in [false, true] {
            d.overhead = overhead;
            let spec = d.attack();
            assert!(spec.reach > 0. && spec.charge > 0 && spec.recovery > 0);
            assert_eq!(
                spec.projectile,
                matches!(
                    k,
                    Archer | ReedBow | InkSpirit | CliffDart | Blowgun | SunMirror
                )
            );
            match spec.area {
                Area::Ring(inner) => assert!(inner > 0. && inner < spec.reach),
                Area::Sector(a) => {
                    assert_eq!(d.threat(), a);
                    assert_eq!(d.line_width(), None);
                }
                Area::Lane(w) => {
                    assert!(w > 0.);
                    assert_eq!(d.line_width(), Some(w));
                }
            }
        }
    }
    for (r, required) in [
        (Region::Pine, [Tusk, Charcoal, AxeChief]),
        (Region::Reed, [Hook, ReedBow, Claw]),
        (Region::Gorge, [InkHound, Stele, InkSpirit]),
        (Region::Sun, [BronzeGuard, SunMirror, SealKeeper]),
        (Region::Dunes, [SandRam, Blowgun, DuneChief]),
        (Region::Canyon, [CliffBlade, CliffDart, CliffChief]),
    ] {
        let a = Arena::wild(r);
        for k in required {
            assert!(a.mobs.iter().any(|m| m.kind == k), "{r:?} {k:?}");
        }
    }
}
