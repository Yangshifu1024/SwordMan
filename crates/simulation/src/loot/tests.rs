use super::*;

#[test]
fn level_gap_checks_each_recipient_and_preserves_needed_cargo_and_pity() {
    use crate::{
        character::{CharacterId, WeaponId},
        scene::{Arenas, Region},
        wild::Kind,
    };
    use bevy::ecs::system::RunSystemOnce;

    let mut world = World::new();
    world.init_resource::<InputQueue>();
    let scene = Scene::Field(Region::Chama);
    let mut arenas = Arenas::default();
    let mut fox = Demon::new(0., 96., 1, 0);
    fox.kind = Kind::Fox;
    fox.level = 5;
    fox.hp = 0;
    let id = fox.id();
    arenas.get_mut(scene).mobs = vec![fox];
    world.insert_resource(arenas);

    // 同一只狐，10 级击杀者、9 级和 11 级未出手队友各自结算。
    let [killer, eligible, overlevel] = [10, 9, 11].map(|level| {
        let who = u64::from(level);
        let mut hero = Hero::field(Region::Chama, Vec2::ZERO);
        if level == 10 {
            hero.combat.kills.push(id);
        } else {
            hero.combat.party_loot.push(id);
        }
        world
            .spawn((
                Character::swordsman(CharacterId(who), "侠客", WeaponId(who)),
                Visit { scene, ..default() },
                hero,
                Progress { level, ..default() },
                Bag {
                    pity: crate::balance::PITY_LIMIT,
                    ..default()
                },
                Journal {
                    online: true,
                    ..default()
                },
            ))
            .id()
    });
    world.run_system_once(settle).unwrap();
    for actor in [killer, overlevel] {
        let e = world.entity(actor);
        let bag = e.get::<Bag>().unwrap();
        assert_eq!(e.get::<Progress>().unwrap().xp, 0);
        assert_eq!(
            (bag.gold, bag.rng, bag.pity),
            (0, 0, crate::balance::PITY_LIMIT)
        );
        assert_eq!(bag.count(Item::Quest), 0);
        assert_eq!(
            e.get::<Quests>().unwrap().cargo_remaining(),
            3 - u32::from(actor == killer)
        );
        let log = e.get::<Journal>().unwrap();
        assert!(log.drops.is_empty());
        assert!(
            log.lines
                .iter()
                .any(|line| line.contains("赤尾狐")
                    && line.contains("低5级起无经验、金币和常规掉落"))
        );
    }
    let bag = world.get::<Bag>(eligible).unwrap();
    assert_eq!(world.get::<Progress>(eligible).unwrap().xp, 10);
    assert_eq!((bag.gold, bag.count(Item::Sand), bag.pity), (2, 1, 0));
    assert_eq!(bag.count(Item::Quest), 0);
    assert_eq!(world.get::<Quests>(eligible).unwrap().cargo_remaining(), 3);
}

#[test]
fn an_offline_sweep_uses_one_level_then_stops_paying_on_the_next_kill() {
    use crate::{
        character::{CharacterId, WeaponId},
        scene::{Arenas, Region},
        wild::Kind,
    };
    use bevy::ecs::system::RunSystemOnce;

    let mut world = World::new();
    world.init_resource::<InputQueue>();
    let scene = Scene::Field(Region::Chama);
    let mut arenas = Arenas::default();
    let mut hero = Hero::field(Region::Chama, Vec2::ZERO);
    let [first, second, next] = std::array::from_fn(|_| {
        let mut wolf = Demon::new(0., 96., 1, 0);
        wolf.kind = Kind::Wolf;
        wolf.hp = 0;
        let id = wolf.id();
        arenas.get_mut(scene).mobs.push(wolf);
        id
    });
    world.insert_resource(arenas);
    hero.combat.kills.extend([first, second]);
    let mut progress = Progress {
        level: 5,
        ..default()
    };
    progress.xp = progress.needed() - 10;
    let id = world
        .spawn((
            Character::swordsman(CharacterId(1), "侠客", WeaponId(1)),
            Visit { scene, ..default() },
            hero,
            progress,
        ))
        .id();
    world.run_system_once(settle).unwrap();
    let p = world.get::<Progress>(id).unwrap();
    assert_eq!((p.level, p.xp), (6, 10));
    let before = world.get::<Bag>(id).unwrap().clone();
    assert_eq!(before.gold, 4);
    world.get_mut::<Hero>(id).unwrap().combat.kills.push(next);
    world.run_system_once(settle).unwrap();
    assert_eq!(world.get::<Progress>(id).unwrap().xp, 10);
    assert_eq!(world.get::<Bag>(id).unwrap(), &before);
    let log = world.get::<Journal>(id).unwrap();
    assert!(log.drops.is_empty());
    assert!(log.lines.back().unwrap().contains("无经验、金币和常规掉落"));
}

