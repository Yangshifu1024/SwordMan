use super::*;

fn tour_app() -> (App, Entity) {
    use crate::{input, save, terrain, town};
    let mut app = crate::tests::simulation();
    app.add_plugins(input::LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Panels>()
        .add_systems(Startup, (town::simulation_colliders, terrain::colliders));
    input::start_in_town(&mut app);
    save::install_tour(&mut app);
    install(&mut app);
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    let id = app.world().resource_entity::<LocalPlayer>().unwrap();
    (app, id)
}

#[test]
fn old_save_separates_evidence_from_activation() {
    for r in Region::ALL {
        let mut p = Profile {
            city: r.city().home(),
            region: Some(r),
            ..default()
        };
        p.progress.level = 200;
        let mut travel = Travel::default();
        travel.restore(&p);
        assert!(travel.known(r.city()));
        assert!(travel.visited(Scene::Field(r)));
        assert!(!travel.discovery.territories.contains(&r));
        for other in Region::ALL {
            assert!(!travel.known(Scene::Field(other)))
        }
        assert!(travel.discovery.arrive(Scene::Field(r), true));
        assert!(!travel.discovery.arrive(Scene::Field(r), true));
        p.discovery = travel.discovery.clone();
        travel.restore(&serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap());
        assert!(travel.known(Scene::Field(r)));
        assert_eq!(travel.discovery.markers.len(), 1);
    }
}
#[test]
fn entering_a_den_discovers_it_once_independently_of_the_road_marker() {
    let mut discovery = Discovery::default();
    for r in Region::ALL {
        assert!(Discovery::tour().territories.contains(&r));
        discovery.arrive(Scene::Field(r), false);
        assert!(!discovery.explore(r, r.entry()));

        let den = crate::wild::sites::leader(r);
        assert!(discovery.explore(r, den));
        assert!(!discovery.explore(r, den));
    }
    assert!(discovery.valid() && discovery.markers.is_empty());
    let restored: Discovery =
        serde_json::from_value(serde_json::to_value(&discovery).unwrap()).unwrap();
    assert_eq!(restored, discovery);
}
#[test]
fn all_points_land_on_clear_approaches() {
    let mut names = BTreeSet::new();
    for p in Point::all() {
        assert!(names.insert(p.name));
        assert!(p.near(p.pos), "{p:?}");
        if let Scene::Field(r) = p.scene {
            assert!(!p.near(r.entry()));
            assert!(navigation::passable(p.scene, r.entry(), p.pos));
            assert!(
                crate::enemy::Arena::wild(r)
                    .mobs
                    .iter()
                    .all(|m| (m.pos.xz() - r.origin().xz()).distance(p.pos) > 4.)
            );
        } else {
            assert!(crate::town::arrivals_clear(p.scene, p.pos));
        }
    }
    assert_eq!(names.len(), Region::ALL.len() + City::ALL.len());
}
#[test]
fn travel_requires_two_points_and_five_seconds() {
    let mut t = Travel {
        source: Some(Scene::Town),
        level: 200,
        ..default()
    };
    t.discovery.arrive(Scene::Town, true);
    let dest = Scene::Field(Region::Chama);
    t.discovery.arrive(dest, false);
    assert!(t.blocked(dest).is_some());
    t.discovery.arrive(dest, true);
    t.tick(true);
    for _ in 0..299 {
        t.tick(false)
    }
    assert!(t.blocked(dest).is_some());
    t.tick(false);
    assert!(t.blocked(dest).is_none());
    t.request(dest);
    t.request(Scene::Town);
    assert_eq!(t.preparing(), Some(Region::Chama));
    t.cancel();
    assert!(!t.pending());
    t.discovery.arrive(Scene::Field(Region::Gorge), true);
    assert!(t.blocked(Scene::Field(Region::Gorge)).is_some());
}

#[test]
fn prepared_passage_is_atomic_and_cancelable() {
    use crate::character::{CharacterId, WeaponId};
    let folder = std::env::temp_dir().join(format!("swordman-travel-{}", std::process::id()));
    let mut session = Session::open(folder.clone());
    session.enter("归舟").unwrap();
    let from = Scene::Town;
    let to = Scene::Field(Region::Chama);
    let mut travel = Travel {
        source: Some(from),
        level: 1,
        ..default()
    };
    for s in [from, to] {
        travel.discovery.arrive(s, true);
    }
    travel.request(to);
    let mut app = App::new();
    app.init_resource::<Panels>()
        .init_resource::<crate::settings::Menu>()
        .init_resource::<Arenas>()
        .insert_resource(session)
        .insert_resource(travel)
        .add_systems(Update, transfer);
    let e = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Character::swordsman(CharacterId(1), "归舟", WeaponId(1)),
            Hero::in_city(from, City::Qingmo.arrival()),
            Visit {
                map: true,
                ..Visit::start()
            },
            Progress::default(),
            Bag::default(),
            Quests::default(),
            Pilot::default(),
        ))
        .id();
    app.update();
    assert!(app.world().resource::<Travel>().pending());
    app.world_mut().get_mut::<Visit>(e).unwrap().map = false;
    app.update();
    assert!(!app.world().resource::<Travel>().pending());
    assert_eq!(app.world().get::<Visit>(e).unwrap().scene, from);
    let mut other = Session::open(folder.clone());
    other.enter("过客").unwrap();
    for conflict in [true, false] {
        if !conflict {
            app.world_mut().resource_mut::<Session>().reload();
        }
        app.world_mut().get_mut::<Visit>(e).unwrap().map = true;
        let mut t = app.world_mut().resource_mut::<Travel>();
        t.request(to);
        t.prepared = Some(to);
        app.update();
        let disk = Session::open(folder.clone());
        if conflict {
            assert_eq!(disk.snapshot(), other.snapshot());
            assert_eq!(app.world().get::<Visit>(e).unwrap().scene, from);
        } else {
            assert_eq!(app.world().get::<Visit>(e).unwrap().scene, to);
            assert_eq!(disk.snapshot().region, Some(Region::Chama));
            assert_eq!(disk.snapshot().inn, City::Qingmo.inn());
            assert_eq!(disk.snapshot().safe, City::Qingmo.arrival().to_array());
            app.update();
            assert_eq!(
                app.world().resource::<Session>().revision(),
                disk.revision()
            );
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tour_visits_every_playable_destination_with_a_fresh_temporary_hero() {
    use crate::progression::MAX_LEVEL;
    let (mut app, id) = tour_app();
    let actor = app.world().entity(id);
    let progress = actor.get::<Progress>().unwrap();
    assert_eq!(actor.get::<Character>().unwrap().name, "隼");
    assert_eq!(progress.level, MAX_LEVEL);
    assert_eq!(
        actor.get::<Hero>().unwrap().combat.life,
        progress.stats().max_life
    );
    assert!(actor.get::<Quests>().unwrap().north_open());
    assert!(!app.world().contains_resource::<crate::login::Login>());
    let travel = app.world().resource::<Travel>();
    assert_eq!(travel.source, Some(Scene::Town));
    assert_eq!(Point::all().count(), City::ALL.len() + Region::ALL.len());
    for point in Point::all() {
        assert!(travel.known(point.scene) && travel.visited(point.scene));
        if point.scene != Scene::Town {
            assert_eq!(travel.blocked(point.scene), None, "{point:?}");
        }
    }
    // Simulate only the renderer's ready signal. Use the real transfer,
    // fixed tick, checkpoint and arrival checks for every stop.
    for point in Point::all().skip(1).chain(Point::at(Scene::Town)) {
        app.world_mut().get_mut::<Visit>(id).unwrap().map = true;
        let mut t = app.world_mut().resource_mut::<Travel>();
        t.request(point.scene);
        assert!(t.pending(), "{point:?}");
        t.prepared = Some(point.scene);
        app.update();
        let visit = app.world().get::<Visit>(id).unwrap();
        assert_eq!(visit.scene, point.scene);
        assert!(
            visit
                .position(app.world().get::<Hero>(id).unwrap())
                .distance(point.pos)
                < 0.1
        );
        let session = app.world().resource::<Session>();
        assert_eq!(session.error, None);
        assert_eq!(session.snapshot().city, point.scene.home());
        assert_eq!(session.snapshot().discovery, Discovery::tour());
    }
}

#[test]
fn only_tour_can_leave_mid_attack_away_from_a_marker() {
    let (mut app, id) = tour_app();
    let dest = Scene::Field(Region::Palace);
    let start = Scene::Town;
    let mut h = app.world_mut().get_mut::<Hero>(id).unwrap();
    h.relocate(Hero::in_town(crate::town::SPAWN));
    let hp = h.combat.life - 5;
    h.combat.life = hp;
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::Space);
    keys.press(KeyCode::KeyJ);
    app.update();
    let hero = app.world().get::<Hero>(id).unwrap();
    assert!(!hero.grounded && hero.combat.busy());
    assert!(!Point::at(start).unwrap().near(Visit::local(hero)));
    let cooldown = hero.combat.cooldown;
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    keys.press(KeyCode::KeyM);
    app.update();
    assert!(app.world().get::<Visit>(id).unwrap().map);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();

    // An identical profile in normal play does not confer tour privileges.
    let snapshot = app.world().resource::<Session>().snapshot();
    let mut normal = Travel::default();
    normal.restore(&snapshot);
    normal.level = snapshot.progress.level;
    normal.north = snapshot.quests.north_open();
    normal.request(dest);
    assert!(!normal.pending());
    normal.source = Some(start);
    normal.tick(true);
    normal.request(dest);
    assert!(!normal.pending());
    // Even if conditions change after the original confirmation, the
    // pre-transfer check still rejects leaving an invalid source.
    normal.combat = 0;
    normal.request(dest);
    assert!(normal.pending());
    normal.prepared = Some(dest);
    let tour = app.world_mut().remove_resource::<Travel>().unwrap();
    app.insert_resource(normal);
    app.update();
    assert_eq!(app.world().get::<Visit>(id).unwrap().scene, start);
    assert!(!app.world().resource::<Travel>().pending());

    app.insert_resource(tour);
    let mut travel = app.world_mut().resource_mut::<Travel>();
    travel.tick(true);
    travel.request(Scene::Court(42));
    assert!(!travel.pending());
    travel.request(dest);
    assert!(travel.pending());
    app.update();
    assert_eq!(app.world().get::<Visit>(id).unwrap().scene, start);
    app.world_mut().resource_mut::<Travel>().prepared = Some(dest);
    app.update();
    let visit = app.world().get::<Visit>(id).unwrap();
    let h = app.world().get::<Hero>(id).unwrap();
    assert_eq!(visit.scene, dest);
    assert!(!visit.map && h.combat.swing.is_none() && h.combat.wave.is_none());
    assert_eq!(h.combat.life, hp);
    assert!(
        h.combat
            .cooldown
            .iter()
            .zip(cooldown)
            .all(|(&after, before)| after == before.saturating_sub(1))
    );
}

#[test]
fn tour_can_open_the_map_from_a_court_and_cancel_before_leaving() {
    let (mut app, id) = tour_app();
    let scene = app.world_mut().resource_mut::<Arenas>().enter(true);
    app.world_mut().entity_mut(id).insert((
        Visit {
            scene,
            court_origin: City::Beiming,
            ..default()
        },
        Hero::default(),
    ));
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyM);
    app.update();
    assert!(app.world().get::<Visit>(id).unwrap().map);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    let mut travel = app.world_mut().resource_mut::<Travel>();
    travel.request(Scene::Field(Region::Gorge));
    assert!(travel.pending());
    travel.cancel();
    app.update();
    assert_eq!(app.world().get::<Visit>(id).unwrap().scene, scene);
    app.world_mut()
        .resource_mut::<Travel>()
        .request(Scene::Beiming);
    app.update();
    assert_eq!(app.world().get::<Visit>(id).unwrap().scene, Scene::Beiming);
}
