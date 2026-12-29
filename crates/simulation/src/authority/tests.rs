use super::*;
use crate::character::WeaponId;
use crate::{enemy::Demon, scene::Region, wild::Kind};
use protocol::{Intent, VERSION};

pub(crate) struct TestAuthority(Realm);

impl TestAuthority {
    pub(crate) fn new() -> Self {
        Self(Realm::new())
    }
    pub(crate) fn join(&mut self, id: u64, epoch: u32, name: &str) {
        self.0
            .join(
                id,
                epoch,
                name.into(),
                Save {
                    school: "Swordsman".into(),
                    profile: String::new(),
                    level: 1,
                    xp: 0,
                    gold: 0,
                },
            )
            .unwrap();
    }
    pub(crate) fn place_in_town(&mut self, id: u64, pos: Vec2) {
        let entity = self.0.players[&id].entity;
        let mut e = self.0.app.world_mut().entity_mut(entity);
        e.insert((Hero::in_town(pos), Visit::start()));
    }
    pub(crate) fn add_mob(&mut self, scene: Scene, mob: crate::enemy::Demon) {
        self.0
            .app
            .world_mut()
            .resource_mut::<Arenas>()
            .get_mut(scene)
            .mobs
            .push(mob);
    }
    pub(crate) fn mob_hp(&self, scene: Scene, idx: usize) -> i32 {
        self.0.app.world().resource::<Arenas>().get(scene).mobs[idx].hp
    }
    pub(crate) fn prepare_hunt(&mut self, id: u64) {
        field(&mut self.0, id);
        let pos = self.hero_feet(id);
        let mut fox = Demon::new(pos.x + 6., pos.z, 500, 240);
        fox.kind = Kind::Fox;
        let mut arenas = self.0.app.world_mut().resource_mut::<Arenas>();
        let arena = arenas.get_mut(FIELD);
        arena.wild = None;
        arena.mobs = vec![fox];
    }
    pub(crate) fn add_umbrella_observer(&mut self) {
        self.join(2, 1, "旁观");
        let realm = &mut self.0;
        for id in [1, 2] {
            field(realm, id);
        }
        let world = realm.app.world_mut();
        let mut caster = world.get_mut::<Hero>(realm.players[&1].entity).unwrap();
        caster.combat.face = Vec2::X;
        let origin = caster.feet(1.);
        let mut arenas = world.resource_mut::<Arenas>();
        let arena = arenas.get_mut(FIELD);
        arena.wild = None;
        arena.mobs = [(4.1, 1), (4.8, 500)]
            .into_iter()
            .map(|(x, hp)| {
                let mut m = Demon::new(origin.x + x, origin.z, hp, 250);
                m.kind = Kind::Fox;
                m
            })
            .collect();
    }
    pub(crate) fn hero_feet(&self, id: u64) -> Vec3 {
        let entity = self.0.players[&id].entity;
        self.0.app.world().get::<Hero>(entity).unwrap().feet(1.)
    }
    pub(crate) fn step(&mut self, events: Vec<Event>) -> Vec<Report> {
        self.0.step(events).unwrap()
    }
}

const FIELD: Scene = Scene::Field(Region::Chama);

fn party() -> Realm {
    party_with("Swordsman")
}

fn party_with(first: &str) -> Realm {
    let mut r = Realm::new();
    for id in 1..=2 {
        r.join(
            id,
            1,
            format!("行者{id}"),
            Save {
                school: if id == 1 { first } else { "Swordsman" }.into(),
                profile: String::new(),
                level: 1,
                xp: 0,
                gold: 0,
            },
        )
        .unwrap();
    }
    r
}

pub(super) fn keys(actor: u64, sequence: u32, pressed: u8) -> Event {
    Event {
        actor,
        epoch: 1,
        change: Change::Keys(Intent {
            version: VERSION,
            epoch: 1,
            sequence,
            axis: [0, 0],
            released: 0,
            cancel: false,
            pressed,
            held: 0,
            jump: false,
            medicine: false,
            travel: None,
        }),
    }
}

fn next(r: &mut Realm) -> Vec<Report> {
    loop {
        let frames = r.step(vec![]).unwrap();
        if !frames.is_empty() {
            return frames;
        }
    }
}
fn next_all(r: &mut Realm) -> Vec<Report> {
    loop {
        let frames = r.step(vec![]).unwrap();
        if frames.len() == r.players.len() {
            return frames;
        }
    }
}
fn snapshot(frame: &Report) -> serde_json::Value {
    serde_json::from_str(&frame.data).unwrap()
}
fn field(r: &mut Realm, id: u64) {
    let mut e = r.app.world_mut().entity_mut(r.players[&id].entity);
    let mut h = Hero::field(Region::Chama, vec2(0., 5.));
    h.combat.life = e.get::<Hero>().unwrap().combat.life;
    e.insert((
        h,
        Visit {
            scene: FIELD,
            ..default()
        },
    ));
    r.app.world_mut().resource_mut::<Arenas>().get_mut(FIELD);
}

#[test]
fn peers_are_scoped_by_scene_and_defeat_returns_to_town() {
    let mut r = party();
    let frames = next(&mut r);
    assert_eq!(snapshot(&frames[0])[4][0][0], 2);
    field(&mut r, 1);
    for f in next(&mut r) {
        assert_eq!(snapshot(&f)[4], serde_json::json!([]));
    }
    let actor = r.players[&1].entity;
    r.app
        .world_mut()
        .get_mut::<Hero>(actor)
        .unwrap()
        .combat
        .life = 0;
    let mut revive = keys(1, 1, 0);
    if let Change::Keys(i) = &mut revive.change {
        i.travel = Some(game_core::Travel::Interact);
    }
    r.command(revive).unwrap();
    let frames = next_all(&mut r);
    assert_eq!(snapshot(&frames[0])[1]["scene"], "Town");
    assert_eq!(
        snapshot(&frames[0])[2]["combat"]["life"],
        crate::combat::LIFE
    );
    assert_eq!(snapshot(&frames[1])[4][0][0], 1);
    r.command(Event {
        actor: 1,
        epoch: 1,
        change: Change::Leave,
    })
    .unwrap();
    assert_eq!(snapshot(&next(&mut r)[0])[4], serde_json::json!([]));
}

#[test]
fn party_members_get_personal_loot_for_one_shared_kill() {
    let mut r = party();
    for p in r.players.values_mut() {
        p.social.party = vec![(1, "甲".into()), (2, "乙".into())];
    }
    field(&mut r, 1);
    field(&mut r, 2);
    let mut mob = Demon::new(0., 102.2, 15, 240);
    mob.kind = Kind::Fox;
    {
        let mut arenas = r.app.world_mut().resource_mut::<Arenas>();
        let arena = arenas.get_mut(FIELD);
        arena.wild = None;
        arena.mobs = vec![mob];
    }
    for actor in [1, 2] {
        r.command(keys(actor, 1, 1)).unwrap();
        r.command(keys(actor, 1, 1)).unwrap();
        for _ in 0..4 {
            let frames = next_all(&mut r);
            let a = snapshot(&frames[0]);
            let b = snapshot(&frames[1]);
            assert_eq!(a[5], b[5]);
        }
        let hp = r.app.world().resource::<Arenas>().get(FIELD).mobs[0].hp;
        if actor == 1 {
            assert!((1..15).contains(&hp), "first hit: {hp}");
        } else {
            assert_eq!(hp, 0);
        }
    }
    let frames = next_all(&mut r);
    let first = &frames[0].saved;
    let winner = &frames[1].saved;
    assert!(first.xp > 0 && first.gold > 0);
    assert!(
        winner.xp > 0 && winner.gold > 0,
        "xp={} gold={}",
        winner.xp,
        winner.gold
    );
    let original: Record = serde_json::from_str(&winner.profile).unwrap();
    r.join(2, 2, "行者2".into(), winner.clone()).unwrap();
    r.command(keys(2, 2, 1)).unwrap();
    r.command(Event {
        actor: 2,
        epoch: 1,
        change: Change::Leave,
    })
    .unwrap();
    r.command(Event {
        actor: 2,
        epoch: 2,
        change: Change::Operation {
            sequence: 1,
            data: r#"{"gold":99999,"xp":99999}"#.into(),
        },
    })
    .unwrap();
    let back = next_all(&mut r);
    let restored: Record = serde_json::from_str(&back[1].saved.profile).unwrap();
    assert_eq!(back[1].epoch, 2);
    assert_eq!(restored.profile.progress, original.profile.progress);
    assert_eq!(restored.profile.bag, original.profile.bag);
    assert_eq!(restored.profile.weapon, original.profile.weapon);
    assert_eq!(restored.scene, FIELD);
}

