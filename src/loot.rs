//! Unclaimed drops are transient per-character state, never duplicated on reload.
use crate::{
    auto::Pilot,
    character::Character,
    input::InputQueue,
    inventory::{Bag, Item, Stack},
    movement::Hero,
    progression::Progress,
    quests::Quests,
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

// Count the accepted portion only. Neither filtering nor surplus quest cargo
// means the player has run out of space.
#[derive(Default, Debug, PartialEq, Eq)]
struct Pickup {
    gold: u64,
    sand: u64,
    overflow: bool,
}

#[derive(Component, Default)]
pub struct Journal {
    pub drops: Vec<Drop>,
    pub lines: VecDeque<String>,
    pub rare: Option<Item>,
    pub sand_chime: bool,
    pub milestone: Option<String>,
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
    fn pickup(
        &mut self,
        bag: &mut Bag,
        quests: &mut Quests,
        scene: Scene,
        pos: Vec3,
        manual: bool,
    ) -> Pickup {
        let mut received = Vec::new();
        let mut pickup = Pickup::default();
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
            // Several foxes can drop tags in one swing. Credit each successful
            // pickup before checking the next, including stacks from older kills.
            let mut offered = d.stack;
            if offered.item == Item::Quest {
                offered.count = offered.count.min(quests.cargo_remaining());
            }
            let count = bag.pickup(&mut offered, manual);
            if count > 0 {
                match d.stack.item {
                    Item::Gold => pickup.gold += u64::from(count),
                    Item::Sand => pickup.sand += u64::from(count),
                    _ => {}
                }
                d.stack.count -= count;
                quests.collect(d.stack.item, count);
                received.push(format!("{}  +{}", d.stack.item.name(), count));
                if d.stack.item.quality() == crate::inventory::Quality::Rare
                    || d.stack.item == Item::Sand
                {
                    self.rare = Some(d.stack.item);
                }
            }
            pickup.overflow |= offered.count > 0;
        }
        let needs_cargo = quests.needs_cargo();
        self.drops.retain(|d| {
            d.stack.count > 0 && d.ttl > 0 && (d.stack.item != Item::Quest || needs_cargo)
        });
        for line in received {
            self.note(line);
        }
        if pickup.overflow && self.lines.back().is_none_or(|s| s != "行囊已满") {
            self.note("行囊已满".into());
        }
        pickup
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
        &mut Quests,
        &mut Bag,
        &mut Journal,
        Option<&mut Pilot>,
    )>,
) {
    if input.paused {
        return;
    }
    for (c, mut v, mut h, mut p, mut q, mut bag, mut log, pilot) in &mut actors {
        let mut hunting = pilot.filter(|pilot| pilot.enabled());
        if let Some(pilot) = hunting.as_deref_mut() {
            pilot.stats.ticks += 1;
        }
        q.refresh_at(v.home(), p.level);
        if let Scene::Field(region) = v.scene {
            let arena = arenas.get(v.scene);
            let before = (!h.combat.kills.is_empty()).then(|| p.clone());
            for id in h.combat.kills.drain(..) {
                let Some(m) = arena.mobs.iter().find(|m| m.id() == id && m.hp == 0) else {
                    continue;
                };
                let rank = m.kind.rank();
                let xp = rank.experience(m.level);
                if let Some(pilot) = hunting.as_deref_mut() {
                    pilot.stats.kills += 1;
                    pilot.stats.xp += xp;
                }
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
                if p.gain(xp) > 0
                    && let Some(new) = q.refresh_at(v.home(), p.level)
                {
                    log.note(format!("新任务   {}", new.name()));
                }
            }
            if let Some(before) = before
                && let Some(message) = c.level_notice(&before, &p)
            {
                log.milestone = Some(message);
            }
        }
        crate::recall::finish(&mut h, &mut v, c.inn);
        let stats = p.stats();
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
}
#[test]
fn partial_loot_stays_in_the_same_scene_and_f_bypasses_filter() {
    let mut log = Journal::default();
    let mut quests = Quests::default();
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
    assert_eq!(
        log.pickup(&mut bag, &mut quests, Scene::Town, Vec3::ZERO, false),
        Pickup {
            gold: 4,
            sand: 1,
            overflow: true
        }
    );
    assert_eq!(
        (bag.gold, bag.count(Item::Sand), log.drops.len()),
        (4, 999, 2)
    );
    bag.slots.clear();
    log.pickup(&mut bag, &mut quests, Scene::Court(0), Vec3::ZERO, true);
    assert_eq!(log.drops.len(), 2);
    assert_eq!(
        log.pickup(&mut bag, &mut quests, Scene::Town, Vec3::ZERO, false),
        Pickup {
            gold: 0,
            sand: 2,
            overflow: false
        }
    );
    assert_eq!(log.drops.len(), 1);
    log.pickup(&mut bag, &mut quests, Scene::Town, Vec3::ZERO, true);
    assert_eq!(bag.count(Item::RareGear), 1);
    assert!(log.drops.is_empty());
}

#[test]
fn simultaneous_fox_drops_stop_at_the_remaining_cargo_even_after_full_bag_and_filter() {
    use crate::{
        inventory::CAPACITY,
        quests::{Npc, Quest},
        scene::Region,
    };
    let scene = Scene::Field(Region::Chama);
    for manual in [false, true] {
        let mut quests = Quests::default();
        quests.refresh(5);
        let mut bag = Bag {
            slots: vec![Stack::new(Item::RareGear, 1); CAPACITY],
            ..default()
        };
        let mut log = Journal::default();
        log.scatter(scene, Vec3::ZERO, vec![Stack::new(Item::Quest, 2)]);
        log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, false);
        assert_eq!(quests.cargo_remaining(), 3);
        assert_eq!(log.drops[0].stack.count, 2);
        bag.slots.pop();
        bag.filter.blocked_items.insert(Item::Quest);
        log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, false);
        assert_eq!(bag.count(Item::Quest), 0);
        assert_eq!(quests.cargo_remaining(), 3);
        log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, true);
        assert_eq!(quests.cargo_remaining(), 1);
        if !manual {
            bag.filter.blocked_items.clear();
        }
        // Nearby tags compete for one remaining slot. A distant tag must
        // disappear too, while the unrelated distant loot stays in place.
        log.scatter(
            scene,
            Vec3::ZERO,
            vec![Stack::new(Item::Quest, 2), Stack::new(Item::Quest, 1)],
        );
        log.scatter(
            scene,
            Vec3::X * 10.,
            vec![Stack::new(Item::Quest, 1), Stack::new(Item::Sand, 1)],
        );
        assert!(
            !log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, manual)
                .overflow
        );
        assert_eq!(bag.count(Item::Quest), 3);
        assert_eq!(quests.ready(Npc::Boatman), Some(Quest::Cargo));
        assert_eq!(log.drops.len(), 1);
        assert_eq!(log.drops[0].stack, Stack::new(Item::Sand, 1));
        assert_eq!(
            log.lines.back().unwrap(),
            &format!("{}  +1", Item::Quest.name())
        );
    }
}
