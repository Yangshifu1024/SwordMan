//! Unclaimed drops belong to a single character. The server checkpoints their remaining lifetime.
use crate::{
    auto::Pilot,
    character::Character,
    enemy::{Demon, MobId},
    input::InputQueue,
    inventory::{Bag, Item, Stack},
    movement::Hero,
    progression::Progress,
    quests::Quests,
    scene::Scene,
    town::Visit,
};
use bevy::prelude::*;
use std::collections::{HashMap, VecDeque};

#[cfg(test)]
mod hit_cost;

const LINE_COUNT: usize = 4;
const COLLECT_SQ: f32 = 4.;
const COIN_COLLECT_SQ: f32 = 0.65;
const PULL_SQ: f32 = 18. * 18.;
const PULL_SPEED: f32 = 0.36;

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Drop {
    pub scene: Scene,
    pub position: Vec3,
    pub stack: Stack,
    ttl: u16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pulled: bool,
}
impl Drop {
    /// Strip per-tick countdown and flying drop movement from durability
    /// comparisons while preserving scene, item stack, and active existence.
    #[cfg(any(headless, test))]
    pub(crate) fn coalesce_for_durable(&mut self) {
        self.position = Vec3::ZERO;
        self.ttl = u16::from(self.ttl != 0);
        self.pulled = false;
    }
    #[cfg(any(headless, test))]
    pub(crate) fn matches_durable(&self, other: &Self) -> bool {
        self.scene == other.scene
            && self.stack == other.stack
            && u16::from(self.ttl != 0) == other.ttl
    }
}

// Count the accepted portion only. Neither filtering nor surplus quest cargo
// means the player has run out of space.
#[derive(Default, Debug, PartialEq, Eq)]
struct Pickup {
    gold: u64,
    sand: u64,
    overflow: bool,
}

