//! Persistent offline character data. No filesystem, window or transport handles.
use super::{CharacterId, InnId, LOCAL, Progress, SPAWN, WeaponId, validate_name};
use crate::{
    character::{School, Weapon},
    scene::LeaderWaits,
};
use bevy::prelude::default;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    #[serde(skip_serializing_if = "crate::endgame::Ledger::empty")]
    pub endgame: crate::endgame::Ledger,
    pub(crate) discovery: crate::waypoints::Discovery,
    /// Remaining fixed simulation steps, never a wall-clock deadline.
    #[serde(skip_serializing_if = "LeaderWaits::is_empty")]
    pub(crate) leader_waits: LeaderWaits,
    pub(crate) auto: crate::auto::History,
    pub id: CharacterId,
    pub name: String,
    pub school: School,
    pub weapon: Weapon,
    pub inn: InnId,
    pub progress: Progress,
    pub life: i32,
    pub bag: crate::inventory::Bag,
    pub quests: crate::quests::Quests,
    pub region: Option<crate::scene::Region>,
    pub city: crate::scene::City,
    /// Last safe, grounded town coordinates, independent of the bound inn.
    pub safe: [f32; 2],
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            endgame: default(),
            discovery: default(),
            leader_waits: default(),
            auto: default(),
            id: LOCAL,
            name: String::new(),
            school: School::Swordsman,
            weapon: School::Swordsman.starter(WeaponId(1)),
            inn: InnId::RAIN,
            progress: default(),
            bag: default(),
            quests: default(),
            region: None,
            city: default(),
            life: crate::combat::LIFE,
            safe: SPAWN.to_array(),
        }
    }
}
impl Profile {
    pub fn fresh(id: CharacterId, school: School) -> Self {
        let progress = Progress {
            school,
            ..default()
        };
        Self {
            id,
            school,
            weapon: school.starter(WeaponId(id.0)),
            life: progress.stats().max_life,
            progress,
            ..default()
        }
    }
    pub(super) fn validate(&self) -> Result<(), String> {
        self.progress.validate()?;
        self.bag.validate()?;
        self.quests.validate()?;
        let (_, max_seconds) = crate::inventory::EnemyRank::Leader
            .encounter()
            .respawn_seconds
            .expect("field leaders respawn naturally");
        if self
            .leader_waits
            .values()
            .any(|&ticks| !(1..=max_seconds * 60).contains(&ticks))
        {
            return Err("野外首领重生时间无效".into());
        }
        if !self.name.is_empty() && validate_name(&self.name)? != self.name {
            return Err("名号含多余空格".into());
        }
        if !self.endgame.valid()
            || !self.discovery.valid()
            || !self.auto.valid()
            || !(1..=u64::from(super::LOCAL_SLOTS)).contains(&self.id.0)
            || self.inn.destination().is_none()
            || self.region.is_some_and(|r| r.city() != self.city.scene())
            || self.progress.level < self.city.coach_level().max(self.inn.city().coach_level())
            || self.school != self.progress.school
            || !self.school.accepts(self.weapon)
            || !(1..=self.school.stats(&self.progress).max_life).contains(&self.life)
            || !self.safe.iter().all(|v| v.abs() <= 86.)
        {
            return Err("角色位置、装备或气血无效".into());
        }
        Ok(())
    }
}