#[test]
fn partial_loot_stays_in_the_same_scene_and_f_bypasses_filter() {
    let mut log = Journal::default();
    let mut quests = Quests::default();
    let mut bag = Bag {
        slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); 99],
        ..Bag::default()
    };
    bag.slots.push(Stack::new(Item::Sand, 998));
    bag.filter
        .blocked_categories
        .insert(crate::inventory::Category::Consumable);
    log.scatter(
        Scene::Town,
        Vec3::ZERO,
        vec![
            Stack::new(Item::Gold, 4),
            Stack::new(Item::Sand, 3),
            Stack::new(Item::Cake, 1),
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
    assert_eq!(bag.count(Item::Cake), 1);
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
            slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY],
            ..default()
        };
        let mut log = Journal::default();
        let slots = bag.slots.clone();
        log.scatter(scene, Vec3::X * 14., vec![Stack::new(Item::Quest, 2)]);
        bag.filter
            .blocked_categories
            .insert(crate::inventory::Category::Quest);
        log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, false);
        assert_eq!(bag.count(Item::Quest), 0);
        assert_eq!(quests.cargo_remaining(), 3);
        assert!(log.drops[0].position.x > 13.);
        for tick in 0..45 {
            assert!(
                !log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, tick == 0)
                    .overflow
            );
        }
        assert_eq!(quests.cargo_remaining(), 1);
        if !manual {
            bag.filter.blocked_categories.clear();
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
        assert_eq!(bag.slots, slots);
        assert_eq!(bag.count(Item::Quest), 0);
        assert!(!log.lines.iter().any(|s| s.contains("行囊已满")));
        assert_eq!(quests.ready(Npc::Boatman), Some(Quest::Cargo));
        assert_eq!(log.drops.len(), 1);
        assert_eq!(log.drops[0].stack, Stack::new(Item::Sand, 1));
        assert_eq!(
            log.lines.back().unwrap(),
            &format!("{}  +1", Item::Quest.name())
        );
    }
}

#[test]
fn ranged_drops_magnet_pull_respecting_filter_capacity_and_manual_f() {
    use crate::inventory::CAPACITY;
    let scene = Scene::Field(crate::scene::Region::Chama);
    let mut quests = Quests::default();
    let mut bag = Bag::default();
    bag.filter
        .blocked_categories
        .insert(crate::inventory::Category::Consumable);
    let mut log = Journal::default();
    log.scatter(
        scene,
        Vec3::X * 14.,
        vec![
            Stack::new(Item::Gold, 25),
            Stack::new(Item::Sand, 3),
            Stack::new(Item::Cake, 2),
        ],
    );
    // Allowed drops (Gold + Sand) fly in from 14m; filtered Cake stays at 14m.
    for _ in 0..45 {
        log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, false);
    }
    assert_eq!(bag.gold, 25);
    assert_eq!(bag.count(Item::Sand), 3);
    assert_eq!(bag.count(Item::Cake), 0);
    assert_eq!(log.drops.len(), 1);
    assert!(log.drops[0].position.x > 13.);

    // Pressing F once claims the filtered Cake from 14m and pulls it in.
    log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, true);
    for _ in 0..45 {
        log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, false);
    }
    assert_eq!(bag.count(Item::Cake), 2);
    assert!(log.drops.is_empty());

    // When the bag is full, distant non-stackable items do not pull or spam overflow.
    bag.slots = vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY];
    log.scatter(scene, Vec3::X * 10., vec![Stack::new(Item::Sand, 1)]);
    for _ in 0..10 {
        let p = log.pickup(&mut bag, &mut quests, scene, Vec3::ZERO, false);
        assert!(!p.overflow);
    }
    assert_eq!(log.drops.len(), 1);
    assert!(log.drops[0].position.x > 9.5);
}

#[test]
fn disabled_currency_waits_for_manual_pickup_even_within_magnet_range() {
    let mut quests = Quests::default();
    let mut bag = Bag::default();
    bag.filter
        .blocked_categories
        .insert(crate::inventory::Category::Currency);
    let mut log = Journal::default();
    log.scatter(Scene::Town, Vec3::X * 14., vec![Stack::new(Item::Gold, 5)]);
    let start = log.drops[0].position;
    for _ in 0..45 {
        log.pickup(&mut bag, &mut quests, Scene::Town, Vec3::ZERO, false);
    }
    assert_eq!(bag.gold, 0);
    assert_eq!(log.drops[0].position, start);
    log.pickup(&mut bag, &mut quests, Scene::Town, Vec3::ZERO, true);
    for _ in 0..45 {
        log.pickup(&mut bag, &mut quests, Scene::Town, Vec3::ZERO, false);
    }
    assert_eq!(bag.gold, 5);
    assert!(log.drops.is_empty());
}