#[test]
fn idle_party_leader_gets_full_xp_and_personal_loot_but_no_quest_kill() {
    use crate::{
        inventory::Item,
        quests::{Quest, Stage},
    };

    let mut r = party();
    for id in [1, 2] {
        r.players.get_mut(&id).unwrap().social.party = vec![(1, "甲".into()), (2, "乙".into())];
        field(&mut r, id);
    }
    let leader = r.players[&1].entity;
    let fighter = r.players[&2].entity;
    let w = r.app.world_mut();
    w.get_mut::<Bag>(leader).unwrap().pity = crate::balance::PITY_LIMIT;
    {
        let mut wolf = Demon::new(0., 102.2, 1, 240);
        wolf.kind = Kind::Wolf;
        let mut arenas = w.resource_mut::<Arenas>();
        let arena = arenas.get_mut(FIELD);
        arena.wild = None;
        arena.mobs = vec![wolf];
    }
    r.command(keys(2, 1, 1)).unwrap();
    for _ in 0..12 {
        r.step(vec![]).unwrap();
    }
    let w = r.app.world();
    for (entity, kills) in [(leader, 0), (fighter, 1)] {
        assert_eq!(w.get::<Progress>(entity).unwrap().xp, 10);
        assert_eq!(w.get::<Bag>(entity).unwrap().gold, 2);
        assert_eq!(
            w.get::<Quests>(entity).unwrap().stage(Quest::Wolves, 1),
            Stage::Active(kills)
        );
    }
    let bag = w.get::<Bag>(leader).unwrap();
    assert_eq!((bag.count(Item::Sand), bag.pity), (1, 0));
}

#[test]
fn party_sharing_is_measured_from_the_mob_and_does_not_extend_damage_credit() {
    use crate::inventory::{Item, Stack};
    use bevy::ecs::system::RunSystemOnce;

    let mut host = TestAuthority::new();
    for id in 1..=5 {
        host.join(id, 1, &format!("行者{id}"));
        field(&mut host.0, id);
    }
    let r = &mut host.0;
    let actor = |id| r.players[&id].entity;
    let w = r.app.world_mut();
    w.resource_mut::<rewards::Credit>().teams = (1..=4).map(|id| (id, 1)).collect();
    w.get_mut::<Hero>(actor(3)).unwrap().combat.life = 0;
    w.get_mut::<Visit>(actor(4)).unwrap().scene = Scene::Town;

    // 甲在怪物西侧 2 米，乙在东侧。第三次乙的远距离伤害不能帮队伍反超独行者。
    for (distance, rival_damage, expected_xp) in [
        (60., 9, [10, 10, 0, 0, 0]),
        (60.1, 9, [20, 10, 0, 0, 0]),
        (59., 11, [20, 10, 0, 0, 10]),
    ] {
        let mut mob = Demon::new(0., 101., 100, 240);
        mob.kind = Kind::Wolf;
        mob.hp = 0;
        let key = mob.id();
        w.resource_mut::<Arenas>().get_mut(FIELD).mobs = vec![mob];
        let mut fighter = Hero::field(Region::Chama, vec2(-2., 5.));
        fighter.combat.damage_log.push((key, 10));
        fighter.combat.kills.push(key);
        w.entity_mut(actor(1)).insert(fighter);
        let mut teammate = Hero::field(Region::Chama, vec2(distance, 5.));
        if rival_damage > 10 {
            teammate.combat.damage_log.push((key, 20));
        }
        w.entity_mut(actor(2)).insert(teammate);
        w.get_mut::<Hero>(actor(5)).unwrap().combat.damage_log = vec![(key, rival_damage)];
        w.run_system_once(rewards::distribute).unwrap();
        w.run_system_once(crate::loot::settle).unwrap();

        let xp = [1, 2, 3, 4, 5].map(|id| w.get::<Progress>(actor(id)).unwrap().xp);
        assert_eq!(xp, expected_xp, "distance={distance}");
    }
    let drops = &w.get::<Journal>(actor(2)).unwrap().drops;
    assert_eq!(drops[0].stack, Stack::new(Item::Gold, 2));
    assert_eq!(w.get::<Bag>(actor(2)).unwrap().gold, 0);
}

#[test]
fn supply_sale_uses_requested_counts_once_and_persists_the_remainder() {
    use crate::{
        inventory::{Item, Stack},
        quests::Npc,
        services::Order,
    };
    let mut r = party();
    let id = r.players[&1].entity;
    r.app
        .world_mut()
        .get_mut::<Bag>(id)
        .unwrap()
        .grant(
            0,
            &[Stack::new(Item::Sand, 1001), Stack::new(Item::Jinchuang, 8)],
        )
        .unwrap();
    r.app
        .world_mut()
        .get_mut::<Hero>(id)
        .unwrap()
        .relocate(Hero::in_town(Npc::Trader.position()));
    let sale = |sequence, count| Event {
        actor: 1,
        epoch: 1,
        change: Change::Operation {
            sequence,
            data: serde_json::to_string(&Operation::Order(Order::SellSupplies(vec![
                Stack::new(Item::Jinchuang, 3),
                Stack::new(Item::Sand, count),
            ])))
            .unwrap(),
        },
    };
    r.command(sale(1, 1002)).unwrap();
    assert_eq!(
        r.app.world().get::<Bag>(id).unwrap().count(Item::Jinchuang),
        8
    );
    r.command(sale(2, 4)).unwrap();
    r.command(sale(2, 4)).unwrap();
    let saved = next(&mut r).remove(0).saved;
    assert_eq!(saved.gold, 52);
    r.join(1, 2, "行者1".into(), saved).unwrap();
    let restored = r.app.world().get::<Bag>(r.players[&1].entity).unwrap();
    assert_eq!(restored.count(Item::Sand), 997);
    assert_eq!(restored.count(Item::Jinchuang), 5);
}

#[test]
fn smith_checks_proximity_spends_once_and_restores_equipped_weapon() {
    use crate::{
        inventory::{Item, Stack},
        quests::Npc,
        services::Order,
    };
    let mut r = party();
    let id = r.players[&1].entity;
    let (fee, sand) = Progress::default().enhance_cost().unwrap();
    r.app
        .world_mut()
        .get_mut::<Bag>(id)
        .unwrap()
        .grant(fee * 4, &[Stack::new(Item::Sand, 2 * sand)])
        .unwrap();
    let forge = |sequence| Event {
        actor: 1,
        epoch: 1,
        change: Change::Operation {
            sequence,
            data: serde_json::to_string(&Operation::Order(Order::Enhance)).unwrap(),
        },
    };
    r.command(forge(1)).unwrap();
    assert_eq!(r.app.world().get::<Bag>(id).unwrap().gold, fee * 4);
    assert!(
        r.app
            .world()
            .get::<Journal>(id)
            .unwrap()
            .receipt
            .as_ref()
            .unwrap()
            .1
            .is_err()
    );
    r.app
        .world_mut()
        .get_mut::<Hero>(id)
        .unwrap()
        .relocate(Hero::in_town(Npc::Smith.position()));
    r.command(forge(2)).unwrap();
    r.command(forge(2)).unwrap();
    let saved = next(&mut r).remove(0).saved;
    assert_eq!(saved.gold, (fee * 3) as i64);
    r.join(1, 2, "行者1".into(), saved).unwrap();
    let restored = r.app.world().entity(r.players[&1].entity);
    assert_eq!(restored.get::<Progress>().unwrap().enhancement, 1);
    assert_eq!(restored.get::<Bag>().unwrap().count(Item::Sand), sand);
    assert_eq!(
        restored.get::<Character>().unwrap().weapon,
        crate::character::School::Swordsman.starter(WeaponId(1))
    );
}

#[test]
fn idle_ground_contact_does_not_rewrite_an_unchanged_field_save() {
    let mut r = party();
    field(&mut r, 1);
    let saved = next(&mut r).remove(0).saved;
    for _ in 0..6 {
        assert_eq!(next(&mut r)[0].saved, saved);
    }
}

#[test]
fn takeover_drops_queued_input_from_previous_controller() {
    let mut r = party();
    let saved = next(&mut r).remove(0).saved;
    r.command(keys(1, 1, 1)).unwrap();
    r.join(1, 2, "行者1".into(), saved).unwrap();
    let frames = next(&mut r);
    assert!(snapshot(&frames[0])[2]["combat"]["swing"].is_null());
    assert_eq!(frames[0].ack, 0);
}

#[test]
fn four_chapters_restore_every_map_without_unlocking_a_peers_routes() {
    check_routes("Swordsman");
}

#[test]
fn embroiderer_restores_all_four_cities_and_seventeen_fields() {
    check_routes("Embroiderer");
}

fn check_routes(school: &str) {
    let mut r = party_with(school);
    let mut scenes = std::collections::BTreeSet::new();
    let mut saved = next(&mut r)[0].saved.clone();
    let mut chapters = std::collections::BTreeSet::new();
    for (i, point) in crate::waypoints::Point::all().enumerate() {
        scenes.insert(point.scene);
        chapters.insert(point.chapter);
        let mut rec: Record = serde_json::from_str(&saved.profile).unwrap();
        rec.scene = point.scene;
        rec.point = point.pos;
        rec.height = None;
        rec.peace = 220;
        rec.profile.discovery = crate::waypoints::Discovery::tour();
        saved.profile = serde_json::to_string(&rec).unwrap();
        r.join(1, i as u32 + 2, "行者1".into(), saved).unwrap();
        let frames = next(&mut r);
        saved = frames[0].saved.clone();
        let restored: Record = serde_json::from_str(&saved.profile).unwrap();
        assert_eq!(saved.school, school);
        assert_eq!(restored.scene, point.scene);
        assert!(restored.peace >= 217);
        assert!(r.players[&1].travel.known(point.scene));
        if point.scene != Scene::Town {
            assert!(!r.players[&2].travel.known(point.scene));
        }
    }
    assert_eq!(chapters.len(), 4);
    assert_eq!(
        scenes.len(),
        crate::scene::City::ALL.len() + crate::scene::Region::ALL.len()
    );
}

