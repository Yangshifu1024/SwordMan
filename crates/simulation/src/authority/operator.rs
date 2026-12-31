//! 复用权威存档、背包和成长校验，GM 与邮件不接受外部存档。
use super::*;
use crate::inventory::{Item, Stack};
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Adjustment {
    pub gold: i64,
    pub experience: u64,
    pub items: Vec<(Item, i32)>,
    pub level: Option<u16>,
    pub enhance: Option<u8>,
    pub respec: bool,
    pub rename: Option<String>,
    pub reset_quests: bool,
    pub recall: bool,
}
impl Adjustment {
    pub fn item_catalog() -> serde_json::Value {
        let mut items = serde_json::Map::new();
        for item in Item::MEDICINES
            .into_iter()
            .chain(Item::JUNK)
            .chain([Item::Sand])
        {
            items.insert(item.name().into(), serde_json::json!(item));
        }
        serde_json::Value::Object(items)
    }
    pub fn requires_logout(&self) -> bool {
        self.rename.is_some() || self.reset_quests || self.recall
    }
    pub fn validate_reward(&self) -> Result<(), String> {
        if self.gold < 0
            || self.items.iter().any(|(_, n)| *n <= 0)
            || self.level.is_some()
            || self.enhance.is_some()
            || self.respec
            || self.rename.is_some()
            || self.reset_quests
            || self.recall
        {
            return Err("奖励不得包含扣减或角色管理指令".into());
        }
        self.check()
    }
    pub fn has_reward(&self) -> bool {
        self.gold != 0 || self.experience != 0 || !self.items.is_empty()
    }
    fn check(&self) -> Result<(), String> {
        if self.gold.unsigned_abs() > 1_000_000_000
            || self.experience > 1_000_000_000
            || self.items.len() > 100
            || self.items.iter().any(|(item, n)| {
                matches!(item, Item::Gold | Item::Quest) || *n == 0 || n.unsigned_abs() > 99999
            })
        {
            return Err("资产变动超出允许范围".into());
        }
        Ok(())
    }
    pub(super) fn apply(&self, p: &mut Progress, bag: &mut Bag) -> Result<(), String> {
        self.check()?;
        if let Some(level) = self.level {
            if !(1..=crate::progression::MAX_LEVEL).contains(&level) {
                return Err("等级应在 1～200 之间".into());
            }
            p.level = level;
            p.xp = 0;
            if level < 200 {
                p.prestige = 0;
                p.prestige_xp = 0
            }
        }
        if self.respec {
            p.qigong.fill(0)
        }
        if let Some(rank) = self.enhance {
            p.enhancement = rank
        }
        p.gain(self.experience);
        let stacks = |positive: bool| {
            self.items
                .iter()
                .filter(|(_, n)| (*n > 0) == positive)
                .map(|(item, n)| Stack::new(*item, n.unsigned_abs()))
                .collect::<Vec<_>>()
        };
        bag.spend(self.gold.min(0).unsigned_abs(), &stacks(false))?;
        bag.grant(self.gold.max(0) as u64, &stacks(true))?;
        if bag.gold > i64::MAX as u64 {
            return Err("金币超出存储范围".into());
        }
        p.validate()?;
        bag.validate()
    }
}
pub fn adjust_saved(
    actor: u64,
    name: &str,
    save: &mut Save,
    edit: &Adjustment,
) -> Result<String, String> {
    let mut r = if save.profile.is_empty() {
        let school = serde_json::from_value(serde_json::Value::String(save.school.clone()))
            .map_err(|_| "职业无效")?;
        let mut profile = Profile::fresh(CharacterId(actor), school);
        profile.name = name.into();
        profile.progress.level = save.level.try_into().map_err(|_| "无效等级")?;
        profile.progress.xp = save.xp.try_into().map_err(|_| "无效经验")?;
        profile.bag.gold = save.gold.try_into().map_err(|_| "无效金币")?;
        profile.progress.validate()?;
        profile.life = profile.progress.stats().max_life;
        Record {
            life: profile.life,
            profile,
            scene: Scene::Town,
            point: crate::town::SPAWN,
            peace: 0,
            line: 1,
            last_raid: 0,
            cooldown: [0; 3],
            height: None,
            drops: Vec::new(),
        }
    } else {
        serde_json::from_str(&save.profile).map_err(|_| "存档格式错误")?
    };
    let p = &mut r.profile;
    if p.id.0 != actor || p.name != name || p.bag.gold != save.gold as u64 {
        return Err("角色或钱包与存档不符".into());
    }
    edit.apply(&mut p.progress, &mut p.bag)?;
    if let Some(name) = &edit.rename {
        p.name = game_core::validate_name(name)?
    }
    if edit.reset_quests {
        p.quests.reset_active();
        p.quests.validate()?
    }
    if edit.recall {
        r.scene = p.city.scene();
        r.point = p.safe.into();
        r.height = None;
    }
    r.life = r.life.min(p.progress.stats().max_life);
    p.life = r.life;
    save.level = p.progress.level.into();
    save.gold = p.bag.gold as i64;
    save.xp = p.progress.xp as i64;
    let name = p.name.clone();
    save.profile = serde_json::to_string(&r).map_err(|_| "无法保存角色")?;
    Ok(name)
}

