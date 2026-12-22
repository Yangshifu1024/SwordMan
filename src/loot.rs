//! Unclaimed drops are transient per-character state, never duplicated on reload.
use crate::{
    character::Character,
    input::InputQueue,
    inventory::{Bag, Item, Stack},
    movement::Hero,
    progression::Progress,
    scene::Scene,
    town::Visit,
};
use bevy::prelude::*;
use std::collections::VecDeque;
pub struct Drop {
    pub scene: Scene,
    pub position: Vec3,
    pub stack: Stack,
    ttl: u16,
}
#[derive(Component, Default)]
pub struct Journal {
    pub drops: Vec<Drop>,
    pub lines: VecDeque<String>,
    pub rare: Option<Item>,
    pub sand_chime: bool,
    pub milestone: Option<String>,
    cargo: u32,
}
impl Journal {
    pub fn note(&mut self, line: String) {
        if self.lines.len() == 4 {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }
    pub fn scatter(&mut self, scene: Scene, pos: Vec3, stacks: Vec<Stack>) {
        for (i, stack) in stacks.into_iter().enumerate() {
            self.sand_chime |= stack.item == Item::Sand;
            let delta = Vec2::from_angle(i as f32 * 2.4) * 0.32;
            self.drops.push(Drop {
                scene,
                position: pos.with_y(0.) + vec3(delta.x, 0., delta.y),
                stack,
                ttl: 60 * 120,
            });
        }
    }
    fn pickup(&mut self, bag: &mut Bag, scene: Scene, pos: Vec3, manual: bool) {
        let mut received = Vec::new();
        let mut full = false;
        for d in &mut self.drops {
            d.ttl = d.ttl.saturating_sub(1);
            let coin = d.stack.item == Item::Gold;
            let distance = d.position.distance_squared(pos);
            if d.scene != scene || distance > if coin { 16. } else { 4. } {
                continue;
            }
            if coin && distance > 0.65 {
                d.position = d.position.move_towards(pos, 0.22);
                continue;
            }
            if !manual && !bag.filter.allows(d.stack.item) {
                continue;
            }
            let count = bag.pickup(&mut d.stack, manual);
            if count > 0 {
                if d.stack.item == Item::Quest {
                    self.cargo += count;
                }
                received.push(format!("{}  +{}", d.stack.item.name(), count));
                if d.stack.item.quality() == crate::inventory::Quality::Rare
                    || d.stack.item == Item::Sand
                {
                    self.rare = Some(d.stack.item);
                }
            }
            full |= d.stack.count > 0;
        }
        self.drops.retain(|d| d.stack.count > 0 && d.ttl > 0);
        for line in received {
            self.note(line);
        }
        if full && self.lines.back().is_none_or(|s| s != "行囊已满") {
            self.note("行囊已满".into());
        }
    }
}
pub fn settle(
    input: Res<InputQueue>,
    arenas: Res<crate::scene::Arenas>,
    mut actors: Query<(
        &Character,
        &mut Visit,
        &mut Hero,
        &mut Progress,
        &mut crate::quests::Quests,
        &mut Bag,
        &mut Journal,
    )>,
) {
    if input.paused {
        return;
    }
    for (c, mut v, mut h, mut p, mut q, mut bag, mut log) in &mut actors {
        q.refresh(p.level);
        if let Scene::Field(region) = v.scene {
            let arena = arenas.get(v.scene);
            for id in h.combat.kills.drain(..) {
                let Some(m) = arena.mobs.iter().find(|m| m.id() == id && m.hp == 0) else {
                    continue;
                };
                use crate::inventory::EnemyRank::*;
                let rank = m.kind.rank();
                let xp = match rank {
                    Normal => 10,
                    Enhanced => 18,
                    Elite => 95,
                    Leader => 180,
                    Boss => 450,
                };
                q.kill(region, m.kind);
                let mut stacks = bag.field_loot(rank, m.level);
                if region == crate::scene::Region::Chama
                    && m.kind == crate::wild::Kind::Fox
                    && q.needs_cargo()
                {
                    stacks.push(Stack::new(Item::Quest, 1));
                }
                log.scatter(v.scene, m.pos, stacks);
                log.note(format!("{}  经验 +{xp}", m.kind.name()));
                let before = p.clone();
                let leveled = p.gain(xp);
                if leveled > 0 {
                    let extra = p.stats().max_life - before.stats().max_life;
                    let skills = if before.tier() != p.tier() {
                        c.slots().map(|s| s.skill(&p).name).join("   ·   ")
                    } else {
                        String::new()
                    };
                    log.milestone = Some(format!(
                        "升至 Lv.{}    气血上限 +{}    攻击 +{}    气功 +{}   {}",
                        p.level,
                        extra,
                        p.stats().attack - before.stats().attack,
                        p.points() - before.points(),
                        skills
                    ));
                    if let Some(new) = q.refresh(p.level) {
                        log.note(format!("新任务   {}", new.name()));
                    }
                }
            }
        }
        crate::recall::finish(&mut h, &mut v, c.inn);
        let stats = p.stats();
        let manual = std::mem::take(&mut h.medicine);
        let gained = bag.tick_medicine(manual, &mut h.combat.life, stats.max_life, stats.healing);
        if gained > 0 {
            log.note(format!("{}  气血 +{}", bag.quick.name(), gained));
        }
        let manual = std::mem::take(&mut h.pickup);
        if h.combat.life > 0 && !log.drops.is_empty() {
            log.pickup(&mut bag, v.scene, h.feet(1.), manual);
            if log.cargo > 0 {
                q.collect(Item::Quest, std::mem::take(&mut log.cargo));
            }
        }
    }
}
#[test]
fn partial_loot_stays_in_the_same_scene_and_f_bypasses_filter() {
    let mut log = Journal::default();
    let mut bag = Bag {
        slots: vec![Stack::new(Item::RareGear, 1); 99],
        ..Bag::default()
    };
    bag.slots.push(Stack::new(Item::Sand, 998));
    bag.filter.blocked_items.insert(Item::RareGear);
    log.scatter(
        Scene::Town,
        Vec3::ZERO,
        vec![
            Stack::new(Item::Gold, 4),
            Stack::new(Item::Sand, 3),
            Stack::new(Item::RareGear, 1),
        ],
    );
    log.pickup(&mut bag, Scene::Town, Vec3::ZERO, false);
    assert_eq!(
        (bag.gold, bag.count(Item::Sand), log.drops.len()),
        (4, 999, 2)
    );
    bag.slots.clear();
    log.pickup(&mut bag, Scene::Court(0), Vec3::ZERO, true);
    assert_eq!(log.drops.len(), 2);
    log.pickup(&mut bag, Scene::Town, Vec3::ZERO, false);
    assert_eq!(log.drops.len(), 1);
    log.pickup(&mut bag, Scene::Town, Vec3::ZERO, true);
    assert_eq!(bag.count(Item::RareGear), 1);
    assert!(log.drops.is_empty());
}