#[test]
fn travel_checks_level_discovery_and_individual_progress_at_each_city() {
    use crate::waypoints::{Discovery, Point};
    let mut r = party();
    let e = r.players[&1].entity;
    let actor = r.players.get_mut(&1).unwrap();
    actor.travel.discovery = Discovery::tour();
    r.app
        .world_mut()
        .entity_mut(e)
        .insert(Hero::in_town(Point::at(Scene::Town).unwrap().pos));
    next(&mut r);
    let transfer = |r: &mut Realm, scene| {
        operate(
            r.app.world_mut(),
            r.players.get_mut(&1).unwrap(),
            Operation::Waypoint(scene),
            r.tick,
        )
    };
    transfer(&mut r, Scene::Tianque);
    assert_eq!(r.app.world().get::<Visit>(e).unwrap().scene, Scene::Town);
    r.app.world_mut().get_mut::<Progress>(e).unwrap().level = 200;
    next(&mut r);
    for scene in [Scene::Chixia, Scene::Beiming, Scene::Tianque, Scene::Town] {
        transfer(&mut r, scene);
        let frames = next(&mut r);
        let rec: Record = serde_json::from_str(&frames[0].saved.profile).unwrap();
        assert_eq!(rec.scene, scene);
        assert_eq!(rec.profile.city, scene.home());
        assert_eq!(snapshot(&frames[1])[1]["scene"], "Town");
    }
    transfer(&mut r, Scene::Field(Region::Gorge));
    assert_eq!(r.app.world().get::<Visit>(e).unwrap().scene, Scene::Town);
}
#[test]
fn damage_outweighs_last_hit_and_dead_or_distant_players_are_excluded() {
    let mut r = party();
    for (i, expected) in [1, 2, 2].into_iter().enumerate() {
        field(&mut r, 1);
        field(&mut r, 2);
        let mut mob = Demon::new(0., 102.2, 15, 240);
        mob.kind = Kind::Fox;
        let id = mob.id();
        let w = r.app.world_mut();
        w.resource_mut::<Arenas>().get_mut(FIELD).mobs = vec![mob];
        for actor in 1..=2 {
            let mut h = w.get_mut::<Hero>(r.players[&actor].entity).unwrap();
            if actor == 1 && i == 1 {
                h.combat.life = 0
            }
            if actor == 1 && i == 2 {
                *h = Hero::field(Region::Chama, vec2(30., 5.))
            }
            h.combat
                .damage_log
                .push((id, if actor == 1 { 14 } else { 1 }));
            if actor == 2 {
                h.combat.kills.push(id);
            }
        }
        use bevy::ecs::system::RunSystemOnce;
        w.run_system_once(super::rewards::distribute).unwrap();
        for actor in 1..=2 {
            let h = w.get::<Hero>(r.players[&actor].entity).unwrap();
            assert_eq!(h.combat.kills.contains(&id), actor == expected);
        }
    }
}

// The solo branch receives the original PlayerCommand. The same input passes
// through both protocol directions on the server branch. Compare the actual
// decoded client snapshot, not just the server's ECS state.
#[test]
fn every_gate_matches_the_local_simulation_on_both_sides() {
    compare_gates(crate::character::School::Swordsman);
}

#[test]
fn archer_every_gate_matches_and_drops_in_flight_arrows() {
    compare_gates(crate::character::School::Archer);
}

#[test]
fn umbrella_gate_cleanup() {
    compare_gates(crate::character::School::Umbrella);
}
fn compare_gates(school: crate::character::School) {
    use crate::input::{Actions, PlayerCommand, Travel};
    let mut local = crate::tests::simulation();
    local.add_systems(
        Startup,
        (crate::town::simulation_colliders, crate::terrain::colliders),
    );
    local.finish();
    local.cleanup();
    for _ in 0..4 {
        local.update();
    }
    let solo = local
        .world_mut()
        .spawn(Character::new(school, CharacterId(1), "行者1", WeaponId(1)))
        .id();
    let mut online = Realm::new();
    online
        .join(
            1,
            1,
            "行者1".into(),
            Save {
                school: format!("{school:?}"),
                profile: String::new(),
                level: 1,
                xp: 0,
                gold: 0,
            },
        )
        .unwrap();
    let remote = online.players[&1].entity;
    let mut sequence = 0;
    for r in Region::ALL {
        let level = r.levels().0;
        let city = r.city();
        for (world, id) in [(local.world_mut(), solo), (online.app.world_mut(), remote)] {
            world.entity_mut(id).insert((
                Hero::in_city(city, r.gate()),
                Visit::in_city(city.home()),
                Progress {
                    school,
                    level,
                    ..default()
                },
                crate::tests::regions::access(r, level),
            ));
        }
        for tick in 0..30 {
            let a = Actions {
                travel: matches!(tick, 0 | 27).then_some(Travel::Interact),
                direction: if (3..8).contains(&tick) {
                    Vec2::X
                } else {
                    Vec2::ZERO
                },
                ..default()
            };
            let mut a = a;
            if school == crate::character::School::Umbrella {
                a.slots[1].pressed = tick == 12;
            }
            if school == crate::character::School::Archer {
                a.slots[0].pressed = tick == 17;
                a.slots[0].held = tick == 17;
            }
            sequence += 1;
            local
                .world_mut()
                .resource_mut::<InputQueue>()
                .submit(PlayerCommand {
                    actor: CharacterId(1),
                    actions: a,
                    sequence: sequence.into(),
                });
            local.update();
            let cmd = Event {
                actor: 1,
                epoch: 1,
                change: Change::Keys(Intent::sample(a, 1, sequence)),
            };
            let frames = online.step(vec![cmd]).unwrap();
            if let Some(frame) = frames.first() {
                let e = local.world().entity(solo);
                let expected = if tick < 27 { Scene::Field(r) } else { city };
                assert_eq!(e.get::<Visit>().unwrap().scene, expected);
                let wire = protocol::world::compact(&frame.data);
                let decoded = protocol::world::expand(wire).unwrap();
                let (profile, v, h, _, _, _, _) =
                    serde_json::from_str::<crate::multiplayer::Snapshot>(&decoded).unwrap();
                assert_eq!(v.scene, expected);
                assert_eq!(profile.school, school);
                if tick >= 27 {
                    assert!(h.combat.rain.as_ref().is_none_or(|r| r.flight.is_none()));
                    assert!(
                        local
                            .world()
                            .resource::<Arenas>()
                            .get(Scene::Field(r))
                            .arrows
                            .is_empty()
                    );
                    assert!(
                        online
                            .app
                            .world()
                            .resource::<Arenas>()
                            .get(Scene::Field(r))
                            .arrows
                            .is_empty()
                    );
                }
                let baseline = e.get::<Hero>().unwrap();
                assert!(
                    baseline.feet(1.).distance(h.feet(1.)) < 0.001,
                    "{r:?} tick {tick}"
                );
                assert_eq!(baseline.combat.life, h.combat.life);
                assert_eq!(baseline.combat.cooldown, h.combat.cooldown);
                assert_eq!(&profile.quests, e.get::<Quests>().unwrap());
                assert_eq!(&profile.progress, e.get::<Progress>().unwrap());
                assert_eq!(profile.bag.gold, e.get::<Bag>().unwrap().gold);
            }
        }
    }
}

