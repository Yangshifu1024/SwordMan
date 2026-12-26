use super::*;

#[test]
fn guards_and_both_boss_ranks_are_never_patrol_targets() {
    use crate::{enemy::Arena, wild::sites};
    for region in Region::ALL {
        let mut arena = Arena::wild(region);
        let anchor = sites::camps(region)
            .iter()
            .find(|s| !s.elite)
            .unwrap()
            .center;
        let camp = Camp {
            region,
            pos: anchor,
        };
        let hero = Hero::field(region, anchor);
        let mut pilot = Pilot {
            radius: 10,
            ..default()
        };
        pilot.toggle();
        // Move one ordinary escort off its static reservation to the current
        // training camp, as can happen after a player draws it down the road.
        let guard = arena
            .mobs
            .iter_mut()
            .find(|m| m.protected_pack() && !m.elite())
            .unwrap();
        guard.pos = hero.feet(1.);
        pilot.hunt(camp, anchor, &hero, 1, &arena.mobs);
        assert!(
            pilot.target.is_none(),
            "{region:?}: picked a moving guard or a guarded target"
        );
        arena.mobs.retain(|m| !m.protected_pack());
        pilot.hunt(camp, anchor, &hero, 1, &arena.mobs);
        assert!(
            pilot.target.is_some(),
            "{region:?}: no valid ordinary target"
        );
        let mut arena = Arena::wild(region);
        arena.mobs.retain(|m| m.protected_pack());
        assert!(!recommend::can_respawn(camp, 400., 1, &arena.mobs));
    }
}

#[test]
fn embroiderer_avoids_an_ineligible_bystander_on_the_last_segment() {
    let region = Region::Chama;
    let pos = vec2(0., 14.);
    let camp = Camp { region, pos };
    let mut hero = Hero::field(region, pos);
    hero.combat.silk = Some(default());
    let mut pilot = Pilot::default();
    pilot.toggle();
    let origin = hero.feet(1.);
    let mut mobs = [
        Demon::new(origin.x, origin.z + 4., 500, 0),
        Demon::new(origin.x, origin.z + 2., 500, 0),
    ];
    mobs[0].level = 20;
    assert!(pilot.hunt(camp, pos, &hero, 20, &mobs[..1]).slots[0].held);
    assert!(!pilot.hunt(camp, pos, &hero, 20, &mobs).slots[0].held);
    hero.combat.silk.as_mut().unwrap().pins = vec![(mobs[0].id(), 180); 3];
    hero.combat.cooldown[1] = 10;
    assert!(!pilot.hunt(camp, pos, &hero, 20, &mobs).slots[2].pressed);
    mobs[1].level = 20;
    assert!(pilot.hunt(camp, pos, &hero, 20, &mobs).slots[2].pressed);
}

fn silk_pack(offsets: &[Vec2]) -> (Camp, Hero, Pilot, Vec<Demon>) {
    let camp = Camp {
        region: Region::Chama,
        pos: vec2(0., 14.),
    };
    let mut hero = Hero::field(camp.region, camp.pos);
    hero.combat.silk = Some(default());
    let mut pilot = Pilot::default();
    pilot.toggle();
    let mobs = offsets
        .iter()
        .map(|offset| {
            let p = hero.feet(1.).xz() + *offset;
            let mut m = Demon::new(p.x, p.y, 500, 0);
            m.level = 200;
            m
        })
        .collect();
    (camp, hero, pilot, mobs)
}

#[test]
fn embroiderer_centers_fan_and_turns_to_the_remaining_unpinned_mob() {
    let (camp, mut hero, mut pilot, mobs) = silk_pack(&[vec2(-3., 4.), vec2(0., 6.), vec2(3., 4.)]);
    hero.combat.face = vec2(-1., 1.).normalize();
    let cast = pilot.hunt(camp, camp.pos, &hero, 200, &mobs);
    assert!(cast.slots[0].held);
    assert_eq!(cast.heading(), Vec2::Y);

    // 两个不同的针点，即使首目标残血也优先分出第三针。
    let mut mobs = mobs;
    mobs[0].hp = 1;
    hero.combat.silk.as_mut().unwrap().pins = vec![(mobs[0].id(), 160), (mobs[1].id(), 170)];
    let cast = pilot.hunt(camp, camp.pos, &hero, 200, &mobs);
    assert!(cast.slots[0].held && !cast.slots[2].pressed);
    assert_eq!(cast.heading(), Vec2::Y);
    hero.combat.silk.as_mut().unwrap().pins[0].1 = 10;
    assert!(pilot.hunt(camp, camp.pos, &hero, 200, &mobs).slots[2].pressed);
}

