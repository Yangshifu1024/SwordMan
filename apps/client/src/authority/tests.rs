use super::*;
use crate::{enemy::Demon, scene::Region, wild::Kind};
use protocol::{Intent, VERSION};
const FIELD: Scene = Scene::Field(Region::Chama);

fn party() -> Realm {
    let mut r = Realm::new();
    for id in 1..=2 {
        r.join(
            id,
            1,
            format!("行者{id}"),
            Save {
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
fn snapshot(frame: &Report) -> serde_json::Value {
    serde_json::from_str(&frame.data).unwrap()
}
fn field(r: &mut Realm, id: u64) {
    let mut e = r.app.world_mut().entity_mut(r.players[&id].entity);
    e.insert((
        Hero::field(Region::Chama, vec2(0., 5.)),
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
    let frames = next(&mut r);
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
            let frames = next(&mut r);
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
    let frames = next(&mut r);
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
    let back = next(&mut r);
    let restored: Record = serde_json::from_str(&back[1].saved.profile).unwrap();
    assert_eq!(back[1].epoch, 2);
    assert_eq!(restored.profile.progress, original.profile.progress);
    assert_eq!(restored.profile.bag, original.profile.bag);
    assert_eq!(restored.profile.weapon, original.profile.weapon);
    assert_eq!(restored.scene, FIELD);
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
    let mut r = party();
    let mut saved = next(&mut r)[0].saved.clone();
    let mut chapters = std::collections::BTreeSet::new();
    for (i, point) in crate::waypoints::Point::all().enumerate() {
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
        assert_eq!(restored.scene, point.scene);
        assert!(restored.peace >= 217);
        assert!(r.players[&1].travel.known(point.scene));
        if point.scene != Scene::Town {
            assert!(!r.players[&2].travel.known(point.scene));
        }
    }
    assert_eq!(chapters.len(), 4);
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