// Replay the original campaign's combat XP in batches. Objectives use the
// game's credit functions. Every claim and coach ride crosses the wire, and
// each chapter resumes from the previous server checkpoint.
#[test]
fn continuous_campaign_matches_local_rewards_after_each_claim() {
    use crate::{
        inventory::Item,
        quests::{Npc, Quest, Quest::*},
        scene::City,
        services::Order,
    };
    // 每个角色可独立提前确认。另一名队员的快照不能当作本人的任务存档。
    fn checkpoint(r: &mut Realm, epoch: u32) -> Save {
        let accepted = r.players[&1].binding.accepted;
        for _ in 0..4 {
            if let Some(frame) = r.step(vec![]).unwrap().into_iter().find(|f| f.actor == 1) {
                assert_eq!((frame.epoch, frame.ack), (epoch, accepted));
                return frame.saved;
            }
        }
        panic!("四步内未收到角色 1 的任务快照");
    }
    fn submit(r: &mut Realm, epoch: u32, npc: Npc, order: Order) -> Record {
        let id = r.players[&1].entity;
        let scene = r.app.world().get::<Visit>(id).unwrap().scene;
        r.app
            .world_mut()
            .entity_mut(id)
            .insert(Hero::in_city(scene, npc.position()));
        r.command(Event {
            actor: 1,
            epoch,
            change: Change::Operation {
                sequence: r.players[&1].binding.accepted + 1,
                data: serde_json::to_string(&Operation::Order(order)).unwrap(),
            },
        })
        .unwrap();
        serde_json::from_str(&checkpoint(r, epoch).profile).unwrap()
    }
    let mut r = party();
    let mut xp = include_str!("../../../../docs/world/m17/routes.csv")
        .lines()
        .filter(|l| l.starts_with("continuous,mixed,"))
        .map(|l| l.split(',').nth(6).unwrap().parse::<u64>().unwrap());
    for (i, city) in [City::Qingmo, City::Chixia, City::Beiming, City::Tianque]
        .into_iter()
        .enumerate()
    {
        let epoch = i as u32 + 1;
        if i > 0 {
            assert_eq!(
                submit(&mut r, epoch, Npc::Clerk, Order::CoachRide(city)).scene,
                city.scene()
            );
        }
        let id = r.players[&1].entity;
        r.app
            .world_mut()
            .get_mut::<Progress>(id)
            .unwrap()
            .gain(xp.next().unwrap());
        for task in Quest::at(city).into_iter().filter(|q| q.kind().is_main()) {
            let e = r.app.world().entity(id);
            let mut p = e.get::<Progress>().unwrap().clone();
            let mut b = e.get::<Bag>().unwrap().clone();
            let mut q = e.get::<Quests>().unwrap().clone();
            q.refresh_at(city, p.level);
            let d = task.details();
            let target = match task {
                Wolves => Some((Region::Chama, Kind::Wolf)),
                MorningBell => None,
                Caravan => {
                    q.kill(Region::Chama, Kind::Iron);
                    q.rescue().unwrap();
                    None
                }
                Cargo => {
                    q.collect(Item::Quest, d.target.into());
                    None
                }
                Outpost => Some((Region::Chama, Kind::Bandit)),
                HerbAid => Some((Region::Chama, Kind::WolfKing)),
                FirstForge => {
                    q.note_enhancement(5);
                    None
                }
                FordLedger => Some((Region::Chama, Kind::Chief)),
                Pine => Some((Region::Pine, Kind::Beast)),
                ChainWolf => Some((Region::Chama, Kind::MoonWolf)),
                Reed => Some((Region::Reed, Kind::Raider)),
                MistTrial => {
                    q.note_court_victory(City::Qingmo, p.level);
                    None
                }
                HomeBoat => Some((Region::Reed, Kind::Hook)),
                PlankBell => Some((Region::Pine, Kind::Charcoal)),
                OldKiln => Some((Region::Pine, Kind::Tusk)),
                FakeSeal => Some((Region::Pine, Kind::AxeChief)),
                SunkenBell => Some((Region::Reed, Kind::Claw)),
                KilnBoar => Some((Region::Pine, Kind::RockBoar)),
                Gorge => Some((Region::Gorge, Kind::Boss)),
                Breakthrough => {
                    q.note_court_victory(City::Qingmo, p.level);
                    None
                }
                StoneStele => Some((Region::Gorge, Kind::Warden)),
                RiverCroc => Some((Region::Reed, Kind::FloodDragon)),
                FourGates => None,
                BrokenStele => Some((Region::Gorge, Kind::InkApe)),
                Cart => Some((Region::Canyon, Kind::CliffBlade)),
                DryCanal | PoplarRope | WaterAtlas => None,
                NightMarket => Some((Region::Canyon, Kind::CliffBlade)),
                RedForge => {
                    q.note_enhancement(25);
                    None
                }
                WaterMap => Some((Region::Canyon, Kind::CliffDart)),
                SandTrial => {
                    q.note_court_victory(City::Chixia, p.level);
                    None
                }
                CanyonLedger => Some((Region::Canyon, Kind::CliffChief)),
                RedRaiders => Some((Region::Canyon, Kind::RedArmor)),
                Oasis => Some((Region::Dunes, Kind::Blowgun)),
                OasisSeeds => Some((Region::Dunes, Kind::SandRam)),
                CanyonBlade => Some((Region::Canyon, Kind::RedBlade)),
                CamelBells => Some((Region::Dunes, Kind::Blowgun)),
                DuneSluice => Some((Region::Dunes, Kind::DuneChief)),
                WindShelter => Some((Region::Dunes, Kind::SandRam)),
                Sluice => Some((Region::Sun, Kind::BronzeGuard)),
                DuneScorpion => Some((Region::Dunes, Kind::SandScorpion)),
                StoneDial => Some((Region::Sun, Kind::SunMirror)),
                SandMastery => {
                    q.note_court_victory(City::Chixia, p.level);
                    None
                }
                GateKey => Some((Region::Sun, Kind::SealKeeper)),
                Sun => Some((Region::Sun, Kind::SunLord)),
                BronzeLion => Some((Region::Sun, Kind::SunLion)),
                SnowTracks => Some((Region::Frost, Kind::Lumberjack)),
                MirrorSeal => Some((Region::Lake, Kind::Netter)),
                SwordLedger => Some((Region::Mine, Kind::ChainChief)),
                FalseOrder => Some((Region::Ridge, Kind::BannerChief)),
                BronzeBells => Some((Region::Palace, Kind::BronzeGiant)),
                NorthernFire => Some((Region::Palace, Kind::Puppeteer)),
                LastLetter => Some((Region::Skyway, Kind::CliffSaber)),
                StarDial => Some((Region::Stars, Kind::StarSand)),
                LostNames => Some((Region::Tombs, Kind::TabletSlave)),
                RedSeal => Some((Region::Citadel, Kind::Judge)),
                Covenant => Some((Region::Empyrean, Kind::MirrorBearer)),
                SkyGate => Some((Region::Empyrean, Kind::Arbiter)),
                Letter | EmptyBags | Beacons | Receipt | Ledgers => None,
            };
            if let Some((region, kind)) = target {
                for _ in 0..d.target {
                    q.kill(region, kind);
                }
            }
            for _ in 0..3 {
                match city {
                    City::Qingmo => {
                        for (pos, y) in [
                            (vec2(0., 3.7), 0.),
                            (vec2(54., 42.5), 0.),
                            (vec2(-57., 31.), 3.35),
                        ] {
                            q.inspect_qingmo(None, pos, y);
                        }
                        for pos in [
                            vec2(-25., 135.),
                            vec2(-68., 72.),
                            vec2(15., 90.),
                            vec2(65., 135.),
                        ] {
                            q.inspect_qingmo(Some(Region::Chama), pos, 0.);
                        }
                    }
                    City::Chixia => {
                        for (pos, y) in [
                            (vec2(39., -33.), 0.),
                            (vec2(20.5, 0.), 0.),
                            (vec2(-42., 31.), 3.55),
                            (vec2(-48., 41.), 0.),
                            (vec2(0., 57.), 0.),
                        ] {
                            q.inspect_chixia(None, pos, y);
                        }
                    }
                    City::Beiming => {
                        q.investigate(None, vec2(-14., -4.));
                    }
                    City::Tianque => {
                        q.inspect_sky(None, vec2(-14., -4.));
                    }
                }
                for region in Region::ALL.into_iter().filter(|r| r.city() == city.scene()) {
                    for &(_, pos) in crate::terrain::stops(region) {
                        match city {
                            City::Qingmo => {
                                q.inspect_qingmo(
                                    Some(region),
                                    pos,
                                    crate::terrain::height(region, pos),
                                );
                            }
                            City::Chixia => {
                                q.inspect_chixia(
                                    Some(region),
                                    pos,
                                    crate::terrain::height(region, pos),
                                );
                            }
                            City::Beiming => {
                                q.investigate(Some(region), pos);
                            }
                            City::Tianque => {
                                q.inspect_sky(Some(region), pos);
                            }
                        }
                    }
                }
            }
            r.app
                .world_mut()
                .entity_mut(id)
                .insert((q.clone(), b.clone()));
            q.deliver_at(city, task, d.npc, &mut p, &mut b)
                .unwrap_or_else(|e| panic!("{task:?}: {e}"));
            let got = submit(&mut r, epoch, d.npc, Order::Claim(task)).profile;
            assert_eq!(got.quests, q, "{task:?}");
            assert_eq!(got.progress, p);
            assert_eq!(got.bag, b);
        }
        let saved = checkpoint(&mut r, epoch);
        assert_eq!(saved.level, epoch as i32 * 50);
        r.join(1, epoch + 1, "行者1".into(), saved).unwrap();
    }
}

#[test]
fn countdown_changes_are_coalesced_but_inventory_is_durable() {
    let mut r = party();
    field(&mut r, 1);
    let entity = r.players[&1].entity;
    let idle = next(&mut r).remove(0);
    r.app
        .world_mut()
        .get_mut::<Hero>(entity)
        .unwrap()
        .combat
        .cooldown[0] = 45;
    let start = next(&mut r).remove(0);
    let later = next(&mut r).remove(0);
    assert_ne!(idle.durable, start.durable);
    assert_ne!(start.saved.profile, later.saved.profile);
    assert_eq!(start.durable, later.durable);
    r.app.world_mut().get_mut::<Bag>(entity).unwrap().gold += 1;
    let paid = next(&mut r).remove(0);
    assert_ne!(paid.durable, later.durable);
    assert_eq!(paid.saved.gold, later.saved.gold + 1);
}

