//! Saved investments determine all derived values, including unspent points.
use crate::character::School;
use bevy::prelude::Component;
use serde::{Deserialize, Serialize};

pub const MAX_LEVEL: u16 = 200;
pub const SKILL_LEVELS: [u16; 7] = [1, 30, 60, 90, 120, 150, 180];
pub const MAX_RANK: u8 = 20;
pub const MAX_ENHANCEMENT: u8 = 100;

// Keep the measured Chama route intact. Beyond it the cost increases
// by 250 XP per level. See docs/field-balance.md for the two rate scenarios.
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
        let life = base.life + base.life_per_level * n + n * n / base.life_divisor;
        Stats {
            max_life: life * (100 + training.life_percent * i32::from(vitality)) / 100,
            attack: base.attack
                + (base.attack_per_level * n
                    + training.attack * i32::from(power)
                    + base.attack_per_enhancement * i32::from(progress.enhancement))
                    / base.attack_divisor,
            defense: base.defense
                + n * base.defense_per_ten / 10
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
mod tests {
    use super::*;

    fn at(level: u16) -> Progress {
        Progress {
            level,
            ..Progress::default()
        }
    }

    fn xp_to(level: u16) -> u64 {
        (1..level).map(|l| at(l).needed()).sum()
    }

    #[test]
    fn ordinary_levels_increase_base_stats_and_unlock_milestones() {
        let mut p = Progress::default();
        let s = p.stats();
        assert_eq!((s.max_life, s.attack, s.defense), (100, 20, 5));
        assert_eq!((s.crit, s.crit_damage, s.dodge), (0.05, 1.5, 0.03));
        assert_eq!((s.speed, s.regen), (5.4, 0));
        for level in 2..=MAX_LEVEL {
            let before = p.stats();
            let (look, tier) = (p.look(), p.tier());
            p.gain(p.needed() - 1);
            assert_eq!(p.level, level - 1);
            assert_eq!(p.gain(1), 1);
            assert_eq!(p.look() > look, level % 5 == 0);
            assert_eq!(p.tier() > tier, level % 30 == 0);
            let s = p.stats();
            assert!(
                s.max_life > before.max_life
                    && s.attack > before.attack
                    && s.defense > before.defense
            );
        }
    }

    #[test]
    fn curve_preserves_the_first_route_and_reaches_the_design_time_at_reference_rates() {
        for (level, total) in [
            (15, 15_050),
            (16, 17_250),
            (50, 240_800),
            (100, 1_094_550),
            (150, 2_573_300),
            (200, 4_677_050),
        ] {
            assert_eq!(xp_to(level), total);
            let mut p = Progress::default();
            p.gain(total - 1);
            assert_eq!(p.level, level - 1);
            assert_eq!(p.gain(1), 1);
            assert_eq!((p.level, p.current_xp()), (level, 0));
        }
        // Pure hunt and mixed patrol, measured up to 15, plus the design's
        // mixed scenario where ordinary kills contribute 70% of total XP.
        let patrol = |ticks: f64| 15_055. * 3600. * 60. / ticks;
        let ordinary = 10. * 20. * 60.;
        for rate in [patrol(147_184.), patrol(146_129.), ordinary / 0.70] {
            let hours = xp_to(MAX_LEVEL) as f64 / rate;
            assert!((200.0..=300.0).contains(&hours));
        }
        // Slow route without quests or elites is a known outlier.
        assert!(xp_to(MAX_LEVEL) as f64 / ordinary > 300.);
    }

    #[test]
    fn changing_future_thresholds_keeps_old_levels_awarded_points_and_xp() {
        for level in 1..MAX_LEVEL {
            let old_cost = 100 + 150 * u64::from(level - 1);
            let mut old = at(level);
            old.xp = old_cost - 1;
            if old.points() > 0 {
                old.train(0).unwrap();
            }
            let mut p: Progress =
                serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
            p.validate().unwrap();
            assert_eq!(p.gain(0), 0);
            assert_eq!(p, old);
            assert_eq!(p.needed() == old_cost, level <= 15);
            assert_eq!(p.gain(p.needed() - p.xp), 1);
            assert_eq!(p.points() + p.spent(), at(level + 1).points());
        }
    }

    #[test]
    fn multi_level_rewards_carry_the_remainder_and_reloading_cannot_duplicate_points() {
        for (level, points) in [
            (1, 0),
            (5, 4),
            (10, 11),
            (50, 59),
            (100, 119),
            (150, 179),
            (199, 236),
            (200, 239),
        ] {
            assert_eq!(at(level).points(), points);
        }
        let mut p = at(9);
        p.train(0).unwrap();
        let before = p.points();
        assert_eq!(p.gain(at(9).needed() + at(10).needed() + 17), 2);
        assert_eq!((p.level, p.xp, p.points()), (11, 17, before + 4));
        let bytes = serde_json::to_vec(&p).unwrap();
        let mut restored: Progress = serde_json::from_slice(&bytes).unwrap();
        restored.validate().unwrap();
        restored.gain(0);
        assert_eq!(restored, p);
        assert_eq!(restored.points() + restored.spent(), at(11).points());
    }

    #[test]
    fn overflow_enters_prestige_with_no_extra_ordinary_rewards() {
        let mut p = Progress::default();
        let cost = at(200).needed();
        assert_eq!(p.gain(xp_to(200) + 2 * cost + 13), 199);
        assert_eq!((p.level, p.xp, p.prestige, p.current_xp()), (200, 0, 2, 13));
        assert_eq!(p.gain(cost - 13), 0);
        assert_eq!((p.prestige, p.current_xp()), (3, 0));
        p.gain(u64::MAX);
        p.validate().unwrap();
        assert_eq!(p.prestige, u32::MAX);
        assert_eq!((p.points(), p.look(), p.tier()), (239, 40, 6));
        assert_eq!(p.stats(), at(200).stats());
    }

    #[test]
    fn invalid_progress_is_rejected_before_play() {
        for p in [
            at(0),
            at(201),
            Progress {
                xp: at(1).needed(),
                ..at(1)
            },
            Progress { xp: 1, ..at(200) },
            Progress {
                prestige: 1,
                ..at(199)
            },
            Progress {
                prestige_xp: 1,
                ..at(199)
            },
            Progress {
                prestige_xp: at(200).needed(),
                ..at(200)
            },
            Progress {
                enhancement: 101,
                ..at(1)
            },
            Progress {
                qigong: [1; 16],
                ..at(1)
            },
        ] {
            assert!(p.validate().is_err(), "{p:?}");
        }
        let mut p = at(200);
        p.qigong[0] = 21;
        assert!(p.validate().is_err());
    }

    #[test]
    fn qigong_builds_change_their_intended_stats() {
        let build = |indices: &[usize]| {
            let mut p = at(50);
            for &index in indices {
                p.train(index).unwrap();
            }
            assert_eq!(p.points() + p.spent(), 59);
            p.stats()
        };
        let base = build(&[]);
        let crit = build(&[0, 1, 2, 3]);
        assert!(crit.attack > base.attack && crit.penetration > 0.);
        assert!(crit.crit > base.crit && crit.crit_damage > base.crit_damage);
        let tank = build(&[4, 5, 6, 7]);
        assert!(tank.max_life > base.max_life && tank.defense > base.defense);
        assert!(tank.regen > 0 && tank.healing > 1.);
        let agile = build(&[8, 9, 10]);
        assert!(agile.speed > base.speed && agile.dodge > base.dodge && agile.air > 1.);
        let wave = build(&[11, 12, 14]);
        assert!(wave.dash > 1. && wave.reach > 1. && wave.wave > 1.);
        let rapid = build(&[8, 13, 15]);
        assert!(rapid.attack_speed > 1. && rapid.speed > base.speed);
        assert_eq!(rapid.chain_multiplier(0), 1.);
        assert!(rapid.chain_multiplier(5) > rapid.chain_multiplier(4));
        assert_eq!(rapid.chain_multiplier(10), rapid.chain_multiplier(93));
    }

    #[test]
    fn training_and_respec_conserve_points_and_only_charge_on_success() {
        assert!(at(1).train(0).is_err());
        let mut p = at(50);
        assert!(p.train(QIGONG.len()).is_err());
        for _ in 0..20 {
            p.train(4).unwrap();
        }
        assert!(p.train(4).is_err());
        assert_eq!((p.points(), p.spent(), p.respec_cost()), (39, 20, 100));
        let mut life = p.stats().max_life;
        let mut gold = 99;
        assert!(p.respec(&mut gold, &mut life).is_err());
        assert_eq!((gold, p.spent(), life), (99, 20, p.stats().max_life));
        gold = 110;
        assert_eq!(p.respec(&mut gold, &mut life).unwrap(), 20);
        assert_eq!((gold, p.points(), life), (10, 59, at(50).stats().max_life));
        assert!(p.respec(&mut gold, &mut life).is_err());
        assert_eq!(gold, 10);
    }

    #[test]
    fn enhancement_costs_and_appearance_progress_independently() {
        let mut p = at(4);
        let (mut gold, mut sand) = (20, 0);
        assert!(p.enhance(&mut gold, &mut sand).is_err());
        assert_eq!((gold, sand, p.enhancement), (20, 0, 0));
        (gold, sand) = (101_000, 1_390);
        for n in 1..=100 {
            let attack = p.stats().attack;
            p.enhance(&mut gold, &mut sand).unwrap();
            assert!(p.stats().attack > attack);
            assert_eq!((p.look(), p.glow()), (0, n / 5));
            if n == 5 {
                assert_eq!((gold, sand), (100_700, 1_385));
            }
        }
        assert_eq!((gold, sand), (0, 0));
        p.gain(p.needed());
        assert_eq!((p.look(), p.glow()), (1, 20));
        (gold, sand) = (5_000, 100);
        assert_eq!(p.enhance_cost(), None);
        assert!(p.enhance(&mut gold, &mut sand).is_err());
        assert_eq!((gold, sand, p.enhancement), (5_000, 100, 100));
    }
}
