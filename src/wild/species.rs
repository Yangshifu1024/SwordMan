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
    Drop(f32),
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
    pub const FIELD: [Kind; 108] = [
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
        FrostWolf,
        Lumberjack,
        Needler,
        BoughAxe,
        Otter,
        IceThief,
        Netter,
        HookElder,
        MineBeast,
        Pickaxe,
        Riveter,
        ChainChief,
        Ibex,
        Pikeman,
        FlagGuard,
        BannerChief,
        IceGuard,
        Golem,
        BellCaster,
        BronzeGiant,
        Puppeteer,
        HookArmor,
        RedArmor,
        FrostFang,
        NetGuard,
        PackFang,
        Lieutenant,
        StoneGuard,
        MoonWolf,
        RockBoar,
        FloodDragon,
        InkApe,
        RedBlade,
        SandScorpion,
        SunLion,
        SnowBear,
        IceTurtle,
        IronGiant,
        SnowApe,
        FrostSword,
        CoalDeputy,
        ReefDeputy,
        CliffDeputy,
        DuneDeputy,
        SealDeputy,
        BoughDeputy,
        HookDeputy,
        ChainDeputy,
        BannerDeputy,
        BronzeDeputy,
        CragApe,
        CliffSaber,
        StoneSlinger,
        RopeDart,
        CloudEagle,
        WingLizard,
        RopeGuard,
        StarSand,
        TwinKites,
        AstralDrake,
        BladeDoll,
        CryptGuard,
        SwordBox,
        TabletSlave,
        SwordGhost,
        RedMask,
        Ruler,
        Lamplighter,
        Judge,
        Censor,
        GlassLion,
        CloudLance,
        Reflection,
        MirrorBearer,
        SunCrane,
        Arbiter,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            HookArmor => "披甲钩匪",
            RedArmor => "赤甲刀卫",
            FrostFang => "霜背巨狼",
            NetGuard => "铁网渔卫",
            PackFang => "牙狼先锋",
            Lieutenant => "山寨副手",
            StoneGuard => "墨甲碑卒",
            MoonWolf => "啸月苍狼",
            RockBoar => "撼岳獠王",
            FloodDragon => "覆舟蛟",
            InkApe => "吞墨石魈",
            RedBlade => "断崖狂刀",
            SandScorpion => "吞沙巨蝎",
            SunLion => "赤曜铜狮",
            SnowBear => "雪鬃熊王",
            IceTurtle => "寒潭玄鼋",
            IronGiant => "熔铁巨傀",
            SnowApe => "踏雪白猿",
            FrostSword => "玄霜剑傀",
            CoalDeputy => "炭窑副寨主",
            ReefDeputy => "浪里钩手",
            CliffDeputy => "赤崖副将",
            DuneDeputy => "逐沙刀卫",
            SealDeputy => "铜闸掌旗",
            BoughDeputy => "霜林斧卫",
            HookDeputy => "冰湖钩卫",
            ChainDeputy => "炉前铁卫",
            BannerDeputy => "踏雪旗官",
            BronzeDeputy => "寒殿铜卫",
            Guard => "演武守卫",
            BronzeGuard => "铜枢卫",
            SunMirror => "镜轮傀儡",
            SealKeeper => "镇闸力士",
            SunLord => "日轮闸主",
            FrostWolf => "霜耳狼",
            Lumberjack => "伐木匪",
            Needler => "松针手",
            BoughAxe => "披枝客",
            Otter => "白背獭",
            IceThief => "凿冰盗",
            Netter => "投网客",
            HookElder => "双钩渔叟",
            MineBeast => "矿甲兽",
            Pickaxe => "短镐匪",
            Riveter => "铆钉手",
            ChainChief => "炉盔监工",
            Ibex => "角羊",
            Pikeman => "雪披枪卒",
            FlagGuard => "号旗卫",
            BannerChief => "断旗校尉",
            IceGuard => "玄甲卫",
            Golem => "冰棱傀",
            BellCaster => "悬铃使",
            BronzeGiant => "镇门铜人",
            Puppeteer => "守关偃师",
            CragApe => "山猿",
            CliffSaber => "栈道刀客",
            StoneSlinger => "飞石童子",
            RopeDart => "索桥镖师",
            CloudEagle => "破云金雕",
            WingLizard => "翼蜥",
            RopeGuard => "悬索卫",
            StarSand => "星砂使",
            TwinKites => "驭索双使",
            AstralDrake => "衔星翼龙",
            BladeDoll => "断剑傀",
            CryptGuard => "守冢人",
            SwordBox => "剑匣客",
            TabletSlave => "负碑剑奴",
            SwordGhost => "百刃剑魂",
            RedMask => "朱面卫",
            Ruler => "执尺官",
            Lamplighter => "灯阵师",
            Judge => "掌刑判官",
            Censor => "九霄狴犴",
            GlassLion => "琉璃狮",
            CloudLance => "云铠卫",
            Reflection => "照影师",
            MirrorBearer => "执镜人",
            SunCrane => "负日玄鹤",
            Arbiter => "天衡执令使",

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

    pub const fn is_leader(self) -> bool {
        matches!(self.rank(), EnemyRank::Leader)
    }
    pub const fn base(self) -> Self {
        match self {
            CoalDeputy => AxeChief,
            ReefDeputy => Claw,
            CliffDeputy => CliffChief,
            DuneDeputy => DuneChief,
            SealDeputy => SealKeeper,
            BoughDeputy => BoughAxe,
            HookDeputy => HookElder,
            ChainDeputy => ChainChief,
            BannerDeputy => BannerChief,
            BronzeDeputy => BronzeGiant,
            _ => self,
        }
    }
    pub const fn rank(self) -> EnemyRank {
        match self {
            MoonWolf | RockBoar | FloodDragon | InkApe | RedBlade | SandScorpion | SunLion
            | SnowBear | IceTurtle | IronGiant | SnowApe | FrostSword | CloudEagle
            | AstralDrake | SwordGhost | Censor | SunCrane => EnemyRank::Leader,
            PackFang | Lieutenant | StoneGuard | CoalDeputy | ReefDeputy | CliffDeputy
            | DuneDeputy | SealDeputy | BoughDeputy | HookDeputy | ChainDeputy | BannerDeputy
            | BronzeDeputy | RopeDart | TwinKites | TabletSlave | Judge | MirrorBearer => {
                EnemyRank::Elite
            }
            HookArmor | RedArmor | FrostFang | NetGuard | Armored | Beast | Tusk | Stele
            | SandRam | SunMirror | MineBeast | Ibex | Golem | CragApe | WingLizard | BladeDoll
            | RedMask | GlassLion => EnemyRank::Enhanced,
            WolfKing | Chief | Iron | AxeChief | Claw | Warden | CliffChief | DuneChief
            | SealKeeper | BoughAxe | HookElder | ChainChief | BannerChief | BronzeGiant => {
                EnemyRank::Elite
            }
            Boss | SunLord | Puppeteer | Arbiter => EnemyRank::Boss,
            _ => EnemyRank::Normal,
        }
    }
}