#[test]
fn drop_ttl_and_nonlethal_hp_are_coalesced_in_durable() {
    let mut r = party();
    field(&mut r, 1);
    let entity = r.players[&1].entity;
    let baseline = next(&mut r).remove(0);

    // Non-lethal HP change coalesces; death (life -> 0) is immediately durable.
    r.app
        .world_mut()
        .get_mut::<Hero>(entity)
        .unwrap()
        .combat
        .life = 50;
    let bruised = next(&mut r).remove(0);
    assert_eq!(bruised.durable, baseline.durable);
    assert_ne!(bruised.saved.profile, baseline.saved.profile);
    assert_eq!(snapshot(&bruised)[0]["life"], 50);

    // Medicine cooldown start is durable, but subsequent countdown ticks coalesce.
    r.app
        .world_mut()
        .get_mut::<Bag>(entity)
        .unwrap()
        .medicine_cd = 60;
    let med_start = next(&mut r).remove(0);
    let med_later = next(&mut r).remove(0);
    assert_ne!(med_start.durable, bruised.durable);
    assert_eq!(med_later.durable, med_start.durable);
    assert_ne!(med_later.saved.profile, med_start.saved.profile);

    // Spawning a ground drop is immediately durable, but its per-tick ttl
    // countdown must not flip durable on subsequent snapshots.
    let drop_pos = r.app.world().get::<Hero>(entity).unwrap().feet(1.) + vec3(10., 0., 0.);
    r.app
        .world_mut()
        .get_mut::<Journal>(entity)
        .unwrap()
        .scatter(
            FIELD,
            drop_pos,
            vec![crate::inventory::Stack::new(
                crate::inventory::Item::Sand,
                1,
            )],
        );
    let dropped = next(&mut r).remove(0);
    assert_ne!(dropped.durable, med_later.durable);
    let ticked = next(&mut r).remove(0);
    assert_eq!(ticked.durable, dropped.durable);
    assert_ne!(ticked.saved.profile, dropped.saved.profile);

    // Lethal damage (alive -> dead) is immediately durable.
    r.app
        .world_mut()
        .get_mut::<Hero>(entity)
        .unwrap()
        .combat
        .life = 0;
    let dead = next(&mut r).remove(0);
    assert_ne!(dead.durable, ticked.durable);
}

#[test]
fn archer_arrow_travels_once_in_shared_court() {
    use crate::character::School;
    let mut r = party();
    let e = r.players[&1].entity;
    let world = r.app.world_mut();
    let school = School::Archer;
    world.entity_mut(e).insert((
        Character::new(school, CharacterId(1), "行者1", WeaponId(1)),
        Progress {
            school,
            ..default()
        },
        Hero::default(),
        Visit::default(),
    ));
    world
        .entity_mut(r.players[&2].entity)
        .insert((Hero::default(), Visit::default()));
    let scene = Scene::default();
    world.resource_mut::<Arenas>().get_mut(scene).mobs = vec![Demon::new(5., 0., 100, 240)];
    let mut hit = None;
    for t in 0..24 {
        r.step(if t == 0 { vec![keys(1, 1, 1)] } else { vec![] })
            .unwrap();
        let arena = r.app.world().resource::<Arenas>().get(scene);
        if t == 5 {
            assert_eq!(arena.arrows.len(), 1);
            assert!((arena.arrows[0].distance - 0.4).abs() < 0.001);
        }
        if arena.mobs[0].hp < 100 {
            hit.get_or_insert((t, arena.mobs[0].hp));
        }
    }
    assert_eq!(hit, Some((15, 85)));
}

#[test]
fn archer_first_join_reconnect_and_bad_school_are_distinct() {
    let mut r = Realm::new();
    let saved = Save {
        school: "Archer".into(),
        profile: String::new(),
        level: 1,
        xp: 0,
        gold: 0,
    };
    r.join(7, 1, "弓".into(), saved).unwrap();
    let entity = r.players[&7].entity;
    let c = r.app.world().get::<Character>(entity).unwrap();
    assert_eq!(c.weapon, crate::character::Weapon::Moonchaser(WeaponId(7)));
    let mut hero = r.app.world_mut().get_mut::<Hero>(entity).unwrap();
    assert_eq!(hero.combat.life, 80);
    hero.combat.life = 0;
    let mut saved = next(&mut r).remove(0).saved;
    assert_eq!(saved.school, "Archer");
    r.join(7, 2, "弓".into(), saved.clone()).unwrap();
    assert_eq!(
        r.app
            .world()
            .get::<Hero>(r.players[&7].entity)
            .unwrap()
            .combat
            .life,
        0
    );
    saved.school = "Swordsman".into();
    assert!(r.join(7, 3, "弓".into(), saved).is_err());
    assert_eq!(r.players[&7].binding.epoch, 2);
}

fn archer_party() -> Realm {
    let mut r = party();
    r.join(
        1,
        2,
        "逐月".into(),
        Save {
            school: "Archer".into(),
            profile: String::new(),
            level: 1,
            xp: 0,
            gold: 0,
        },
    )
    .unwrap();
    r
}
fn charge(sequence: u32, cancel: bool) -> Event {
    let mut event = keys(1, sequence, if sequence == 1 { 2 } else { 0 });
    event.epoch = 2;
    let Change::Keys(ref mut intent) = event.change else {
        unreachable!()
    };
    intent.epoch = 2;
    intent.cancel = cancel;
    intent.held = if cancel { 0 } else { 2 };
    event
}
#[test]
fn archer_timeout_at_45_and_cancel_before_auto_release() {
    for mode in 0..3 {
        let mut r = archer_party();
        for t in 0..=65 {
            let events = if t == 0 || mode > 0 && t % 4 == 0 {
                vec![charge(1 + t, mode == 2 && t == 60)]
            } else {
                vec![]
            };
            let frames = r.step(events).unwrap();
            let bow = r
                .app
                .world()
                .get::<Hero>(r.players[&1].entity)
                .unwrap()
                .combat
                .bow
                .as_ref()
                .unwrap();
            if t == 44 {
                assert!(bow.draw.is_some());
            }
            if mode == 0 && t >= 45 {
                assert!(bow.draw.is_none());
            }
            assert_eq!(bow.last_shot > 0, mode == 1 && t >= 60, "mode {mode} t={t}");
            if mode != 1 && t > 60 {
                for frame in frames {
                    assert!(!frame.data.contains("\"flights\""));
                }
            }
        }
    }
}

#[test]
fn archer_chama_two_view_recording() {
    let mut r = archer_party();
    for id in [1, 2] {
        field(&mut r, id);
    }
    let world = r.app.world_mut();
    world
        .entity_mut(r.players[&2].entity)
        .insert(Hero::field(Region::Chama, vec2(1.2, 6.6)));
    {
        let mut arenas = world.resource_mut::<Arenas>();
        let arena = arenas.get_mut(FIELD);
        arena.wild = None;
        arena.mobs = [4., 5.5, 7.]
            .into_iter()
            .map(|x| {
                let mut m = Demon::new(x, 101., 120, 250);
                m.kind = Kind::Fox;
                m
            })
            .collect();
    }
    let mut shooter = world.get_mut::<Hero>(r.players[&1].entity).unwrap();
    shooter.combat.face = Vec2::X;
    shooter.yaw = 0.;
    shooter.combat.life = 80;
    let mut views = [vec![], vec![]];
    let mut seen = std::collections::BTreeSet::new();
    let mut saw_salvo = false;
    for t in 0..108 {
        let mut inputs = vec![];
        if t == 5 || t == 28 || (32..=64).contains(&t) && t % 4 == 0 {
            let mut e = charge(t + 1, false);
            let Change::Keys(ref mut i) = e.change else {
                unreachable!()
            };
            i.pressed = if t == 5 {
                1
            } else if t == 28 {
                2
            } else {
                0
            };
            i.held = if (28..64).contains(&t) { 2 } else { 0 };
            i.released = if t == 64 { 2 } else { 0 };
            inputs.push(e);
        }
        let frames = r.step(inputs).unwrap();
        if frames.len() == 2 {
            let a = snapshot(&frames[0]);
            let b = snapshot(&frames[1]);
            assert_eq!(a[5], b[5]);
            assert_eq!(a[6]["flights"], b[6]["flights"]);
            assert_eq!(a[6]["salvos"], b[6]["salvos"]);
            if a[6]["salvos"].as_array().is_some_and(|s| !s.is_empty()) {
                saw_salvo = true;
            }
            let local = &a[2]["combat"]["bow"];
            let peer = &b[4][0][2]["combat"]["bow"];
            assert_eq!(local["last_shot"], peer["last_shot"]);
            assert_eq!(local["direction"], peer["direction"]);
            for key in ["start", "segment", "tier", "full", "fired", "kind"] {
                assert_eq!(local["draw"][key], peer["draw"][key]);
            }
            assert!(peer["draw"].get("stats").is_none());
            serde_json::from_value::<Hero>(b[4][0][2].clone()).unwrap();
            if let Some(arrows) = a[6]["flights"].as_array() {
                for arrow in arrows {
                    seen.insert(arrow[2].as_u64().unwrap());
                }
            }
        }
        for frame in frames {
            views[frame.actor as usize - 1].push((frame.tick, frame.ack, frame.data));
        }
    }
    assert_eq!(seen.len(), 2);
    assert!(saw_salvo);
    let hp = r
        .app
        .world()
        .resource::<Arenas>()
        .get(FIELD)
        .mobs
        .iter()
        .map(|m| m.hp)
        .collect::<Vec<_>>();
    assert_eq!(hp, [56, 73, 73]);
    if let Ok(dir) = std::env::var("SWORDMAN_RECORD_ARCHER") {
        for (i, frames) in views.iter().enumerate() {
            std::fs::write(
                std::path::Path::new(&dir).join(format!("archer-{i}.json")),
                serde_json::to_vec(frames).unwrap(),
            )
            .unwrap();
        }
    }
}

