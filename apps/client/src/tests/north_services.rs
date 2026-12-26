//! Headless play through the same orders, checkpoint, restore and travel
//! systems as a local session. Only the walks between town desks are skipped.
use super::{
    feet, hero, local_entity, simulation,
    sun_campaign::{act, bag, order, progress, quests, step},
    visit,
};
use crate::{
    character::{Character, CharacterId, InnId, LocalPlayer, WeaponId},
    input::{Actions, InputCursor, Travel},
    inventory::{Item, Product, Stack},
    movement::Hero,
    panels::Panels,
    progression::Progress,
    quests::{Npc, Quest, Stage},
    recall,
    save::{self, Profile, Session},
    scene::{Arenas, City, Region, Scene},
    services::Order,
    settings::Menu,
    terrain, town, waypoints,
};
use bevy::prelude::*;
use std::path::{Path, PathBuf};

struct Run {
    app: App,
    path: PathBuf,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn login(path: &Path) -> App {
    let mut session = Session::open(path.to_owned());
    session.enter("归鸿").unwrap();
    let mut app = simulation();
    app.init_resource::<Panels>()
        .init_resource::<Menu>()
        .add_systems(Startup, (town::simulation_colliders, terrain::colliders));
    save::install_session(&mut app, session);
    waypoints::install(&mut app);
    app.world_mut().spawn((
        LocalPlayer,
        Character::swordsman(CharacterId(1), "", WeaponId(1)),
    ));
    app.finish();
    app.cleanup();
    // The first frame runs restore before fixed simulation can consume a
    // tick of the medicine cooldown read from the checkpoint.
    app.update();
    assert_eq!(app.world().resource::<Session>().error, None);
    app
}

impl Run {
    fn new(label: &str, level: u16) -> Self {
        let path =
            std::env::temp_dir().join(format!("swordman-north-{label}-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        let mut p = Profile {
            name: "归鸿".into(),
            progress: Progress { level, ..default() },
            life: 1,
            ..default()
        };
        p.bag.quick = Item::JadePill;
        p.bag
            .grant(
                5000,
                &[Stack::new(Item::Sand, 10), Stack::new(Item::Fang, 3)],
            )
            .unwrap();
        Session::open(path.clone()).write(p).unwrap();
        Self {
            app: login(&path),
            path,
        }
    }

    fn relog(&mut self) -> Profile {
        self.app.world_mut().write_message(AppExit::Success);
        self.app.update();
        let saved = self.app.world().resource::<Session>();
        assert_eq!(saved.error, None);
        let expected = saved.snapshot();
        self.app = login(&self.path);
        let actor = self
            .app
            .world()
            .get::<Character>(local_entity(&self.app))
            .unwrap();
        assert_eq!(actor.name, expected.name);
        assert_eq!((actor.weapon, actor.inn), (expected.weapon, expected.inn));
        assert_eq!(bag(&self.app), &expected.bag);
        assert_eq!(progress(&self.app), &expected.progress);
        assert_eq!(quests(&self.app), &expected.quests);
        assert_eq!(hero(&self.app).combat.life, expected.life);
        self.at(expected.city, expected.safe.into());
        expected
    }

    fn at(&self, city: City, point: Vec2) {
        let v = visit(&self.app);
        assert_eq!(v.scene, city.scene());
        assert!(v.position(hero(&self.app)).distance(point) < 0.01);
    }

    fn stand(&mut self, point: Vec2) {
        let id = local_entity(&self.app);
        let scene = visit(&self.app).scene;
        assert!(town::arrivals_clear(scene, point));
        self.app
            .world_mut()
            .get_mut::<Hero>(id)
            .unwrap()
            .relocate(Hero::in_city(scene, point));
    }

    fn send(&mut self, actions: Actions) {
        let seq = self
            .app
            .world()
            .get::<InputCursor>(local_entity(&self.app))
            .unwrap()
            .0
            + 1;
        step(&mut self.app, seq.try_into().unwrap(), actions, true);
    }

    fn service(&mut self, npc: Option<Npc>, request: Order) {
        let mut s = self.app.world_mut().remove_resource::<Session>().unwrap();
        order(&mut self.app, &mut s, npc, request);
        self.app.insert_resource(s);
        self.app.update();
    }

    fn ride(&mut self, to: City) {
        let old = self.app.world().resource::<Session>().snapshot();
        self.service(Some(Npc::Clerk), Order::CoachRide(to));
        self.at(to, to.arrival());
        let arrived = self.app.world().resource::<Session>().snapshot();
        assert_eq!((arrived.city, arrived.inn), (to, old.inn));
        assert_eq!(arrived.bag.gold, old.bag.gold);
        assert!(
            self.app
                .world()
                .resource::<waypoints::Travel>()
                .known(to.scene())
        );
    }

    fn recall(&mut self, inn: InnId) {
        let before = visit(&self.app).scene;
        self.send(act(Travel::ReturnToInn));
        assert!(hero(&self.app).recall.ticks > 0);
        for _ in 1..recall::TICKS - 1 {
            self.app.update();
        }
        assert_eq!(visit(&self.app).scene, before);
        self.app.update();
        self.at(inn.city(), town::SPAWN);
        assert_eq!(hero(&self.app).recall.ticks, 0);
    }
}

#[test]
fn lv100_uses_northern_shops_and_keeps_the_western_inn_until_rebinding() {
    let mut r = Run::new("shops", 100);
    r.ride(City::Chixia);
    r.service(Some(Npc::Inn), Order::Bind);
    r.ride(City::Beiming);
    assert_eq!(
        quests(&r.app).stage(Quest::EmptyBags, 100),
        Stage::Active(0)
    );
    assert_eq!(r.relog().inn, InnId::SUN);
    assert_eq!(hero(&r.app).combat.life, 1);
    let p = Product::RevivePill;
    r.service(Some(Npc::Herbalist), Order::Buy(p, 2));
    assert_eq!(bag(&r.app).quick, Item::JadePill);
    r.service(Some(Npc::Herbalist), Order::Quick(p));
    r.send(Actions {
        medicine: true,
        ..default()
    });
    let hp = progress(&r.app).stats().max_life;
    assert_eq!(
        hero(&r.app).combat.life,
        1 + (hp as f32 * 0.6).round() as i32
    );
    assert_eq!(bag(&r.app).count(Item::RevivePill), 1);
    r.service(Some(Npc::Inn), Order::Rest);
    assert_eq!(hero(&r.app).combat.life, hp);
    let sale = bag(&r.app).junk_value(&[Item::Fang]);
    r.service(Some(Npc::Trader), Order::Sell(vec![Item::Fang]));
    let (gold, sand) = progress(&r.app).enhance_cost().unwrap();
    r.service(Some(Npc::Smith), Order::Enhance);
    r.service(None, Order::Train(0));
    let fee = progress(&r.app).respec_cost();
    r.service(Some(Npc::Coach), Order::Respec);
    let saved = r.relog();
    assert_eq!(saved.progress.spent(), 0);
    assert_eq!(saved.progress.enhancement, 1);
    assert_eq!(saved.bag.count(Item::Sand), 10 - sand);
    assert_eq!(saved.bag.count(Item::Fang), 0);
    assert_eq!(saved.bag.gold, 5000 - 2 * p.price() + sale - gold - fee);
    assert_eq!(saved.bag.quick, Item::RevivePill);
    r.recall(InnId::SUN);
    r.ride(City::Beiming);
    r.service(Some(Npc::Inn), Order::Bind);
    r.ride(City::Qingmo);
    assert_eq!(r.relog().inn, InnId::SNOW);
    r.recall(InnId::SNOW);
}

#[test]
fn both_snow_courts_return_to_the_northern_gate_and_exit_flushes_the_last_move() {
    let mut r = Run::new("court", 119);
    r.ride(City::Beiming);
    r.stand(town::COURT);
    for (input, enemies) in [(Travel::Practice, 0), (Travel::Interact, 4)] {
        r.send(act(input));
        let court = visit(&r.app).scene;
        assert!(matches!(court, Scene::Court(_)));
        assert_eq!(visit(&r.app).home(), City::Beiming);
        assert_eq!(
            r.app.world().resource::<Arenas>().get(court).mobs.len(),
            enemies
        );
        r.send(act(Travel::Restart));
        assert_ne!(visit(&r.app).scene, court);
        assert_eq!(visit(&r.app).home(), City::Beiming);
        r.send(act(Travel::ReturnToTown));
        r.at(City::Beiming, town::COURT);
    }
    // A position-only change normally waits for a three-second checkpoint.
    let last = vec2(0., -14.);
    r.stand(last);
    let saved = r.relog();
    assert_eq!(saved.safe, last.to_array());
    assert_eq!(saved.inn, InnId::RAIN);
    r.service(Some(Npc::Herbalist), Order::Buy(Product::RevivePill, 1));
    assert_eq!(bag(&r.app).quick, Item::JadePill);
}

#[test]
fn frost_defeat_and_exit_restore_local_safety_without_rebinding_or_clearing_mail() {
    let mut r = Run::new("revive", 120);
    r.ride(City::Beiming);
    r.service(Some(Npc::Herbalist), Order::Buy(Product::RevivePill, 1));
    r.stand(vec2(-14., -4.));
    r.send(act(Travel::Interact));
    assert_eq!(
        quests(&r.app).stage(Quest::EmptyBags, 120),
        Stage::Active(1)
    );
    let original = quests(&r.app).clone();
    let field = Region::Frost;
    r.stand(field.gate());
    r.send(act(Travel::Interact));
    assert_eq!(visit(&r.app).scene, Scene::Field(field));
    let road = terrain::routes(field)[0].0;
    let mut next = 1;
    for _ in 0..60 * 30 {
        if hero(&r.app).combat.life == 0 {
            break;
        }
        let pos = (feet(&r.app) - field.origin()).xz();
        if next == 1 && pos.distance(road[1]) < 1. {
            next = 2;
        }
        let direction = (road[next] - pos).normalize_or_zero();
        r.send(Actions {
            direction,
            ..default()
        });
    }
    assert_eq!(hero(&r.app).combat.life, 0);
    assert!(
        r.app
            .world()
            .resource::<waypoints::Travel>()
            .known(Scene::Field(field))
    );
    r.send(act(Travel::Interact));
    r.at(City::Beiming, town::SPAWN);
    let saved = r.relog();
    assert_eq!(
        (saved.city, saved.region, saved.inn),
        (City::Beiming, None, InnId::RAIN)
    );
    assert_eq!(saved.safe, town::SPAWN.to_array());
    assert_eq!(saved.life, saved.progress.stats().max_life);
    assert_eq!(saved.quests, original);
    assert_eq!(saved.bag.count(Item::RevivePill), 1);
    assert!(
        r.app
            .world()
            .resource::<waypoints::Travel>()
            .known(Scene::Field(field))
    );
}

#[test]
fn tianque_without_previous_contracts_and_independent_inn() {
    let mut r = Run::new("sky", 150);
    r.ride(City::Tianque);
    assert_eq!(r.relog().inn, InnId::RAIN);
    assert_eq!(quests(&r.app).stage(Quest::Receipt, 150), Stage::Active(0));
    r.stand(vec2(-14., -4.));
    r.send(Actions::default());
    assert!(hero(&r.app).grounded);
    for expected in [Stage::Active(1), Stage::Deliver] {
        r.send(act(Travel::Interact));
        assert_eq!(
            quests(&r.app).stage(Quest::Receipt, 150),
            expected,
            "pos={:?} grounded={} notice={:?}",
            visit(&r.app).position(hero(&r.app)),
            hero(&r.app).grounded,
            hero(&r.app).recall.notice
        );
    }
    r.service(Some(Npc::Clerk), Order::Claim(Quest::Receipt));
    r.service(Some(Npc::Inn), Order::Bind);
    r.service(Some(Npc::Herbalist), Order::Buy(Product::RevivePill, 1));
    r.stand(town::COURT);
    for (command, n) in [(Travel::Practice, 0), (Travel::Interact, 4)] {
        r.send(act(command));
        let room = visit(&r.app).scene;
        assert!(matches!(room, Scene::Court(_)));
        assert_eq!(r.app.world().resource::<Arenas>().get(room).mobs.len(), n);
        r.send(act(Travel::ReturnToTown));
        r.at(City::Tianque, town::COURT);
    }
    r.ride(City::Qingmo);
    r.recall(InnId::CLOUD);
    let saved = r.relog();
    assert_eq!(saved.city, City::Tianque);
    assert_eq!(saved.quests.stage(Quest::Receipt, 150), Stage::Done);
}