impl Demon {
    /// Both the 3D bar and the projected label clear helmets and carried gear.
    pub fn bar_height(&self) -> f32 {
        let h = match self.kind.base() {
            MoonWolf => 2.05,
            RockBoar => 2.1,
            FloodDragon => 2.2,
            InkApe => 2.45,
            RedBlade => 2.65,
            SandScorpion => 2.32,
            SunLion => 2.4,
            SnowBear => 2.43,
            IceTurtle => 1.85,
            IronGiant => 2.8,
            SnowApe => 2.6,
            FrostSword => 2.72,
            HookArmor | RedArmor | NetGuard | StoneGuard | Lieutenant => 2.35,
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
            FrostWolf | Otter => 1.52,
            MineBeast | Ibex => 1.88,
            BoughAxe | HookElder | ChainChief | BronzeGiant => 2.53,
            Pikeman | FlagGuard | BannerChief | BellCaster => 2.65,
            Puppeteer => 2.98,
            Arbiter => 3.2,
            CloudEagle | AstralDrake | SwordGhost | Censor | SunCrane => 2.97,
            RopeDart | TwinKites | TabletSlave | Judge | MirrorBearer => 2.65,
            CragApe | CliffSaber | StoneSlinger | WingLizard | RopeGuard | StarSand | BladeDoll
            | CryptGuard | SwordBox | RedMask | Ruler | Lamplighter | GlassLion | CloudLance
            | Reflection => 2.28,
            Lumberjack | Needler | IceThief | Netter | Pickaxe | Riveter | IceGuard | Golem => 2.15,
            _ => 1.86,
        };
        h * self.scale()
    }