#[test]
fn archer_mixed_party_receives_one_kill_even_after_reentry() {
    let mut r = archer_party();
    for p in r.players.values_mut() {
        p.social.party = vec![(1, "逐月".into()), (2, "行者2".into())];
    }
    field(&mut r, 1);
    field(&mut r, 2);
    {
        let mut arenas = r.app.world_mut().resource_mut::<Arenas>();
        let arena = arenas.get_mut(FIELD);
        arena.wild = None;
        let mut mob = Demon::new(0., 102.2, 20, 240);
        mob.kind = Kind::Fox;
        arena.mobs = vec![mob];
    }
    let mut j = charge(1, false);
    let Change::Keys(ref mut i) = j.change else {
        unreachable!()
    };
    i.pressed = 1;
    i.held = 0;
    r.command(j).unwrap();
    for _ in 0..10 {
        r.step(vec![]).unwrap();
    }
    assert_eq!(r.app.world().resource::<Arenas>().get(FIELD).mobs[0].hp, 5);
    for _ in 0..2 {
        r.command(keys(2, 1, 1)).unwrap();
    }
    for _ in 0..12 {
        r.step(vec![]).unwrap();
    }
    let frames = next_all(&mut r);
    for report in &frames {
        assert!(report.saved.xp > 0 && report.saved.gold > 0);
    }
    r.join(1, 3, "逐月".into(), frames[0].saved.clone())
        .unwrap();
    let restored = next_all(&mut r);
    for (a, b) in frames.iter().zip(restored) {
        assert_eq!((a.saved.xp, a.saved.gold), (b.saved.xp, b.saved.gold));
    }
}

#[test]
fn umbrella_two_views_share_damage_and_return() {
    let mut realm = party();
    realm
        .join(
            1,
            2,
            "听雨".into(),
            Save {
                school: "Umbrella".into(),
                profile: String::new(),
                level: 1,
                xp: 0,
                gold: 0,
            },
        )
        .unwrap();
    for id in [1, 2] {
        field(&mut realm, id);
    }
    let entity = realm.players[&1].entity;
    let world = realm.app.world_mut();
    let mut h = world.get_mut::<Hero>(entity).unwrap();
    h.combat.face = Vec2::X;
    let origin = h.feet(1.);
    {
        let mut arenas = world.resource_mut::<Arenas>();
        let a = arenas.get_mut(FIELD);
        a.wild = None;
        a.mobs = [3.9, 4.6, 5.3]
            .into_iter()
            .map(|x| Demon::new(origin.x + x, origin.z, 500, 250))
            .collect();
    }
    let mut views = [String::new(), String::new()];
    let mut phases = [false; 3];
    let mut hits = Vec::new();
    for t in 0..120 {
        let frames = realm
            .step(if t == 0 {
                vec![charge(1, false)]
            } else {
                vec![]
            })
            .unwrap();
        let h = realm.app.world().get::<Hero>(entity).unwrap();
        if !h.combat.damage_log.is_empty() {
            hits.push((t, h.combat.damage_log.len()));
        }
        if frames.len() != 2 {
            continue;
        }
        let a = snapshot(&frames[0]);
        let b = snapshot(&frames[1]);
        assert_eq!(a[5], b[5]);
        let local = &a[2]["combat"]["rain"]["flight"];
        assert_eq!(local, &b[4][0][2]["combat"]["rain"]["flight"]);
        if let Some(age) = local["age"].as_u64() {
            phases[if age < 22 {
                0
            } else if age < 94 {
                1
            } else {
                2
            }] = true;
        }
        if t > 106 {
            assert!(local.is_null());
        }
        for (v, f) in views.iter_mut().zip(frames) {
            v.push_str(&f.data);
            v.push('\n');
        }
    }
    assert_eq!(phases, [true; 3]);
    assert_eq!(&hits[..4], &[(22, 3), (40, 3), (58, 3), (76, 3)]);
    assert_eq!(hits.iter().map(|h| h.1).sum::<usize>(), 15);
    if let Some(folder) = std::env::var_os("SWORDMAN_RECORD_UMBRELLA") {
        for (i, v) in views.iter().enumerate() {
            std::fs::write(
                std::path::Path::new(&folder).join(format!("umbrella-{i}.jsonl")),
                v,
            )
            .unwrap();
        }
    }
}

#[test]
fn embroiderer_same_life_two_views_and_independent_cuts() {
    let mut realm = party();
    for actor in [1, 2] {
        realm
            .join(
                actor,
                2,
                format!("绣娘{actor}"),
                Save {
                    school: "Embroiderer".into(),
                    profile: String::new(),
                    level: 1,
                    xp: 0,
                    gold: 0,
                },
            )
            .unwrap();
        field(&mut realm, actor);
    }
    let origin = realm
        .app
        .world()
        .get::<Hero>(realm.players[&1].entity)
        .unwrap()
        .feet(1.);
    let mut arenas = realm.app.world_mut().resource_mut::<Arenas>();
    let arena = arenas.get_mut(FIELD);
    arena.wild = None;
    arena.mobs = [2., 3.1, 4.2]
        .into_iter()
        .map(|z| Demon::new(origin.x, origin.z + z, 500, 250))
        .collect();
    let mut seen = [false; 3];
    let mut history = [String::new(), String::new()];
    let mut hits = Vec::new();
    for t in 0..75 {
        let mut input = Vec::new();
        if t % 3 == 0 {
            for actor in [1, 2] {
                let mut event = charge(t + 1, false);
                event.actor = actor;
                if let Change::Keys(i) = &mut event.change {
                    i.held = u8::from(t < 39);
                    i.pressed = if t == 0 {
                        1
                    } else if t == if actor == 1 { 42 } else { 57 } {
                        4
                    } else {
                        0
                    };
                }
                input.push(event);
            }
        }
        let frames = realm.step(input).unwrap();
        for actor in [1, 2] {
            let hero = realm
                .app
                .world()
                .get::<Hero>(realm.players[&actor].entity)
                .unwrap();
            let damage = &hero.combat.damage_log;
            if !damage.is_empty() {
                hits.push((t, actor, damage.len()));
            }
        }
        if frames.len() != 2 {
            continue;
        }
        let [a, b] = [snapshot(&frames[0]), snapshot(&frames[1])];
        assert_eq!(a[5], b[5]);
        for (own, other) in [(&a, &b), (&b, &a)] {
            let local = &own[2]["combat"]["silk"];
            let peer = &other[4][0][2]["combat"]["silk"];
            assert_eq!(local["action"], peer["action"]);
            assert!(peer["pins"].is_null());
        }
        let pins = |frame: &serde_json::Value| {
            frame[2]["combat"]["silk"]["pins"]
                .as_array()
                .map_or(0, Vec::len)
        };
        if (33..49).contains(&t) {
            assert_eq!(
                a[2]["combat"]["silk"]["pins"],
                b[2]["combat"]["silk"]["pins"]
            );
            assert_eq!(pins(&a), 3);
            seen[0] = true;
        } else if (49..64).contains(&t) {
            assert_eq!((pins(&a), pins(&b)), (0, 3));
            seen[1] = true;
        } else if t >= 64 {
            assert_eq!((pins(&a), pins(&b)), (0, 0));
            seen[2] = true;
        }
        for (view, f) in history.iter_mut().zip(frames) {
            view.push_str(&f.data);
            view.push('\n');
        }
    }
    assert_eq!(seen, [true; 3]);
    assert_eq!(
        hits,
        vec![
            (6, 1, 1),
            (6, 2, 1),
            (18, 1, 1),
            (18, 2, 1),
            (33, 1, 1),
            (33, 2, 1),
            (49, 1, 3),
            (64, 2, 3)
        ]
    );
    if let Some(folder) = std::env::var_os("SWORDMAN_RECORD_SILK") {
        for (i, view) in history.iter().enumerate() {
            std::fs::write(
                std::path::Path::new(&folder).join(format!("silk-{i}.jsonl")),
                view,
            )
            .unwrap();
        }
    }
}

#[test]
fn crowd_and_single_hero_follow_identical_terrain_sweeps() {
    let mut single = TestAuthority::new();
    let mut crowd = TestAuthority::new();
    single.join(1, 1, "侠1");
    for id in 1..=10 {
        crowd.join(id, 1, &format!("侠{id}"));
    }
    for seq in 1..=72 {
        let event = |id| {
            let mut event = keys(id, seq, 0);
            if let Change::Keys(k) = &mut event.change {
                k.axis = if id == 10 || seq > 48 { [0, 1] } else { [1, 0] };
                k.jump = seq == 20;
            }
            event
        };
        single.step(vec![event(1)]);
        crowd.step((1..=10).map(event).collect());
        for id in 1..=9 {
            assert_eq!(single.hero_feet(1), crowd.hero_feet(id));
        }
    }
    assert_ne!(single.hero_feet(1), crowd.hero_feet(10));
}

