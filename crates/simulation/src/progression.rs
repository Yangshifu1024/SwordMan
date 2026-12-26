//! Saved investments determine all derived values, including unspent points.
use crate::character::School;
use bevy::prelude::Component;
use serde::{Deserialize, Serialize};

pub const MAX_LEVEL: u16 = 200;
pub const SKILL_LEVELS: [u16; 7] = [1, 30, 60, 90, 120, 150, 180];
pub const MAX_RANK: u8 = 20;
pub const MAX_ENHANCEMENT: u8 = 100;

// Keep the measured Chama route intact. Beyond it the cost increases
// by 250 XP per level. See docs/world/field-balance.md for the two rate scenarios.
const INITIAL_XP: u64 = 100;
const XP_STEP: u64 = 150;
const CHAMA_LEVEL: u16 = 15;
const LATE_XP_STEP: u64 = 100;
const PRESTIGE_XP: u64 = 30_000;
const RESPEC_PER_POINT: u64 = 5;
const GOLD_PER_STEP: u64 = 20;
const SAND_PER_STEP: [u32; 10] = [1, 2, 3, 5, 8, 12, 16, 22, 30, 40];

// Stable save order: four techniques each for offense, defense, agility and sword.
pub const QIGONG: [&str; 16] = School::Swordsman.definition().qigong;

#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    // Carries the school into detached progression views and peer snapshots.
    // Sword saves and their wire layout stay byte-compatible.
    #[serde(default, skip_serializing_if = "original")]
    pub school: School,
    pub level: u16,
    pub xp: u64,
    pub prestige: u32,
    pub prestige_xp: u64,
    pub qigong: [u8; QIGONG.len()],
    pub enhancement: u8,
}

fn original(s: &School) -> bool {
    *s == School::Swordsman
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            school: School::Swordsman,
            level: 1,
            xp: 0,
            prestige: 0,
            prestige_xp: 0,
            qigong: [0; QIGONG.len()],
            enhancement: 0,
        }
    }
}

/// Probabilities and penetration are fractions. Skill and healing modifiers
/// are multipliers. Speed is in metres per second and regen is life per kill.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    pub max_life: i32,
    pub attack: i32,
    pub defense: i32,
    pub crit: f32,
    pub crit_damage: f32,
    pub dodge: f32,
    pub speed: f32,
    pub regen: i32,
    pub penetration: f32,
    pub healing: f32,
    pub air: f32,
    pub dash: f32,
    pub reach: f32,
    pub attack_speed: f32,
    pub wave: f32,
    chain_bonus: f32,
}

impl Default for Stats {
    fn default() -> Self {
        Progress::default().stats()
    }
}

impl Stats {
    pub fn chain_multiplier(&self, chain: u16) -> f32 {
        1. + self.chain_bonus * f32::from(chain.min(10))
    }
}

