//! One local session per territory. Combat, discovery, travel, loot and file
//! commits are live. Skip walking, renderer warmup and the long idle wait.

use super::{
    advance, hero, local_entity, simulation,
    sun_campaign::{bag, order, progress, quests},
    visit,
};
use crate::{
    enemy::Demon,
    input,
    movement::Hero,
    panels::Panels,
    progression::{MAX_ENHANCEMENT, MAX_LEVEL, Progress},
    quests::Quests,
    save::{self, Profile, Session},
    scene::{Arenas, Region, Scene},
    services::Order,
    terrain, town,
    waypoints::{self, Discovery, Point, Travel},
};
use bevy::prelude::*;
use std::path::Path;

fn login(folder: &Path) -> App {
    let mut app = simulation();
    app.add_plugins(input::LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Panels>()
        .add_systems(Startup, (town::simulation_colliders, terrain::colliders));
    save::install_session(&mut app, Session::open(folder.to_owned()));
    waypoints::install(&mut app);
    app.finish();
    app.cleanup();
    app.update();
    assert!(!app.world().resource::<Travel>().is_tour());
    app
}

fn stand(app: &mut App, destination: Hero) {
    let actor = local_entity(app);
    app.world_mut()
        .get_mut::<Hero>(actor)
        .unwrap()
        .relocate(destination);
}

fn passage(app: &mut App, destination: Scene) {
    let from = visit(app).scene;
    let pos = Point::at(from).unwrap().pos;
    stand(
        app,
        match from {
            Scene::Field(r) => Hero::field(r, pos),
            _ => Hero::in_city(from, pos),
        },
    );
    advance(app, 3, &[]);
    for _ in 0..301 {
        if app
            .world()
            .resource::<Travel>()
            .blocked(destination)
            .is_none()
        {
            break;
        }
        advance(app, 1, &[]);
    }
    assert_eq!(
        app.world().resource::<Travel>().blocked(destination),
        None,
        "{from:?} -> {destination:?}"
    );
    advance(app, 1, &[KeyCode::KeyM]);
    assert!(visit(app).map);
    let mut travel = app.world_mut().resource_mut::<Travel>();
    travel.request(destination);
    assert!(travel.pending());
    travel.prepared = Some(destination); // Renderer readiness in a headless test.
    advance(app, 1, &[]);
    assert_eq!(visit(app).scene, destination);
    assert!(!visit(app).map);
}

fn leader(app: &App, r: Region) -> &Demon {
    let mut bosses = app
        .world()
        .resource::<Arenas>()
        .get(Scene::Field(r))
        .mobs
        .iter()
        .filter(|m| m.kind.is_leader());
    let first = bosses.next().unwrap();
    assert!(bosses.next().is_none());
    first
}

fn wait(app: &App, r: Region) -> u16 {
    app.world().resource::<Arenas>().leader_wait(r)
}

#[test]
fn leader_travel_death_victory_reload_and_same_instance_respawn() {
    for r in Region::ALL {
        let folder =
            std::env::temp_dir().join(format!("swordman-journey-{r:?}-{}", std::process::id()));
        let mut initial = Profile {
            name: "云舟".into(),
            progress: Progress {
                level: MAX_LEVEL,
                enhancement: MAX_ENHANCEMENT,
                ..default()
            },
            life: 1,
            quests: Quests::tour(),
            ..default()
        };
        // An old max-level profile with all markers but no territory knowledge.
        let mut known = serde_json::to_value(Discovery::tour()).unwrap();
        known.as_object_mut().unwrap().remove("territories");
        initial.discovery = serde_json::from_value(known).unwrap();
        initial.bag.pity = 149;
        Session::open(folder.clone()).write(initial).unwrap();
        let disk = || Session::open(folder.clone()).snapshot();
        let mut app = login(&folder);
        let scene = Scene::Field(r);
        passage(&mut app, scene);
        assert!(!app.world().resource::<Travel>().knows_territory(r));
        let den = leader(&app, r).home.unwrap().pos;
        let life = leader(&app, r).id();
        let approach = || Hero::field(r, den - Vec2::Y * 2.3);
        stand(&mut app, approach());
        for _ in 0..240 {
            advance(&mut app, 1, &[]);
            if hero(&app).combat.life == 0 {
                break;
            }
        }
        assert!(app.world().resource::<Travel>().knows_territory(r));
        assert_eq!(hero(&app).combat.life, 0, "{r:?} did not defeat the player");
        advance(&mut app, 1, &[KeyCode::KeyE]);
        assert_eq!(visit(&app).scene, r.city());
        assert_eq!(leader(&app, r).id(), life);
        assert_eq!(leader(&app, r).hp, leader(&app, r).max);
        assert_eq!(wait(&app, r), 0);

        passage(&mut app, scene);
        stand(&mut app, approach());
        let mut expected_quests = quests(&app).clone();
        expected_quests.kill(r, leader(&app, r).kind);
        for frame in 0..60 * 90 {
            let keys: &[KeyCode] = if frame % 40 == 0 {
                &[KeyCode::KeyK]
            } else {
                &[]
            };
            advance(&mut app, 1, keys);
            if leader(&app, r).hp == 0 {
                break;
            }
        }
        let start = wait(&app, r);
        assert!(
            (10800..=18000).contains(&start),
            "{r:?} hp={} remaining={start}",
            leader(&app, r).hp
        );
        let reward = disk();
        assert_eq!(reward.leader_waits[&r], start);
        // 满级挑战全部领地，只有天外秘境的 199 级首领仍在奖励等级范围。
        let rewarded = r == Region::Empyrean;
        let expected_xp = if rewarded {
            crate::inventory::EnemyRank::Leader.experience(199)
        } else {
            0
        };
        assert_eq!(reward.progress.current_xp(), expected_xp);
        assert_eq!(reward.bag.pity, 149);
        assert_eq!(reward.quests, expected_quests);
        advance(&mut app, 30, &[]);
        assert_eq!(bag(&app).gold, if rewarded { 35 } else { 0 }, "{r:?}");
        // A trade between automatic checkpoints must include the live clock.
        let mut session = app.world_mut().remove_resource::<Session>().unwrap();
        order(&mut app, &mut session, None, Order::Train(0));
        app.insert_resource(session);
        assert_eq!(disk().leader_waits[&r], wait(&app, r));
        advance(&mut app, 1, &[KeyCode::KeyM]);
        assert!(visit(&app).map);
        let paused = wait(&app, r);
        advance(&mut app, 9, &[]);
        assert_eq!(wait(&app, r), paused);
        advance(&mut app, 1, &[KeyCode::KeyM]);

        passage(&mut app, r.city());
        let saved = disk();
        assert!(saved.leader_waits[&r] < paused);
        let remaining = wait(&app, r);
        assert!((remaining..=remaining + 1).contains(&saved.leader_waits[&r]));
        app.world_mut().write_message(AppExit::Success);
        advance(&mut app, 1, &[]);
        let closed = disk();
        assert_eq!(closed.leader_waits[&r], wait(&app, r));
        drop(app);
        let mut app = login(&folder);
        assert_eq!(wait(&app, r), closed.leader_waits[&r]);
        assert!(app.world().resource::<Travel>().knows_territory(r));
        passage(&mut app, scene);
        assert_eq!(leader(&app, r).hp, 0);
        assert!(wait(&app, r) < closed.leader_waits[&r]);
        passage(&mut app, r.city());
        let timer = wait(&app, r);
        // Only advance the vacant map clock for the long tail of the wait.
        let mut arenas = app.world_mut().resource_mut::<Arenas>();
        for _ in 100..timer {
            arenas.vacant(|_| false);
        }
        passage(&mut app, scene);
        stand(&mut app, Hero::field(r, den));
        let left = wait(&app, r);
        advance(&mut app, usize::from(left - 1), &[]);
        assert_eq!(wait(&app, r), 1);
        assert_eq!(leader(&app, r).hp, 0);
        let previous = leader(&app, r).id();
        advance(&mut app, 1, &[]);
        assert_eq!(wait(&app, r), 60, "occupied den must retry at {r:?}");
        assert_eq!(leader(&app, r).id(), previous);
        passage(&mut app, r.city());
        let left = wait(&app, r);
        advance(&mut app, usize::from(left), &[]);
        assert_eq!(wait(&app, r), 0);
        assert_ne!(leader(&app, r).id(), previous);
        assert_eq!(leader(&app, r).hp, leader(&app, r).max);
        passage(&mut app, scene);
        let fresh = disk();
        assert!(fresh.leader_waits.is_empty());
        assert_eq!(fresh.progress, closed.progress);
        assert_eq!(fresh.bag, closed.bag);
        assert_eq!(progress(&app), &closed.progress);
        assert_eq!(bag(&app), &closed.bag);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
