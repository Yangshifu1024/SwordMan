use super::*;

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