#[test]
fn durable_cache_follows_exact_record_changes_and_rejoin() {
    let mut realm = party();
    let mut previous = None;
    for raid in [0, 0, 120, 120, 0] {
        realm.players.get_mut(&1).unwrap().last_raid = raid;
        let report = next_all(&mut realm).remove(0);
        let cached = realm.players[&1].durable_cache.as_ref().unwrap();
        assert_eq!(&*report.durable, serde_json::to_string(&cached.0).unwrap());
        assert_eq!(cached.0.last_raid, raid);
        if let Some((prev, text)) = previous {
            assert_eq!(prev == raid, text == report.durable);
        }
        previous = Some((raid, report.durable));
    }
    let saved = next_all(&mut realm).remove(0).saved;
    realm.join(1, 2, "行者1".into(), saved).unwrap();
    assert!(realm.players[&1].durable_cache.is_none());
}

#[test]
fn parallel_snapshot_preserves_actor_order_and_serial_bytes() {
    let mut serial = TestAuthority::new();
    let mut parallel = TestAuthority::new();
    for id in 1..=51 {
        for host in [&mut serial, &mut parallel] {
            host.join(id, 1, &format!("侠{id}"));
            // 三个分组各有一名角色能看见同一只怪，覆盖并行共享序列化结果。
            if matches!(id, 1 | 18 | 35) {
                field(&mut host.0, id);
            }
        }
    }
    // Demon::new 分配进程内唯一编号，两个世界必须从同一份初态开始。
    let mut fox = Demon::new(0., 102.2, 500, 240);
    fox.kind = Kind::Fox;
    let initial = serde_json::to_vec(&fox).unwrap();
    for host in [&mut serial, &mut parallel] {
        let mut arenas = host.0.app.world_mut().resource_mut::<Arenas>();
        let arena = arenas.get_mut(FIELD);
        arena.wild = None;
        arena.mobs = vec![serde_json::from_slice(&initial).unwrap()];
    }
    let mates = PartyPositions::default();
    let mut batches = 0;
    for seq in 1..=9 {
        let events = || (1..=51).map(|id| keys(id, seq, 0)).collect();
        let expected = serial.0.step_with_parties(events(), &mates, false).unwrap();
        let got = parallel
            .0
            .step_with_parties(events(), &mates, true)
            .unwrap();
        assert_eq!(expected.len(), got.len());
        batches += usize::from(got.len() == 51);
        for (a, b) in expected.iter().zip(&got) {
            assert_eq!((a.actor, a.ack, a.tick), (b.actor, b.ack, b.tick));
            assert_eq!(a.data, b.data);
            assert_eq!(a.legacy(), b.legacy());
            assert_eq!(a.saved, b.saved);
            assert_eq!(a.durable, b.durable);
        }
    }
    assert!(batches >= 3);
}

#[test]
fn retired_gear_is_removed_from_online_bags_and_pending_drops_only() {
    use crate::inventory::{Item, Stack};
    use serde_json::json;
    let mut r = party();
    let mut raw: serde_json::Value =
        serde_json::from_str(&next_all(&mut r)[0].saved.profile).unwrap();
    raw["line"] = json!(4);
    raw["profile"]["bag"] = json!({
        "slots":[{"item":"RareGear","count":1},{"item":"Sand","count":3}],
        "locked":["RareGear","Sand"],"filter":{"blocked_items":["RareGear","Sand"]}
    });
    let mut journal = crate::loot::Journal::default();
    journal.scatter(Scene::Town, Vec3::ZERO, vec![Stack::new(Item::Sand, 5); 2]);
    raw["drops"] = json!(journal.drops);
    raw["drops"][0]["stack"]["item"] = json!("RareGear");
    let record = Record::decode(&raw.to_string()).unwrap();
    assert_eq!(record.line, 4);
    assert_eq!(record.profile.bag.slots, [Stack::new(Item::Sand, 3)]);
    assert!(record.profile.bag.locked.contains(&Item::Sand));
    assert!(record.profile.bag.filter.allows(Item::Sand));
    assert_eq!(record.drops.len(), 1);
    assert_eq!(record.drops[0].stack, Stack::new(Item::Sand, 5));
    let saved = serde_json::to_string(&record).unwrap();
    assert!(!saved.contains("RareGear") && !saved.contains("blocked_items"));
    raw["profile"]["bag"]["slots"][0]["item"] = json!("UnknownItem");
    assert!(Record::decode(&raw.to_string()).is_err());
}

#[test]
fn online_load_reconciles_legacy_cargo_and_removes_unneeded_drops() {
    use crate::inventory::{Item, Stack};
    let mut r = party();
    let mut saved = Record::decode(&next_all(&mut r)[0].saved.profile).unwrap();
    let loot = vec![Stack::new(Item::Quest, 1), Stack::new(Item::Sand, 3)];
    let mut log = Journal::default();
    log.scatter(Scene::Town, Vec3::ZERO, loot.clone());
    saved.drops = log.drops;
    saved.profile.bag.slots = loot.clone();
    saved.profile.progress.level = 5;
    saved.profile.quests.refresh(5);
    saved.profile.quests.collect(Item::Quest, 1);
    let partial = Record::decode(&serde_json::to_string(&saved).unwrap()).unwrap();
    assert_eq!(partial.profile.bag.slots, [loot[1]]);
    assert_eq!(partial.profile.quests.cargo_remaining(), 2);
    assert_eq!(partial.drops.len(), 2);
    saved.profile.bag.slots[0].count = 8;
    let ready = Record::decode(&serde_json::to_string(&saved).unwrap()).unwrap();
    assert_eq!(
        ready.profile.quests.ready(crate::quests::Npc::Boatman),
        Some(crate::quests::Quest::Cargo)
    );
    assert_eq!(ready.drops.len(), 1);
    let mut raw = serde_json::to_value(&saved).unwrap();
    raw["profile"]["quests"] = serde_json::json!({"claimed":["Cargo"]});
    let cleared = Record::decode(&raw.to_string()).unwrap();
    assert_eq!(cleared.profile.bag.slots, [loot[1]]);
    assert_eq!(cleared.profile.quests.cargo_remaining(), 0);
    assert_eq!(cleared.drops.len(), 1);
    assert_eq!(cleared.drops[0].stack, loot[1]);
}

#[test]
fn record_ref_and_profile_ref_match_owned_json_byte_for_byte() {
    use crate::inventory::{Item, Product, Stack};
    let mut realm = party();
    let entity = realm.players[&1].entity;
    let mut e = realm.app.world_mut().entity_mut(entity);
    {
        let mut bag = e.get_mut::<Bag>().unwrap();
        bag.gold = 9876;
        bag.slots = vec![Stack::new(Item::Cake, 5), Stack::new(Item::Sand, 3)];
        bag.locked.insert(Item::Sand);
        bag.unlocked.insert(Product::Tassel);
        bag.medicine_cd = 17;
        bag.pity = 4;
        bag.rng = 0x1234_5678_9abc_def0;
    }
    *e.get_mut::<Quests>().unwrap() = Quests::tour();
    {
        let mut log = e.get_mut::<Journal>().unwrap();
        log.scatter(Scene::Town, vec3(1., 0., 2.), vec![Stack::new(Item::Fang, 2)]);
    }
    {
        let mut h = e.get_mut::<Hero>().unwrap();
        h.combat.life = 42;
        h.combat.cooldown = [3, 0, 9];
    }
    let player = realm.players.get_mut(&1).unwrap();
    player.last_raid = 321;
    player.travel.discovery = crate::waypoints::Discovery::tour();
    player.ledger.clears[0] = 2;
    player.ledger.best_floor = 5;
    player.ledger.title = Some(crate::endgame::Honor::Ink);
    player.ledger.ornament = Some(crate::endgame::Honor::Ink);

    let e = realm.app.world().entity(entity);
    let c = e.get::<Character>().unwrap();
    let h = e.get::<Hero>().unwrap();
    let v = e.get::<Visit>().unwrap();
    let p = e.get::<Progress>().unwrap();
    let bag = e.get::<Bag>().unwrap();
    let q = e.get::<Quests>().unwrap();
    let log = e.get::<Journal>().unwrap();
    let player = &realm.players[&1];
    let scene = v.scene;
    let region = if let Scene::Field(r) = scene {
        Some(r)
    } else {
        None
    };
    let city = if v.in_town() && h.grounded && h.support_y.abs() < 0.15 {
        v.scene.home()
    } else {
        v.home()
    };
    let safe = v.return_point.unwrap_or(player.safe).to_array();
    let mut owned_profile = services::snapshot(c, h, v, p, bag, q, None);
    owned_profile.discovery = player.travel.discovery.clone();
    owned_profile.endgame = player.ledger.clone();
    owned_profile.safe = safe;
    let owned_record = Record {
        last_raid: player.last_raid,
        profile: owned_profile.clone(),
        scene,
        point: v.position(h).map(metres),
        line: realm.line,
        peace: player.travel.combat,
        life: h.combat.life,
        cooldown: h.combat.cooldown,
        height: Some(metres(h.feet(1.).y)),
        drops: log.drops.clone(),
    };
    let empty_waits = crate::scene::LeaderWaits::default();
    let default_auto = crate::auto::History::default();
    let record_ref = RecordRef {
        last_raid: player.last_raid,
        profile: ProfileRef {
            endgame: &player.ledger,
            discovery: &player.travel.discovery,
            leader_waits: &empty_waits,
            auto: &default_auto,
            id: c.id,
            name: &c.name,
            school: c.school,
            weapon: c.weapon,
            inn: c.inn,
            progress: p,
            life: h.combat.life.max(1),
            bag: BagRef {
                gold: bag.gold,
                slots: &bag.slots,
                filter: &bag.filter,
                locked: &bag.locked,
                unlocked: &bag.unlocked,
                quick: bag.quick,
                auto: bag.auto,
                medicine_cd: bag.medicine_cd,
                pity: bag.pity,
                rng: bag.rng,
            },
            quests: q,
            region,
            city,
            safe,
        },
        scene,
        point: v.position(h).map(metres),
        line: realm.line,
        peace: player.travel.combat,
        life: h.combat.life,
        cooldown: h.combat.cooldown,
        height: Some(metres(h.feet(1.).y)),
        drops: &log.drops,
    };
    assert_eq!(
        serde_json::to_string(&record_ref).unwrap(),
        serde_json::to_string(&owned_record).unwrap()
    );
    let mut owned_client = owned_profile;
    owned_client.bag.rng = 0;
    let client_ref = ProfileRef {
        bag: BagRef {
            rng: 0,
            ..record_ref.profile.bag
        },
        ..record_ref.profile
    };
    assert_eq!(
        serde_json::to_string(&client_ref).unwrap(),
        serde_json::to_string(&owned_client).unwrap()
    );
}