#[derive(Component, Default, serde::Serialize, serde::Deserialize)]
pub struct Journal {
    #[serde(default)]
    pub serial: u64,
    #[serde(skip)]
    pub online: bool,
    pub drops: Vec<Drop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<(u32, Result<crate::services::Effect, String>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<(u64, String)>,
    pub lines: VecDeque<String>,
    pub rare: Option<Item>,
    pub sand_chime: bool,
    pub milestone: Option<String>,
}
impl Journal {
    pub fn note(&mut self, line: String) {
        self.serial = self.serial.saturating_add(1);
        if self.lines.len() >= if self.online { 32 } else { LINE_COUNT } {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }
    pub fn scatter(&mut self, scene: Scene, pos: Vec3, stacks: Vec<Stack>) {
        for (i, stack) in stacks.into_iter().enumerate() {
            if self.online {
                self.note(format!("掉落  {} ×{}", stack.item.name(), stack.count));
            }
            self.sand_chime |= stack.item == Item::Sand;
            let delta = Vec2::from_angle(i as f32 * 2.4) * 0.32;
            self.drops.push(Drop {
                scene,
                position: pos.with_y(0.) + vec3(delta.x, 0., delta.y),
                stack,
                ttl: 60 * 120,
                pulled: false,
            });
        }
    }
    fn pickup(
        &mut self,
        bag: &mut Bag,
        quests: &mut Quests,
        scene: Scene,
        pos: Vec3,
        manual: bool,
    ) -> Pickup {
        let mut received = [None; 32];
        let received = &mut received[..if self.online { 32 } else { LINE_COUNT }];
        let mut next = 0;
        let mut pickup = Pickup::default();
        for d in &mut self.drops {
            d.ttl = d.ttl.saturating_sub(1);
            if d.scene != scene {
                d.pulled = false;
                continue;
            }
            let distance = (d.position - pos).xz().length_squared();
            if distance > PULL_SQ || (d.position.y - pos.y).abs() > 6. {
                d.pulled = false;
                continue;
            }
            let coin = d.stack.item == Item::Gold;
            let quest_item = d.stack.item.category() == crate::inventory::Category::Quest;
            let can_fit = if quest_item {
                quests.needs_cargo()
            } else {
                bag.can_accept(d.stack.item)
            };
            if manual && can_fit {
                d.pulled = true;
            }
            let bypass = manual || d.pulled;
            let collect_sq = if coin { COIN_COLLECT_SQ } else { COLLECT_SQ };
            if distance > collect_sq {
                if (bypass || bag.filter.allows(d.stack.item)) && can_fit {
                    let moved = d.position.xz().move_towards(pos.xz(), PULL_SPEED);
                    d.position.x = moved.x;
                    d.position.z = moved.y;
                } else {
                    d.pulled = false;
                }
                continue;
            }
            if !bypass && !bag.filter.allows(d.stack.item) {
                continue;
            }
            // 多只赤尾狐同时掉落时，逐份核对剩余目标，满包不影响任务进度。
            let count = if quest_item {
                quests.collect(d.stack.item, d.stack.count)
            } else {
                let mut offered = d.stack;
                let accepted = bag.pickup(&mut offered, bypass);
                pickup.overflow |= offered.count > 0;
                accepted
            };
            if count > 0 {
                match d.stack.item {
                    Item::Gold => pickup.gold += u64::from(count),
                    Item::Sand => pickup.sand += u64::from(count),
                    _ => {}
                }
                d.stack.count -= count;
                received[next] = Some(Stack::new(d.stack.item, count));
                next = (next + 1) % received.len();
                if d.stack.item.quality() == crate::inventory::Quality::Rare {
                    self.rare = Some(d.stack.item);
                }
            }
            if d.stack.count > 0 {
                d.pulled = false;
            }
        }
        let needs_cargo = quests.needs_cargo();
        self.drops.retain(|d| {
            d.stack.count > 0 && d.ttl > 0 && (d.stack.item != Item::Quest || needs_cargo)
        });
        received.rotate_left(next);
        for stack in received.iter().flatten() {
            self.note(format!("{}  +{}", stack.item.name(), stack.count));
        }
        if pickup.overflow && self.lines.back().is_none_or(|s| s != "行囊已满") {
            self.note("行囊已满".into());
        }
        pickup
    }
}

// A normal swing appends life IDs in mob traversal order. Scan that order
// once without allocating. A dash can finish on earlier slots, and the arena
// can reorder or respawn between systems. In that case index only outstanding
// lives, then replay the original events so loot RNG and quest order never shift.
fn fallen<'a>(mobs: &'a [Demon], kills: &[MobId]) -> impl Iterator<Item = &'a Demon> {
    // A reversed arena is still ordered. Walk it backwards if its last
    // slot is the first kill. Other permutations fall back to the index.
    let backwards = kills.len() > 1 && mobs.last().is_some_and(|m| m.id() == kills[0]);
    let mut rest = mobs.iter();
    let mut index = None;
    kills.iter().enumerate().filter_map(move |(i, id)| {
        if index.is_none() {
            let matches = |m: &&Demon| m.hp == 0 && m.id() == *id;
            if let Some(m) = if backwards {
                rest.rfind(matches)
            } else {
                rest.find(matches)
            } {
                return Some(m);
            }
            let mut pending: HashMap<_, _> = kills[i..].iter().map(|&id| (id, None)).collect();
            for m in mobs.iter().filter(|m| m.hp == 0) {
                if let Some(slot) = pending.get_mut(&m.id()) {
                    *slot = Some(m);
                }
            }
            index = Some(pending);
        }
        index.as_ref()?[id]
    })
}

type LootRecipient<'a> = (
    &'a Character,
    &'a mut Visit,
    &'a mut Hero,
    &'a mut Progress,
    &'a mut Quests,
    &'a mut Bag,
    &'a mut Journal,
    Option<&'a mut Pilot>,
);