    pub(crate) fn attack(&self) -> Attack {
        use Area::*;
        let scale = self.scale();
        match self.kind.base() {
            HookArmor => Attack::new(Sector(112.), 2.35, 33, 48).braced(),
            RedArmor => Attack::new(Sector(139.), 2.34, 35, 45).braced(),
            FrostFang => Attack::new(Lane(0.68), 3.05, 30, 46),
            NetGuard => Attack::new(Sector(152.), 2.52, 36, 50).braced(),
            PackFang => Attack::new(Lane(0.66), 3.18, 30, 50),
            Lieutenant => Attack::new(Sector(147.), 2.48, 36, 54).braced(),
            StoneGuard => Attack::new(Sector(167.), 2.85, 45, 57).braced(),
            MoonWolf | RockBoar | FloodDragon | InkApe | RedBlade | SandScorpion | SunLion
            | SnowBear | IceTurtle | IronGiant | SnowApe | FrostSword | CloudEagle
            | AstralDrake | SwordGhost | Censor | SunCrane => self.leader_attack(),
            CoalDeputy | ReefDeputy | CliffDeputy | DuneDeputy | SealDeputy | BoughDeputy
            | HookDeputy | ChainDeputy | BannerDeputy | BronzeDeputy => {
                unreachable!("resolved deputy")
            }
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
            SunLord | Puppeteer | Arbiter => self.sequence.pattern.attack(),
            CragApe => Attack::new(Drop(1.42), 4.45, 42, 51),
            CliffSaber => Attack::new(Sector(115.), 2.33, 26, 45),
            StoneSlinger => Attack::new(Lane(0.42), 7.65, 39, 61).projectile(),
            RopeDart => Attack::new(Lane(0.91), 5.2, 52, 70),
            WingLizard => Attack::new(Lane(0.72), 3.75, 33, 49),
            RopeGuard => Attack::new(Lane(0.55), 3.23, 32, 49),
            StarSand => Attack::new(Drop(1.53), 7.45, 48, 68),
            TwinKites => Attack::new(Lane(1.16), 4.78, 48, 59).braced(),
            BladeDoll => Attack::new(Sector(212.), 2.36, 35, 55).braced(),
            CryptGuard => Attack::new(Lane(0.59), 3.28, 32, 47),
            SwordBox => Attack::new(Lane(0.86), 7.8, 49, 68).projectile(),
            TabletSlave => Attack::new(Lane(1.22), 4.58, 57, 73).braced(),
            RedMask => Attack::new(Sector(142.), 2.49, 35, 48).braced(),
            Ruler => Attack::new(Lane(0.45), 2.66, 29, 32),
            Lamplighter => Attack::new(Drop(1.65), 7.9, 51, 66),
            Judge => Attack::new(Drop(2.14), 6.54, 60, 71).braced(),
            GlassLion => Attack::new(Drop(1.71), 4.3, 42, 57),
            CloudLance => Attack::new(Lane(0.66), 3.67, 40, 52),
            Reflection => Attack::new(Lane(0.54), 8.36, 46, 60).projectile(),
            MirrorBearer => Attack::new(Lane(1.), 5.6, 51, 63).braced(),
            FrostWolf => Attack::new(Lane(0.55), 2.65, 21, 40),
            Lumberjack => Attack::new(Sector(146.), 2.13, 30, 42),
            Needler => Attack::new(Lane(0.32), 6.4, 32, 48).projectile(),
            BoughAxe => Attack::new(Sector(198.), 3.34, 54, 67).braced(),
            Otter => Attack::new(Lane(0.46), 2.85, 19, 42),
            IceThief => Attack::new(Lane(0.43), 2.22, 26, 38),
            Netter => Attack::new(Sector(53.), 6.2, 51, 59).projectile(),
            HookElder => {
                Attack::new(Lane(0.78), 3.91, 40, if self.overhead { 14 } else { 75 }).braced()
            }
            MineBeast => Attack::new(Lane(0.76), 3.21, 39, 52),
            Pickaxe => Attack::new(Sector(102.), 1.93, 22, 37),
            Riveter => Attack::new(Lane(0.35), 8.86, 47, 59).projectile(),
            ChainChief => Attack::new(
                if self.overhead {
                    Sector(220.)
                } else {
                    Lane(1.03)
                },
                3.7,
                48,
                if self.overhead { 20 } else { 76 },
            )
            .braced(),
            Ibex => Attack::new(Lane(0.59), 3.75, 33, 51),
            Pikeman => Attack::new(Lane(0.47), 3.05, 29, 47),
            FlagGuard => Attack::new(Lane(0.33), 8.51, 36, 52).projectile(),
            BannerChief => {
                Attack::new(Lane(0.92), 4.2, 39, if self.overhead { 16 } else { 81 }).braced()
            }
            IceGuard => Attack::new(Sector(104.), 2.2, 29, 46),
            Golem => Attack::new(Sector(122.), 2.01, 32, 41),
            BellCaster => Attack::new(Drop(1.35), 7.26, 58, 56).projectile(),
            BronzeGiant => Attack::new(Sector(158.), 3.83, 57, 67).braced(),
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
                    Archer
                        | ReedBow
                        | InkSpirit
                        | CliffDart
                        | Blowgun
                        | SunMirror
                        | Needler
                        | Netter
                        | Riveter
                        | FlagGuard
                        | BellCaster
                        | StoneSlinger
                        | SwordBox
                        | Reflection
                )
            );
            match spec.area {
                Area::Ring(inner) | Area::Drop(inner) => assert!(inner > 0. && inner < spec.reach),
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