#[test]
fn embroiderer_can_find_a_safe_cone_beside_a_bystander() {
    let (camp, hero, mut pilot, mut mobs) = silk_pack(&[vec2(-3., 4.), vec2(3., 4.)]);
    mobs[1].level = 1;
    let cast = pilot.hunt(camp, camp.pos, &hero, 200, &mobs);
    assert!(cast.slots[0].held);
    let needle = embroidery::needle(&hero, 200);
    for (i, m) in mobs.iter().enumerate() {
        let d = (m.pos - hero.feet(1.)).xz();
        assert_eq!(
            crate::combat::in_sector(d, cast.heading(), needle.reach, needle.degrees),
            i == 0
        );
    }
}

#[test]
fn embroiderer_uses_actual_reach_and_does_not_cinch_one_fresh_pin() {
    let (camp, mut hero, mut pilot, mut mobs) = silk_pack(&[vec2(0., 6.4)]);
    assert!(!pilot.hunt(camp, camp.pos, &hero, 1, &mobs).slots[0].held);
    assert!(pilot.hunt(camp, camp.pos, &hero, 200, &mobs).slots[0].held);
    mobs[0].hp = 1;
    hero.combat
        .silk
        .as_mut()
        .unwrap()
        .pins
        .push((mobs[0].id(), 180));
    assert!(pilot.hunt(camp, camp.pos, &hero, 200, &mobs).slots[0].held);
    hero.combat
        .silk
        .as_mut()
        .unwrap()
        .pins
        .push((mobs[0].id(), 192));
    assert!(pilot.hunt(camp, camp.pos, &hero, 200, &mobs).slots[2].pressed);
}

#[test]
fn embroiderer_steps_in_only_after_the_needle_window_against_a_lone_enemy() {
    use crate::character::School;
    for (level, distance, expected) in [
        (20, 5.5, Vec2::Y),
        (60, 5.5, Vec2::Y),
        (150, 4.3, Vec2::ZERO),
        (180, 4.3, Vec2::Y),
        (200, 6., Vec2::Y),
    ] {
        let (camp, mut hero, mut pilot, mobs) = silk_pack(&[vec2(0., distance), vec2(3., 4.)]);
        let progress = Progress {
            school: School::Embroiderer,
            level,
            ..default()
        };
        hero.stats = progress.stats();
        let mut silk = hero.combat.silk.take().unwrap();
        let mut keys = [SlotInput::default(); 3];
        keys[0].held = true;
        silk.read(keys, Vec2::Y);
        silk.begin(&mut hero.combat, false, &progress);
        hero.combat.silk = Some(silk);
        let direction = |pilot: &mut Pilot, hero: &Hero, mobs: &[Demon]| {
            pilot.hunt(camp, camp.pos, hero, level, mobs).direction
        };
        assert_eq!(direction(&mut pilot, &hero, &mobs[..1]), Vec2::ZERO);
        let a = hero.combat.silk.as_mut().unwrap().action.as_mut().unwrap();
        a.age = a.duration / 2;
        assert_eq!(
            direction(&mut pilot, &hero, &mobs[..1]),
            expected,
            "{level}"
        );
        assert_eq!(direction(&mut pilot, &hero, &mobs), Vec2::ZERO);
        hero.combat
            .silk
            .as_mut()
            .unwrap()
            .action
            .as_mut()
            .unwrap()
            .index = 1;
        assert_eq!(
            direction(&mut pilot, &hero, &mobs[..1]),
            if level < 60 { Vec2::ZERO } else { expected }
        );
    }
}

#[test]
fn steer_retargets_and_throttles_replans_without_dropping_direction() {
    use crate::{enemy::Arena, wild::sites};
    let region = Region::Chama;
    let scene = Scene::Field(region);
    let mobs = Arena::wild(region).mobs;
    let pos = sites::camps(region)
        .iter()
        .find(|s| !s.elite)
        .unwrap()
        .center;
    let mut pilot = Pilot::default();
    pilot.toggle();
    pilot.checkpoint = pos;

    let goal = pos + vec2(10., 0.);
    assert!(pilot.steer(scene, pos, goal, 0.6, &mobs).is_some());
    assert_eq!(pilot.replan_cooldown, 12);

    // 轻微偏移应直接局部修补，不触发重新规划（冷却仅按步递减）。
    let nudged = goal + vec2(0.65, 0.);
    assert!(pilot.steer(scene, pos, nudged, 0.6, &mobs).is_some());
    assert_eq!(pilot.goal, nudged);
    assert_eq!(pilot.replan_cooldown, 11);

    // 冷却期内大幅变更目标仍保留旧路径并输出方向，避免卡顿或丢方向。
    let far = pos + vec2(0., 10.);
    assert!(pilot.steer(scene, pos, far, 0.6, &mobs).is_some());
    assert_eq!(pilot.goal, nudged);
    assert_eq!(pilot.replan_cooldown, 10);

    // 等待冷却归零后触发重规划并更新目标。
    for _ in 0..10 {
        let _ = pilot.steer(scene, pos, far, 0.6, &mobs);
    }
    assert_eq!(pilot.goal, far);
    assert_eq!(pilot.replan_cooldown, 12);
}