pub fn settle(
    #[cfg(headless)] operations: Option<Res<crate::authority::operator::Operations>>,
    costs: Option<ResMut<crate::simulation::Costs>>,
    input: Res<InputQueue>,
    arenas: Res<crate::scene::Arenas>,
    mut actors: Query<LootRecipient>,
) {
    let start = std::time::Instant::now();
    if input.paused {
        return;
    }
    for (c, mut v, mut h, mut p, mut q, mut bag, mut log, pilot) in &mut actors {
        let mut hunting = pilot.filter(|pilot| pilot.enabled());
        if let Some(pilot) = hunting.as_deref_mut() {
            pilot.stats.ticks += 1;
        }
        q.refresh_at(v.home(), p.level);
        if p.enhancement >= 5 {
            q.note_enhancement(p.enhancement);
        }
        if matches!(v.scene, Scene::Court(_)) && h.combat.life > 0 {
            let arena = arenas.get(v.scene);
            if !arena.mobs.is_empty()
                && arena.mobs.iter().all(|m| m.hp == 0)
                && arena.mobs.iter().any(|m| m.fallen == 20)
            {
                q.note_court_victory(v.home(), p.level);
            }
        }
        if let Scene::Field(region) = v.scene {
            let arena = arenas.get(v.scene);
            // 同一模拟步的群攻统一按结算前等级判断，避免结算顺序影响收益。
            let level = p.level;
            let combat = &h.combat;
            let before =
                (!combat.kills.is_empty() || !combat.party_loot.is_empty()).then(|| p.clone());
            let kills = fallen(&arena.mobs, &combat.kills).map(|m| (m, true));
            let shared = fallen(&arena.mobs, &combat.party_loot).map(|m| (m, false));
            for (m, kill_credit) in kills.chain(shared) {
                let rank = m.kind.rank();
                if kill_credit {
                    q.kill(region, m.kind);
                    if let Some(pilot) = hunting.as_deref_mut() {
                        pilot.stats.kills += 1;
                    }
                }
                let rewarded = crate::balance::field_rewards_allowed(level, m.level);
                let mut stacks = if rewarded {
                    bag.field_loot(rank, m.level)
                } else {
                    Vec::new()
                };
                #[cfg(headless)]
                let [exp_rate, gold_rate, item_rate] = operations.as_deref().map_or([1; 3], |op| {
                    if m.kind.is_leader() || m.kind.is_boss() {
                        op.trial_rates(c.id.0, true)
                    } else {
                        op.rates(c.id.0)
                    }
                });
                #[cfg(headless)]
                for stack in &mut stacks {
                    let multiple = match stack.item {
                        Item::Gold => gold_rate,
                        Item::Quest => 1,
                        _ => item_rate,
                    };
                    stack.count = stack.count.saturating_mul(multiple);
                }
                if kill_credit
                    && region == crate::scene::Region::Chama
                    && m.kind == crate::wild::Kind::Fox
                    && q.needs_cargo()
                {
                    stacks.push(Stack::new(Item::Quest, 1));
                }
                log.scatter(v.scene, m.pos, stacks);
                if !rewarded {
                    log.note(format!(
                        "{}比你低{}级，低{}级起无经验、金币和常规掉落",
                        m.kind.name(),
                        level - m.level,
                        crate::balance::FIELD_REWARD_CUTOFF
                    ));
                    continue;
                }
                let xp = rank.experience(m.level);
                #[cfg(headless)]
                let xp = xp.saturating_mul(exp_rate.into());
                if let Some(pilot) = hunting.as_deref_mut() {
                    pilot.stats.xp += xp;
                }
                log.note(format!("{}  经验 +{xp}", m.kind.name()));
                if p.gain(xp) > 0
                    && let Some(new) = q.refresh_at(v.home(), p.level)
                {
                    log.note(format!("新任务   {}", new.name()));
                }
            }
            h.combat.kills.clear();
            h.combat.party_loot.clear();
            if let Some(before) = before
                && let Some(message) = c.level_notice(&before, &p)
            {
                log.milestone = Some(message);
            }
        }
        crate::recall::finish(&mut h, &mut v, c.inn);
        let stats = c.school.stats(&p);
        let manual = std::mem::take(&mut h.medicine);
        let gained = bag.tick_medicine(manual, &mut h.combat.life, stats.max_life, stats.healing);
        if gained > 0 {
            if let Some(pilot) = hunting.as_deref_mut() {
                pilot.stats.doses += 1;
            }
            log.note(format!("{}  气血 +{}", bag.quick.name(), gained));
        }
        let manual = std::mem::take(&mut h.pickup);
        if h.combat.life > 0 && !log.drops.is_empty() {
            let pickup = log.pickup(&mut bag, &mut q, v.scene, h.feet(1.), manual);
            if let Some(mut pilot) = hunting {
                pilot.stats.gold += pickup.gold;
                pilot.stats.sand += pickup.sand;
                pilot.overflow |= pickup.overflow;
            }
        }
    }
    if let Some(mut c) = costs {
        c.0[5] = start.elapsed().as_micros() as u64;
    }
}

#[cfg(test)]
mod tests;