impl Progress {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=MAX_LEVEL).contains(&self.level) {
            return Err("角色等级超出范围".into());
        }
        if self.current_xp() >= self.needed()
            || self.level == MAX_LEVEL && self.xp != 0
            || self.level < MAX_LEVEL && (self.prestige != 0 || self.prestige_xp != 0)
        {
            return Err("经验与等级不符".into());
        }
        if self.qigong.iter().any(|&r| r > MAX_RANK) || self.spent() > self.earned() {
            return Err("气功分配超出上限".into());
        }
        if self.enhancement > MAX_ENHANCEMENT {
            return Err("武器强化等级超出上限".into());
        }
        Ok(())
    }

    pub fn current_xp(&self) -> u64 {
        if self.level == MAX_LEVEL {
            self.prestige_xp
        } else {
            self.xp
        }
    }

    pub fn needed(&self) -> u64 {
        if self.level == MAX_LEVEL {
            PRESTIGE_XP
        } else {
            INITIAL_XP
                + XP_STEP * u64::from(self.level - 1)
                + LATE_XP_STEP * u64::from(self.level.saturating_sub(CHAMA_LEVEL))
        }
    }

    /// Return the number of ordinary levels gained. Even very large rewards
    /// need at most 199 threshold checks and one division for prestige.
    pub fn gain(&mut self, xp: u64) -> u16 {
        let start = self.level;
        let mut pool = u128::from(self.current_xp()) + u128::from(xp);
        while self.level < MAX_LEVEL {
            let cost = u128::from(self.needed());
            if pool < cost {
                self.xp = pool as u64;
                return self.level - start;
            }
            pool -= cost;
            self.level += 1;
        }
        self.xp = 0;
        let cost = u128::from(PRESTIGE_XP);
        let ranks = u32::try_from(pool / cost).unwrap_or(u32::MAX);
        self.prestige = self.prestige.saturating_add(ranks);
        self.prestige_xp = (pool % cost) as u64;
        self.level - start
    }

    pub fn tier(&self) -> usize {
        SKILL_LEVELS
            .partition_point(|&lv| lv <= self.level)
            .saturating_sub(1)
    }

    pub fn look(&self) -> u16 {
        self.level / self.school.definition().growth.look_interval
    }

    pub fn glow(&self) -> u8 {
        self.enhancement / self.school.definition().growth.glow_interval
    }

    fn earned(&self) -> u16 {
        self.level - 1 + 2 * (self.level / 10)
    }

    pub fn spent(&self) -> u16 {
        self.qigong.iter().copied().map(u16::from).sum()
    }

    pub fn points(&self) -> u16 {
        self.earned().saturating_sub(self.spent())
    }

    pub fn train(&mut self, index: usize) -> Result<(), String> {
        let rank = *self.qigong.get(index).ok_or("未知气功")?;
        if rank >= MAX_RANK {
            return Err("这门气功已修满".into());
        }
        if self.points() == 0 {
            return Err("气功点不足".into());
        }
        self.qigong[index] += 1;
        Ok(())
    }

    pub fn respec_cost(&self) -> u64 {
        u64::from(self.spent()) * RESPEC_PER_POINT
    }

    pub fn respec(&mut self, gold: &mut u64, life: &mut i32) -> Result<u16, String> {
        let returned = self.spent();
        if returned == 0 {
            return Err("尚未分配气功点".into());
        }
        let fee = self.respec_cost();
        if *gold < fee {
            return Err("金币不足".into());
        }
        *gold -= fee;
        self.qigong.fill(0);
        *life = (*life).min(self.stats().max_life);
        Ok(returned)
    }

    /// Gold and sand needed for the next single step. None at +100.
    pub fn enhance_cost(&self) -> Option<(u64, u32)> {
        let sand = *SAND_PER_STEP.get(usize::from(self.enhancement / 10))?;
        Some(((u64::from(self.enhancement) + 1) * GOLD_PER_STEP, sand))
    }

    pub fn enhance(&mut self, gold: &mut u64, sand: &mut u32) -> Result<(), String> {
        let (fee, materials) = self.enhance_cost().ok_or("武器已强化至上限")?;
        if *gold < fee {
            return Err("金币不足".into());
        }
        if *sand < materials {
            return Err("淬锋砂不足".into());
        }
        *gold -= fee;
        *sand -= materials;
        self.enhancement += 1;
        Ok(())
    }

    // Standalone previews and v1 progress fixtures use the original school.
    pub fn stats(&self) -> Stats {
        self.school.stats(self)
    }
}

impl School {
    pub fn stats(self, progress: &Progress) -> Stats {
        let base = &self.definition().growth;
        let training = &self.definition().training;
        let n = i32::from(progress.level - 1);
        let [
            power,
            pierce,
            focus,
            critical,
            vitality,
            armor,
            recovery,
            medicine,
            pace,
            evasion,
            agility,
            dash,
            reach,
            haste,
            wave,
            chain,
        ] = progress.qigong;
        let life =
            base.life + base.life_per_level * n + n * n * base.life_quadratic / base.life_divisor;
        Stats {
            max_life: life * (100 + training.life_percent * i32::from(vitality)) / 100,
            attack: base.attack
                + (base.attack_per_level * n
                    + training.attack * i32::from(power)
                    + base.attack_per_enhancement * i32::from(progress.enhancement))
                    / base.attack_divisor,
            defense: base.defense
                + n * base.defense_growth / base.defense_divisor
                + training.defense * i32::from(armor),
            crit: base.crit + training.crit * f32::from(focus),
            crit_damage: base.crit_damage + training.crit_damage * f32::from(critical),
            dodge: base.dodge + training.dodge * f32::from(evasion),
            speed: base.speed * (1. + training.speed * f32::from(pace)),
            regen: training.regen * (1 + n / 10) * i32::from(recovery),
            penetration: training.penetration * f32::from(pierce),
            healing: 1. + training.healing * f32::from(medicine),
            air: 1. + training.air * f32::from(agility),
            dash: 1. + training.dash * f32::from(dash),
            reach: 1. + training.reach * f32::from(reach),
            attack_speed: 1. + training.attack_speed * f32::from(haste),
            wave: 1. + training.wave * f32::from(wave),
            chain_bonus: training.chain_bonus * f32::from(chain),
        }
    }
}

#[cfg(test)]
mod tests;
