//! References shared by character creation, combat and UI. Wire identities
//! remain School, Weapon and WeaponId, independent of the localized labels.
use super::{School, Weapon, WeaponId, archer, embroiderer, swordsman, umbrella};
use crate::{combat::Strike, progression::SKILL_LEVELS};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WeaponKind {
    Greatsword,
    Longbow,
    Umbrella,
    NeedleSet,
}

pub(super) struct WeaponDef {
    pub kind: WeaponKind,
    pub name: &'static str,
    pub equip: fn(WeaponId) -> Weapon,
}

impl Weapon {
    fn definition(self) -> &'static WeaponDef {
        match self {
            Self::NeedleSet(_) => &embroiderer::NEEDLES,
            Self::Raincaller(_) => &umbrella::PARASOL,
            Self::Moonchaser(_) => &archer::BOW,
            Self::Daybreak(_) => &swordsman::DAYBREAK,
        }
    }

    pub fn id(self) -> WeaponId {
        match self {
            Self::Daybreak(id)
            | Self::Moonchaser(id)
            | Self::Raincaller(id)
            | Self::NeedleSet(id) => id,
        }
    }

    pub fn name(self) -> &'static str {
        self.definition().name
    }

    pub fn kind_name(self) -> &'static str {
        match self.definition().kind {
            WeaponKind::NeedleSet => "银针与绣绷",
            WeaponKind::Umbrella => "机括墨伞",
            WeaponKind::Longbow => "反曲长弓",
            WeaponKind::Greatsword => "双手重剑",
        }
    }
}

pub struct Mount {
    pub grip: &'static str,
    pub weapon: &'static str,
    pub tip: &'static str,
}

pub struct SchoolDef {
    pub name: &'static str,
    pub manual: &'static str,
    pub scripture: &'static str,
    pub model: &'static str,
    pub mount: Mount,
    pub chapters: [&'static str; 4],
    // Preserve the original investment order for v1 character saves.
    pub qigong: [&'static str; 16],
    pub traits: [&'static str; 16],
    pub slots: [Strike; 3],
    pub(super) enabled: bool,
    pub(super) weapons: &'static [WeaponKind],
    pub(super) starter: &'static WeaponDef,
    pub(crate) growth: Growth,
    pub(crate) training: Training,
    pub(crate) combo: Option<Combo>,
}

pub(crate) struct Growth {
    pub life: i32,
    pub life_per_level: i32,
    pub life_quadratic: i32,
    pub life_divisor: i32,
    pub attack_divisor: i32,
    pub defense_growth: i32,
    pub defense_divisor: i32,
    pub attack: i32,
    pub attack_per_level: i32,
    pub attack_per_enhancement: i32,
    pub defense: i32,
    pub crit: f32,
    pub crit_damage: f32,
    pub dodge: f32,
    pub speed: f32,
    pub look_interval: u16,
    pub glow_interval: u8,
}

/// Per-rank modifiers in the same stable order as the school's qigong table.
pub(crate) struct Training {
    pub attack: i32,
    pub penetration: f32,
    pub crit: f32,
    pub crit_damage: f32,
    pub life_percent: i32,
    pub defense: i32,
    pub regen: i32,
    pub healing: f32,
    pub speed: f32,
    pub dodge: f32,
    pub air: f32,
    pub dash: f32,
    pub reach: f32,
    pub attack_speed: f32,
    pub wave: f32,
    pub chain_bonus: f32,
}

impl School {
    pub const fn definition(self) -> &'static SchoolDef {
        match self {
            Self::Swordsman => &swordsman::SCHOOL,
            Self::Embroiderer => &embroiderer::SCHOOL,
            Self::Umbrella => &umbrella::SCHOOL,
            Self::Archer => &archer::SCHOOL,
        }
    }

    pub fn starter(self, id: WeaponId) -> Weapon {
        (self.definition().starter.equip)(id)
    }

    pub fn accepts(self, weapon: Weapon) -> bool {
        let def = self.definition();
        def.enabled && weapon.id().0 != 0 && def.weapons.contains(&weapon.definition().kind)
    }
}

pub(crate) struct Combo {
    pub ground: [Strike; 3],
    pub air: [Strike; 3],
    /// Inclusive windows between consecutive ground swings. A hit is also
    /// required to branch into a heavy cut during these windows.
    pub windows: [(u8, u8); 2],
    pub launch_follow: u8,
    pub air_follow: u8,
}

/// Attack identities are independent of the input binding and HUD index.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Technique {
    Chain,
    Cleave,
    Rush,
    Volley,
    Pierce,
    Retreat,
    Ink,
    Vortex,
    Breeze,
    Needle,
    Weave,
    Cinch,
}

pub(crate) struct TechniqueDef {
    pub ground: Strike,
    pub airborne: Strike,
    pub icons: [usize; 2],
    pub hold: bool,
    pub cooldown: u8,
    pub grades: [Grade; SKILL_LEVELS.len()],
}

impl Technique {
    pub fn definition(self) -> &'static TechniqueDef {
        match self {
            Self::Chain => &swordsman::CHAIN,
            Self::Cleave => &swordsman::HEAVY,
            Self::Rush => &swordsman::DASH,
            Self::Needle => &embroiderer::NEEDLE,
            Self::Weave => &embroiderer::WEAVE,
            Self::Cinch => &embroiderer::CINCH,
            Self::Ink => &umbrella::INK,
            Self::Vortex => &umbrella::VORTEX,
            Self::Breeze => &umbrella::BREEZE,
            Self::Volley => &archer::VOLLEY,
            Self::Pierce => &archer::PIERCE,
            Self::Retreat => &archer::RETREAT,
        }
    }

    pub fn school(self) -> School {
        match self {
            Self::Chain | Self::Cleave | Self::Rush => School::Swordsman,
            Self::Needle | Self::Weave | Self::Cinch => School::Embroiderer,
            Self::Ink | Self::Vortex | Self::Breeze => School::Umbrella,
            Self::Volley | Self::Pierce | Self::Retreat => School::Archer,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Range {
    Arrow { reach: f32, retreat: f32 },
    Combo { multiplier: f32 },
    Cleave { radius: f32, wave: f32 },
    Rush { radius: f32, distance: f32 },
}

#[derive(Clone, Copy)]
pub(crate) struct Grade {
    pub name: &'static str,
    pub effect: &'static str,
    pub degrees: f32,
    pub range: Range,
}