use crate::multiplayer::{Channel, Social};
use std::sync::{Arc, RwLock};

#[derive(Default)]
pub struct Rules {
    pub base: [u32; 3],
    pub bonuses: BTreeMap<u64, [u32; 3]>,
    pub trials: BTreeMap<u64, [u32; 3]>,
    pub bosses: BTreeMap<u64, [u32; 3]>,
    pub limits: BTreeMap<u64, Vec<(Option<u64>, String, String)>>,
}
#[derive(Default, Clone, Resource)]
pub struct Operations {
    rules: Arc<RwLock<Rules>>,
    map: Arc<RwLock<Vec<serde_json::Value>>>,
    watched: Arc<RwLock<BTreeMap<u16, std::time::Instant>>>,
}
impl Operations {
    pub fn update(&self, rules: Rules) {
        *self.rules.write().unwrap() = rules;
    }
    /// 仅订阅正在查看的分线，断开或切走页面后自动停止采样。
    pub fn map(&self, line: u16) -> Vec<serde_json::Value> {
        self.watched
            .write()
            .unwrap()
            .insert(line, std::time::Instant::now());
        self.map
            .read()
            .unwrap()
            .iter()
            .filter(|r| r["分线"] == line)
            .take(4000)
            .cloned()
            .collect()
    }
    pub(super) fn watching(&self, line: u16) -> bool {
        self.watched
            .read()
            .unwrap()
            .get(&line)
            .is_some_and(|at| at.elapsed() < Duration::from_secs(5))
    }
    pub fn clear_map(&self) {
        self.map.write().unwrap().clear();
    }
    pub(crate) fn trial_rates(&self, id: u64, boss: bool) -> [u32; 3] {
        let rules = self.rules.read().unwrap();
        let bonuses = if boss { &rules.bosses } else { &rules.trials };
        bonuses
            .get(&id)
            .copied()
            .unwrap_or([1; 3])
            .map(|v| v.clamp(1, 10))
    }
    pub(super) fn publish(&self, map: Vec<serde_json::Value>) {
        *self.map.write().unwrap() = map;
    }
    pub(crate) fn rates(&self, id: u64) -> [u32; 3] {
        let rules = self.rules.read().unwrap();
        let bonus = rules.bonuses.get(&id).copied().unwrap_or_default();
        std::array::from_fn(|i| rules.base[i].max(bonus[i]).clamp(1, 10))
    }
    pub(super) fn blocked(&self, owner: u64, id: u64, action: &Social) -> Option<String> {
        let k = match action {
            Social::Market(..) => "trade",
            Social::Host(true) => "host",
            Social::Say(channel, _) => match channel {
                Channel::Nearby => "mute_near",
                Channel::World => "mute_world",
                Channel::Team => "mute_team",
                Channel::Guild => "mute_guild",
                Channel::Direct(_) => "mute_private",
            },
            _ => return None,
        };
        self.rules
            .read()
            .unwrap()
            .limits
            .get(&owner)?
            .iter()
            .find_map(|(actor, kind, message)| {
                (actor.is_none_or(|target| target == id)
                    && (kind == k || kind == "mute" && k.starts_with("mute_")))
                .then(|| message.clone())
            })
    }
}

#[cfg(test)]
mod tests;