#[test]
fn durable_cache_hits_on_transient_ticks_and_invalidates_on_state_change() {
    use crate::inventory::{Item, Stack};
    let mut realm = party();
    let entity = realm.players[&1].entity;
    realm
        .app
        .world_mut()
        .entity_mut(entity)
        .get_mut::<Journal>()
        .unwrap()
        .scatter(Scene::Town, vec3(2., 0., 3.), vec![Stack::new(Item::Fang, 1)]);
    let base = next_all(&mut realm).remove(0).durable;

    // Position delta, non-lethal HP delta, and drop countdown/position stay on cache.
    {
        let mut e = realm.app.world_mut().entity_mut(entity);
        let mut h = e.get_mut::<Hero>().unwrap();
        let life = (h.combat.life - 5).max(1);
        h.relocate(Hero::in_town(vec2(1.5, 50.5)));
        h.combat.life = life;
        let mut log = e.get_mut::<Journal>().unwrap();
        log.drops[0].position += vec3(0.4, 0., 0.2);
    }
    assert_eq!(next_all(&mut realm).remove(0).durable, base);

    // Gold mutation invalidates cache immediately.
    realm
        .app
        .world_mut()
        .entity_mut(entity)
        .get_mut::<Bag>()
        .unwrap()
        .gold += 10;
    let after_gold = next_all(&mut realm).remove(0).durable;
    assert_ne!(after_gold, base);

    // XP mutation invalidates cache immediately.
    realm
        .app
        .world_mut()
        .entity_mut(entity)
        .get_mut::<Progress>()
        .unwrap()
        .xp += 1;
    let after_xp = next_all(&mut realm).remove(0).durable;
    assert_ne!(after_xp, after_gold);

    // Drop removal invalidates cache immediately.
    realm
        .app
        .world_mut()
        .entity_mut(entity)
        .get_mut::<Journal>()
        .unwrap()
        .drops
        .clear();
    let after_drop = next_all(&mut realm).remove(0).durable;
    assert_ne!(after_drop, after_xp);

    // Lethal HP transition invalidates cache immediately.
    realm
        .app
        .world_mut()
        .entity_mut(entity)
        .get_mut::<Hero>()
        .unwrap()
        .combat
        .life = 0;
    let after_death = next_all(&mut realm).remove(0).durable;
    assert_ne!(after_death, after_drop);

    // Scene change invalidates cache immediately.
    field(&mut realm, 1);
    let after_scene = next_all(&mut realm).remove(0).durable;
    assert_ne!(after_scene, after_death);
}

#[test]
fn build_record_json_matches_record_ref_with_adversarial_name_and_rng() {
    use crate::inventory::{Item, Stack};
    let mut realm = party();
    let entity = realm.players[&1].entity;
    let player = &realm.players[&1];
    {
        let mut e = realm.app.world_mut().entity_mut(entity);
        e.get_mut::<Character>().unwrap().name = r#""rng":0}"#.into();
        let mut bag = e.get_mut::<Bag>().unwrap();
        bag.grant(123, &[Stack::new(Item::Fang, 2)]).unwrap();
        e.get_mut::<Journal>().unwrap().scatter(
            Scene::Town,
            vec3(1., 0., 2.),
            vec![Stack::new(Item::Sand, 1)],
        );
    }
    let e = realm.app.world().entity(entity);
    let c = e.get::<Character>().unwrap();
    let h = e.get::<Hero>().unwrap();
    let v = e.get::<Visit>().unwrap();
    let p = e.get::<Progress>().unwrap();
    let bag = e.get::<Bag>().unwrap();
    let q = e.get::<Quests>().unwrap();
    let log = e.get::<Journal>().unwrap();
    let empty_waits = crate::scene::LeaderWaits::default();
    let default_auto = crate::auto::History::default();
    let tail = RecordTailRef {
        scene: v.scene,
        point: v.position(h).map(metres),
        peace: player.travel.combat,
        line: realm.line,
        life: h.combat.life,
        cooldown: h.combat.cooldown,
        height: Some(metres(h.feet(1.).y)),
        drops: &log.drops,
    };
    for rng in [0_u64, 42, u64::MAX] {
        let profile = ProfileRef {
            endgame: &player.ledger,
            discovery: &player.travel.discovery,
            leader_waits: &empty_waits,
            auto: &default_auto,
            id: c.id,
            name: &c.name,
            school: c.school,
            weapon: c.weapon,
            inn: c.inn,
            progress: p,
            life: h.combat.life.max(1),
            bag: BagRef {
                gold: bag.gold,
                slots: &bag.slots,
                filter: &bag.filter,
                locked: &bag.locked,
                unlocked: &bag.unlocked,
                quick: bag.quick,
                auto: bag.auto,
                medicine_cd: bag.medicine_cd,
                pity: bag.pity,
                rng,
            },
            quests: q,
            region: None,
            city: v.home(),
            safe: [0., 0.],
        };
        let client_profile = ProfileRef {
            bag: BagRef {
                rng: 0,
                ..profile.bag
            },
            ..profile
        };
        let client_json = serde_json::to_vec(&client_profile).unwrap();
        let built = build_record_json(7, &client_json, rng, &tail).unwrap();
        let expected = serde_json::to_string(&RecordRef {
            last_raid: 7,
            profile,
            scene: tail.scene,
            point: tail.point,
            peace: tail.peace,
            line: tail.line,
            life: tail.life,
            cooldown: tail.cooldown,
            height: tail.height,
            drops: tail.drops,
        })
        .unwrap();
        assert_eq!(built, expected);
    }
}

#[test]
fn archer_resumes_pierce_draw_when_held_keepalive_arrives_after_stale_timeout() {
    let mut r = party_with("Archer");
    r.step(vec![Event {
        actor: 1,
        epoch: 1,
        change: Change::Keys(Intent {
            version: VERSION,
            epoch: 1,
            sequence: 1,
            axis: [0, 0],
            pressed: 2,
            held: 2,
            released: 0,
            cancel: false,
            jump: false,
            medicine: false,
            travel: None,
        }),
    }])
    .unwrap();
    let entity = r.players[&1].entity;
    assert!(
        r.app
            .world()
            .get::<Hero>(entity)
            .unwrap()
            .combat
            .bow
            .as_ref()
            .unwrap()
            .draw
            .is_some()
    );
    // Advance 45 ticks with no packets: stale timeout cancels the draw before auto-release.
    for _ in 0..45 {
        r.step(vec![]).unwrap();
    }
    assert!(
        r.app
            .world()
            .get::<Hero>(entity)
            .unwrap()
            .combat
            .bow
            .as_ref()
            .unwrap()
            .draw
            .is_none()
    );
    // A subsequent keepalive with held=2 (no new pressed edge) resumes charging Pierce.
    r.step(vec![Event {
        actor: 1,
        epoch: 1,
        change: Change::Keys(Intent {
            version: VERSION,
            epoch: 1,
            sequence: 2,
            axis: [0, 0],
            pressed: 0,
            held: 2,
            released: 0,
            cancel: false,
            jump: false,
            medicine: false,
            travel: None,
        }),
    }])
    .unwrap();
    let draw = r
        .app
        .world()
        .get::<Hero>(entity)
        .unwrap()
        .combat
        .bow
        .as_ref()
        .unwrap()
        .draw;
    assert!(draw.is_some_and(|d| d.kind.slot() == 1 && !d.fired));
}
