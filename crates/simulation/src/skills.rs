//! Each swing freezes its form and its caster's stats at the time of activation.
use crate::{
    character::{Range, Technique},
    combat::{HANG, Strike, in_sector},
    progression::{Progress, Stats},
};
use bevy::prelude::*;

pub const PATH_HALF_WIDTH: f32 = 0.62;
pub const DASH_START: u8 = 4;
pub const DASH_END: u8 = 11;
pub const CENTER_DEGREES: f32 = 36.;
pub const CORE_RATIO: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Skill {
    #[serde(skip)]
    pub name: &'static str,
    #[serde(skip)]
    pub effect: &'static str,
    pub tier: usize,
    pub reach: f32,
    pub degrees: f32,
    pub distance: f32,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Control {
    pub pull: Vec2,
    pub stagger: u8,
    pub slow: u8,
    pub weaken: u8,
    pub hang: u8,
    pub interrupt: bool,
    pub slam: bool,
}

impl Strike {
    pub(crate) fn technique(self) -> Technique {
        use Strike::*;
        match self {
            Light | Return | Rising | Air1 | Air2 | Air3 => Technique::Chain,
            Heavy | Plunge => Technique::Cleave,
            Dash => Technique::Rush,
            Needle | SkyNeedle => Technique::Needle,
            Weave | SkyWeave => Technique::Weave,
            Cinch | SkyCinch => Technique::Cinch,
            Ink | SkyInk => Technique::Ink,
            Vortex | SkyVortex => Technique::Vortex,
            Breeze | SkyBreeze => Technique::Breeze,
            Volley | SkyVolley => Technique::Volley,
            Pierce | SkyPierce => Technique::Pierce,
            Retreat | SkyRetreat => Technique::Retreat,
        }
    }

    pub fn slot(self) -> usize {
        let art = self.technique();
        let ground = art.definition().ground;
        art.school()
            .definition()
            .slots
            .iter()
            .position(|&s| s == ground)
            .expect("every technique needs a bound slot in its school")
    }

    pub fn base_name(self) -> &'static str {
        self.technique().definition().grades[0].name
    }

    pub fn icon(self, air: bool) -> usize {
        self.technique().definition().icons[usize::from(air)]
    }

    pub fn cooldown(self) -> u8 {
        self.technique().definition().cooldown
    }

    pub fn skill(self, p: &Progress) -> Skill {
        self.resolve(p.tier(), self.technique().school().stats(p))
    }

    // Preview and combat agree on the same form. A live swing already has
    // the caster's immutable stats, including the current qigong investment.
    pub(crate) fn resolve(self, tier: usize, stats: Stats) -> Skill {
        let grade = self.technique().definition().grades[tier];
        let (degrees, reach, distance) = match grade.range {
            Range::Arrow { reach, retreat } => (
                grade.degrees,
                if retreat > 0. || matches!(self, Self::Cinch | Self::SkyCinch) {
                    reach
                } else {
                    reach * stats.reach
                },
                retreat * stats.dash,
            ),
            Range::Combo { multiplier } => (
                grade.degrees,
                self.data().reach * multiplier * stats.reach,
                0.,
            ),
            Range::Cleave { wave, .. } if self == Self::Plunge => (360., wave * stats.wave, 0.),
            Range::Cleave { radius, .. } => (grade.degrees, radius * stats.reach, 0.),
            Range::Rush { radius, distance } => {
                (grade.degrees, radius * stats.reach, distance * stats.dash)
            }
        };
        Skill {
            name: grade.name,
            effect: grade.effect,
            tier,
            reach,
            degrees,
            distance,
        }
    }
}

/// A finite straight attack. The actual swept segment can stop short at a wall.
pub fn in_line(delta: Vec2, travel: Vec2, half_width: f32) -> bool {
    let length = travel.length();
    if length <= f32::EPSILON {
        return false;
    }
    let along = travel / length;
    (0. ..=length).contains(&delta.dot(along)) && delta.perp_dot(along).abs() <= half_width
}

impl Skill {
    pub fn center(self, kind: Strike, delta: Vec2, facing: Vec2) -> bool {
        if kind == Strike::Plunge {
            delta.length() <= self.reach * CORE_RATIO
        } else {
            in_sector(delta, facing, self.reach, CENTER_DEGREES)
        }
    }

    pub fn bonus(self, kind: Strike, central: bool, airborne: bool) -> f32 {
        let mut bonus = 1.;
        if matches!(kind, Strike::Heavy | Strike::Plunge) && self.tier >= 1 && central {
            bonus += 0.25;
        }
        if kind == Strike::Plunge && self.tier >= 3 && airborne {
            bonus += 0.25;
        }
        bonus
    }

    pub fn control(self, kind: Strike, delta: Vec2, facing: Vec2, airborne: bool) -> Control {
        let mut c = Control::default();
        let central = self.center(kind, delta, facing);
        let tier = self.tier;
        match kind {
            Strike::Return if tier >= 1 => c.pull = toward_line(delta, facing),
            Strike::Light if tier >= 2 => c.pull = toward_line(delta, facing),
            Strike::Air2 if tier >= 4 => c.pull = toward_line(delta, facing),
            Strike::Air3 if tier >= 5 => {
                c.hang = HANG + 10;
                if tier >= 6 {
                    c.pull = -delta * 0.7;
                }
            }
            Strike::Heavy | Strike::Plunge => {
                let heavy = kind == Strike::Heavy;
                if tier >= 2 && (heavy || !central) {
                    c.stagger = 32;
                }
                c.slam = tier >= 3 && heavy && airborne;
                if tier >= 4 && (heavy || central) {
                    c.weaken = 120;
                }
                if tier >= 5 {
                    c.slow = 90;
                }
            }
            Strike::Dash => {
                c.interrupt = tier >= 4;
                if tier >= 5 && central {
                    c.stagger = 36;
                }
            }
            _ => {}
        }
        c
    }

    pub fn path_finish(self, delta: Vec2, facing: Vec2) -> Control {
        let mut pull = toward_line(delta, facing);
        if self.tier >= 6 {
            pull -= facing * delta.dot(facing).min(0.) * 0.8;
        }
        Control { pull, ..default() }
    }
}

fn toward_line(delta: Vec2, facing: Vec2) -> Vec2 {
    (facing * delta.dot(facing) - delta) * 0.42
}

impl Stats {
    pub fn damage(self, kind: Strike, armor: i32, chain: u16, bonus: f32, crit: bool) -> i32 {
        let skill = match kind {
            Strike::Dash => self.dash,
            Strike::Plunge => self.wave,
            _ => 1.,
        };
        self.scaled_damage(kind.data().damage as f32, armor, chain, skill, bonus, crit)
    }
    pub(crate) fn scaled_damage(
        self,
        base: f32,
        armor: i32,
        chain: u16,
        skill: f32,
        bonus: f32,
        crit: bool,
    ) -> i32 {
        let defense = armor.max(0) as f32 * (1. - self.penetration);
        let raw = base * self.attack as f32 / 20.;
        let scale =
            self.chain_multiplier(chain) * skill * bonus * if crit { self.crit_damage } else { 1. };
        (raw * scale * 100. / (100. + defense)).round().max(1.) as i32
    }
}

#[cfg(all(test, not(headless)))]
mod tests;
