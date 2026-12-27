//! Exercise the normal controller, movement, field settlement, merchant and
//! revisioned file store. No direct calls into the controller's state machine.
use crate::{
    auto::{Halt, Pilot},
    character::{Character, InnId, LocalPlayer, WeaponId},
    inventory::{Bag, CAPACITY, Item, MEDICINE_TICKS, Product, Stack},
    loot::Journal,
    movement::Hero,
    progression::Progress,
    quests::Npc,
    save::{Profile, Session},
    scene::{Arenas, Region, Scene},
    terrain,
    town::{self, Visit},
};
use bevy::{ecs::component::Mutable, prelude::*};
use std::path::PathBuf;

// Outside the interaction radius of the gate and the boundary of any pack.
// The hunter waits here without incidental drops changing the test budget.
const ANCHOR: Vec2 = Vec2::new(0., 13.);
const MINUTE: usize = 60 * 60;

struct Hunt {
    app: App,
    player: Entity,
    folder: PathBuf,
}

impl Drop for Hunt {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Hunt {
    fn start(label: &str, region: Region, anchor: Vec2, level: u16, bag: Bag) -> Self {
        let progress = Progress { level, ..default() };
        let profile = Profile {
            name: "行舟".into(),
            life: progress.stats().max_life,
            progress,
            bag,
            region: Some(region),
            city: region.city().home(),
            safe: region.gate().to_array(),
            inn: InnId::RAIN,
            ..default()
        };
        Self::from_profile(label, profile, anchor)
    }

    fn from_profile(label: &str, profile: Profile, anchor: Vec2) -> Self {
        let folder =
            std::env::temp_dir().join(format!("swordman-auto-{}-{label}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let mut session = Session::open(folder.clone());
        session.select_school(profile.school);
        session.enter(&profile.name).unwrap();
        session.write(profile.clone()).unwrap();
        let region = profile.region.unwrap();
        let mut hero = Hero::field(region, anchor);
        hero.combat.life = profile.life;
        let mut character = Character::new(profile.school, profile.id, &profile.name, WeaponId(1));
        character.inn = profile.inn;

        let mut app = super::simulation();
        app.insert_resource(session)
            .add_systems(Startup, (town::simulation_colliders, terrain::colliders))
            .edit_schedule(FixedUpdate, |s| {
                s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
            });
        let player = app
            .world_mut()
            .spawn((
                LocalPlayer,
                character,
                Visit {
                    scene: Scene::Field(region),
                    ..default()
                },
                hero,
                profile.progress,
                profile.bag,
                profile.quests,
            ))
            .id();
        app.finish();
        app.cleanup();
        for _ in 0..6 {
            app.update();
        }
        let mut run = Self {
            app,
            player,
            folder,
        };
        let mut pilot = run.edit::<Pilot>();
        pilot.radius = 10;
        pilot.limit = 5;
        pilot.toggle();
        run
    }

    fn get<T: Component>(&self) -> &T {
        self.app.world().get::<T>(self.player).unwrap()
    }

    fn edit<T: Component<Mutability = Mutable>>(&mut self) -> Mut<'_, T> {
        self.app.world_mut().get_mut::<T>(self.player).unwrap()
    }

    fn scene(&self) -> Scene {
        self.get::<Visit>().scene
    }

    fn pos(&self) -> Vec2 {
        self.get::<Visit>().position(self.get::<Hero>())
    }

    fn pilot(&self) -> &Pilot {
        self.get::<Pilot>()
    }

    fn halted(&self) -> bool {
        self.app.world().resource::<Halt>().0
    }

    fn disk(&self) -> Profile {
        let other = Session::open(self.folder.clone());
        assert!(other.error.is_none(), "{:?}", other.error);
        other.snapshot()
    }

    fn step(&mut self) {
        let world = self.app.world_mut();
        let mut time = world.resource_mut::<Time<Fixed>>();
        let dt = time.timestep();
        time.advance_by(dt);
        world.run_schedule(FixedUpdate);
    }

    fn advance(&mut self, frames: usize) {
        for _ in 0..frames {
            self.step();
        }
    }

    fn until(&mut self, budget: usize, condition: impl Fn(&Self) -> bool) {
        for _ in 0..budget {
            self.step();
            if condition(self) {
                return;
            }
        }
        panic!(
            "after {budget} ticks: {:?} {:?}, {}, paused={}, gold={}, trips={}, spent={}",
            self.scene(),
            self.pos(),
            self.pilot().status(),
            self.halted(),
            self.get::<Bag>().gold,
            self.pilot().stats.trips,
            self.pilot().stats.spent
        );
    }

    fn purchase_and_return(&mut self, region: Region, product: Product, count: u32, trip: u64) {
        let wallet = self.get::<Bag>().gold;
        let item = self.get::<Bag>().quick;
        let cost = product.price() * u64::from(count);
        let spent = self.pilot().stats.spent;
        assert_eq!(self.get::<Bag>().count(item), 0);
        self.until(MINUTE, |s| s.scene().is_city());
        assert_eq!(self.scene(), region.city());
        assert_eq!(self.get::<Bag>().gold, wallet);

        self.until(MINUTE, |s| s.get::<Bag>().gold != wallet);
        assert_eq!(self.scene(), region.city());
        assert!(self.pos().distance(Npc::Herbalist.position()) < 3.);
        assert_eq!(self.get::<Bag>().gold, wallet - cost);
        assert_eq!(self.get::<Bag>().count(item), count);
        let saved = self.disk();
        assert_eq!(saved.city.scene(), region.city());
        assert_eq!(saved.inn, InnId::RAIN);
        assert_eq!(saved.bag.gold, wallet - cost);
        assert_eq!(saved.bag.count(item), count);
        assert_eq!(saved.bag.quick, item);

        self.until(MINUTE, |s| {
            s.scene() == Scene::Field(region) && s.pos().distance(ANCHOR) < 2.
        });
        self.advance(60);
        assert!(self.pilot().enabled(), "{}", self.pilot().status());
        assert!(!self.halted());
        assert_eq!(self.get::<Character>().inn, InnId::RAIN);
        assert_eq!(self.get::<Bag>().gold, wallet - cost);
        assert_eq!(self.get::<Bag>().count(item), count);
        assert_eq!(self.pilot().stats.trips, trip);
        assert_eq!(self.pilot().stats.spent, spent + cost);
        assert_eq!(self.pilot().stats.gold, 0);
    }
}

fn shortage(gold: u64) -> Bag {
    Bag {
        gold,
        quick: Item::Jinchuang,
        auto: 40,
        ..default()
    }
}

#[test]
fn two_western_restock_trips_each_charge_once_and_keep_the_eastern_inn() {
    let product = Product::JadePill;
    let money = product.price() * 11;
    let mut run = Hunt::start(
        "twice",
        Region::Dunes,
        ANCHOR,
        80,
        Bag {
            quick: Item::JadePill,
            ..shortage(money)
        },
    );
    run.purchase_and_return(Region::Dunes, product, 5, 1);

    // Apply damage only. The real 3 s cooldown and automatic medicine system
    // empty the first purchase. No manual bag edit or reset of the pilot.
    for left in (0..5).rev() {
        run.edit::<Hero>().combat.life = 1;
        run.until(usize::from(MEDICINE_TICKS) + 1, |s| {
            s.get::<Bag>().count(Item::JadePill) == left
        });
    }
    run.purchase_and_return(Region::Dunes, product, 5, 2);
    assert_eq!(run.pilot().stats.doses, 5);
    assert_eq!(run.pilot().stats.spent, 10 * product.price());
    assert_eq!(run.disk().bag.gold, product.price());
}

#[test]
fn pharmacy_rechecks_auto_and_current_quick_stock_before_charging() {
    let wallet = 10 * Product::SmallPill.price();
    for (label, auto, stock, bought) in [
        ("disabled", 0, 0, 0),
        ("stocked", 40, 2, 0),
        ("still-empty", 40, 0, 5),
    ] {
        let mut bag = shortage(wallet);
        if stock > 0 {
            bag.grant(0, &[Stack::new(Item::SmallPill, stock)]).unwrap();
        }
        let mut run = Hunt::start(label, Region::Chama, ANCHOR, 5, bag);
        run.until(MINUTE, |s| {
            s.scene() == Scene::Town && s.pos().distance(Npc::Herbalist.position()) < 2.
        });
        assert_eq!(run.get::<Bag>().gold, wallet);
        // Model changing the bag settings while the panel has paused play.
        run.edit::<Bag>().auto = auto;
        if auto > 0 {
            run.edit::<Bag>().quick = Item::SmallPill;
        }
        run.until(MINUTE, |s| {
            s.scene() == Scene::Field(Region::Chama) && s.pos().distance(ANCHOR) < 1.
        });
        run.advance(60);
        let spent = u64::from(bought) * Product::SmallPill.price();
        assert!(run.pilot().enabled() && !run.halted(), "{label}");
        assert_eq!(run.pilot().stats.trips, u64::from(bought > 0));
        assert_eq!(run.pilot().stats.spent, spent);
        let disk = run.disk();
        for bag in [run.get::<Bag>(), &disk.bag] {
            assert_eq!(bag.gold, wallet - spent, "{label}");
            assert_eq!(bag.count(Item::Jinchuang), 0);
            assert_eq!(bag.count(Item::SmallPill), stock + bought);
        }
    }
}

#[test]
fn exactly_one_dose_is_enough_but_one_coin_short_stops_in_town() {
    let price = Product::Jinchuang.price();
    let mut paid = Hunt::start("exact", Region::Chama, ANCHOR, 5, shortage(price));
    paid.purchase_and_return(Region::Chama, Product::Jinchuang, 1, 1);
    assert_eq!(paid.get::<Bag>().gold, 0);

    let mut short = Hunt::start("short", Region::Chama, ANCHOR, 5, shortage(price - 1));
    short.until(MINUTE, |s| !s.pilot().enabled());
    short.advance(60);
    assert_eq!(short.scene(), Scene::Town);
    assert!(!short.halted());
    assert_eq!(short.pilot().stats.spent, 0);
    assert_eq!(short.get::<Bag>().count(Item::Jinchuang), 0);
    assert_eq!(short.get::<Bag>().gold, price - 1);
    assert_eq!(short.disk().bag.gold, price - 1);
}

#[test]
fn only_actual_overflow_triggers_retreat_and_preserves_unclaimed_loot() {
    let mut bag = Bag {
        slots: vec![Stack::new(Item::Cake, Item::Cake.limit()); CAPACITY - 1],
        ..default()
    };
    bag.slots
        .push(Stack::new(Item::Sand, Item::Sand.limit() - 1));
    bag.filter
        .blocked_qualities
        .insert(crate::inventory::Quality::Common);
    let mut run = Hunt::start("overflow", Region::Chama, ANCHOR, 5, bag);
    let scene = run.scene();
    let feet = run.get::<Hero>().feet(1.);
    run.edit::<Journal>()
        .scatter(scene, feet, vec![Stack::new(Item::Fang, 1)]);
    run.advance(20);
    assert!(run.pilot().enabled(), "{}", run.pilot().status());
    assert_eq!(run.get::<Bag>().count(Item::Fang), 0);
    run.edit::<Journal>()
        .scatter(scene, feet, vec![Stack::new(Item::Sand, 2)]);
    run.until(MINUTE, |s| !s.pilot().enabled());
    assert_eq!(run.scene(), Scene::Town);
    assert!(!run.halted());
    assert_eq!(run.pilot().stats.spent, 0);
    assert_eq!(run.pilot().stats.sand, 1);
    assert_eq!(run.get::<Bag>().count(Item::Sand), Item::Sand.limit());
    assert_eq!(
        run.get::<Bag>().count(Item::Cake),
        (CAPACITY - 1) as u32 * Item::Cake.limit()
    );
    assert!(
        run.get::<Journal>()
            .drops
            .iter()
            .any(|d| d.scene == scene && d.stack == Stack::new(Item::Sand, 1))
    );
}

#[test]
fn proactive_targeting_accepts_four_levels_below_but_not_five() {
    // Keep the real level-one wolf pack; outside its 5.8 m alert and within
    // the 10 m hunt radius only the pilot can initiate this engagement.
    for (level, label) in [(5, "four"), (6, "five")] {
        let mut run = Hunt::start(
            label,
            Region::Chama,
            vec2(-20., 39.5),
            level,
            Bag::default(),
        );
        let scene = run.scene();
        let pos = run.get::<Hero>().feet(1.);
        let mut arenas = run.app.world_mut().resource_mut::<Arenas>();
        let arena = arenas.get_mut(scene);
        arena.mobs.retain(|m| m.level == 1);
        assert!(!arena.mobs.is_empty());
        // The nearest of eight wolves is huntable. None can alert its pack first.
        let nearest = arena
            .mobs
            .iter()
            .map(|m| pos.distance(m.pos))
            .fold(f32::INFINITY, f32::min);
        assert!((5.8..10.).contains(&nearest), "nearest wolf at {nearest} m");
        if level == 5 {
            run.until(600, |s| s.pilot().stats.kills > 0);
            assert!(run.pilot().stats.xp > 0);
            assert_eq!(run.get::<Progress>().xp, run.pilot().stats.xp);
        } else {
            // An empty patrol after filtering must outlast the route timeout.
            run.advance(2 * MINUTE);
            assert!(run.pilot().enabled(), "{}", run.pilot().status());
            assert_eq!(run.pilot().stats.kills, 0);
            assert_eq!(run.get::<Progress>().xp, 0);
            assert!(
                run.app
                    .world()
                    .resource::<Arenas>()
                    .get(scene)
                    .mobs
                    .iter()
                    .all(|m| m.hp == m.max)
            );
        }
    }
}

#[test]
fn defeat_leaves_the_player_down_without_an_automatic_respawn() {
    let mut run = Hunt::start("death", Region::Chama, ANCHOR, 5, Bag::default());
    run.advance(10);
    assert!(run.pilot().enabled());
    run.edit::<Hero>().combat.life = 0;
    run.until(2, |s| !s.pilot().enabled());
    let ticks = run.pilot().stats.ticks;
    run.advance(180);
    assert_eq!(run.scene(), Scene::Field(Region::Chama));
    assert_eq!(run.get::<Hero>().combat.life, 0);
    assert_eq!(run.pilot().stats.ticks, ticks);
    assert_eq!(run.pilot().stats.spent, 0);
}

#[test]
fn a_stale_save_at_the_pharmacy_pauses_without_publishing_any_purchase() {
    let wallet = 10 * Product::Jinchuang.price();
    let mut run = Hunt::start("conflict", Region::Chama, ANCHOR, 5, shortage(wallet));
    run.until(MINUTE, |s| s.scene() == Scene::Town);
    let mut other = Session::open(run.folder.clone());
    let mut external = other.snapshot();
    external.bag.gold += 1;
    other.write(external.clone()).unwrap();
    run.until(MINUTE, Hunt::halted);
    run.advance(180);
    assert!(run.halted());
    assert!(!run.pilot().enabled());
    assert_eq!(run.pilot().stats.spent, 0);
    assert_eq!(run.get::<Bag>().gold, wallet);
    assert_eq!(run.get::<Bag>().count(Item::Jinchuang), 0);
    assert_eq!(run.disk(), external);
}

#[test]
fn using_and_picking_up_the_same_medicine_in_one_tick_counts_the_dose_once() {
    let mut bag = shortage(Product::Jinchuang.price() * 5);
    bag.grant(0, &[Stack::new(Item::Jinchuang, 1)]).unwrap();
    let mut run = Hunt::start("replacement", Region::Chama, ANCHOR, 5, bag);
    run.advance(10);
    assert!(run.pilot().enabled());
    let scene = run.scene();
    let feet = run.get::<Hero>().feet(1.);
    run.edit::<Hero>().combat.life = 1;
    run.edit::<Journal>()
        .scatter(scene, feet, vec![Stack::new(Item::Jinchuang, 1)]);
    run.step();
    assert_eq!(run.get::<Bag>().medicine_cd, MEDICINE_TICKS);
    assert_eq!(run.get::<Bag>().count(Item::Jinchuang), 1);
    assert!(run.get::<Journal>().drops.is_empty());
    assert!(run.get::<Hero>().combat.life > 1);
    run.advance(60);
    assert!(run.pilot().enabled());
    assert_eq!(run.pilot().stats.doses, 1);
    assert_eq!(run.pilot().stats.trips, 0);
    assert_eq!(run.pilot().stats.spent, 0);
    assert_eq!(run.scene(), scene);
    assert!(run.pos().distance(ANCHOR) < 1.);
}

#[test]
fn every_field_restocks_in_its_own_city_then_resumes_combat_at_the_original_camp() {
    for (region, custom) in Region::ALL
        .map(|r| (r, false))
        .into_iter()
        .chain([(Region::Frost, true)])
    {
        let (mut profile, anchor, mut product) = super::auto_long::setup(region, 0);
        if custom {
            // A player can choose the northern pill before its recommended level.
            profile.bag.quick = Item::RevivePill;
            product = Product::RevivePill;
        }
        let field = Scene::Field(region);
        let city = region.city();
        let medicine = profile.bag.quick;
        let wallet = profile.bag.gold;
        let inn = profile.inn;
        let level = profile.progress.level;
        let weapon = profile.progress.enhancement;
        assert_eq!(profile.bag.count(medicine), 0);
        let mut run = Hunt::from_profile(
            &format!("roundtrip-{region:?}-{medicine:?}"),
            profile,
            anchor,
        );
        let cap = run.pilot().limit;
        let cost = product.price() * u64::from(cap);
        let check_active = |s: &Hunt| {
            assert!(
                s.pilot().enabled() && !s.halted(),
                "{region:?} Lv.{level} +{weapon} at {:?} {:?}: {} (life={}, ticks={})",
                s.scene(),
                s.pos(),
                s.pilot().status(),
                s.get::<Hero>().combat.life,
                s.pilot().stats.ticks
            );
            assert_eq!(s.get::<Character>().inn, inn);
        };

        run.until(2 * MINUTE, |s| !s.pilot().enabled() || s.scene() != field);
        check_active(&run);
        assert_eq!(run.scene(), city);
        assert!(run.pos().distance(region.gate()) < 1.);
        run.until(MINUTE, |s| {
            !s.pilot().enabled() || s.pilot().stats.trips > 0
        });
        check_active(&run);
        assert_eq!(run.scene(), city);
        assert!(run.pos().distance(Npc::Herbalist.position()) < 2.2);
        let receipt = run.disk();
        assert_eq!(receipt.city.scene(), city);
        assert_eq!(receipt.inn, inn);
        assert_eq!(receipt.bag.gold, wallet - cost);
        assert_eq!(receipt.bag.count(medicine), cap);

        run.until(MINUTE, |s| !s.pilot().enabled() || s.scene() != city);
        check_active(&run);
        assert_eq!(run.scene(), field);
        assert!(run.pos().distance(region.entry()) < 1.);
        run.until(2 * MINUTE, |s| {
            !s.pilot().enabled() || s.pos().distance(anchor) < 1.
        });
        check_active(&run);
        assert_eq!(run.scene(), field);
        assert_eq!(run.pilot().stats.kills, 0);
        run.until(30 * 60, |s| {
            !s.pilot().enabled() || s.pilot().stats.kills > 0
        });
        check_active(&run);
        let stats = &run.pilot().stats;
        assert_eq!((stats.trips, stats.spent, stats.deaths), (1, cost, 0));
        assert!(stats.kills > 0 && stats.xp > 0);
        assert_eq!(run.scene(), field);
        eprintln!(
            "restock {region:?} Lv.{level} +{weapon}: {city:?}, {medicine:?} x{cap}, cost={cost}, life={}, resumed after {} ticks",
            run.get::<Hero>().combat.life,
            stats.ticks
        );
    }
}

// A physical obstruction unknown to the route planner. The collision world
// must reject real movement while the controller retries and checks progress.
fn barricade(run: &mut Hunt) -> [Entity; 4] {
    use avian3d::prelude::{Collider, RigidBody};
    let center = run.get::<Hero>().feet(1.);
    let walls = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].map(|side| {
        let size = if side.x == 0. {
            vec3(4., 3., 0.3)
        } else {
            vec3(0.3, 3., 4.)
        };
        run.app
            .world_mut()
            .spawn((
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                Transform::from_translation(center + Vec3::Y * 1.5 + side * 1.5),
            ))
            .id()
    });
    // Let Avian publish the new colliders before driving FixedUpdate alone.
    for _ in 0..3 {
        run.app.update();
    }
    run.advance(90);
    assert!(run.pilot().enabled());
    let moved = run.get::<Hero>().feet(1.).distance(center);
    assert!(
        (0.35..2.).contains(&moved),
        "barricade displacement {moved}"
    );
    walls
}

#[test]
fn blocked_hunt_cannot_keep_resetting_the_escape_timeout_by_switching_targets() {
    // The first ordinary pack is in range across the level entrance. The
    // leash prevents it from chasing us into the safe area at z < 18.
    let mut run = Hunt::start("pursuit", Region::Pine, ANCHOR, 12, Bag::default());
    run.edit::<Pilot>().radius = 32;
    let _walls = barricade(&mut run);
    run.until(2 * MINUTE, Hunt::halted);
    assert!(!run.pilot().enabled());
    assert_eq!(run.pilot().status(), "无法安全撤离，挂机暂停");
    assert_eq!(run.scene(), Scene::Field(Region::Pine));
    assert_eq!(run.pilot().stats.kills, 0);
    assert_eq!(run.pilot().stats.spent, 0);
}

#[test]
fn a_productive_hunt_keeps_running_beyond_the_route_timeout() {
    let (profile, anchor, _) = super::auto_long::setup(Region::Pine, 10);
    let mut run = Hunt::from_profile("productive", profile, anchor);
    run.advance(MINUTE);
    let first = run.pilot().stats.kills;
    assert!(first > 0);
    run.advance(MINUTE);
    assert!(run.pilot().enabled() && !run.halted());
    assert_eq!(run.scene(), Scene::Field(Region::Pine));
    assert!(run.pilot().stats.kills > first);
}

#[test]
fn brief_obstruction_retries_without_a_second_charge() {
    let price = Product::Jinchuang.price();
    let mut run = Hunt::start("detour", Region::Chama, ANCHOR, 5, shortage(10 * price));
    let walls = barricade(&mut run);
    for wall in walls {
        run.app.world_mut().despawn(wall);
    }
    run.app.update();
    run.purchase_and_return(Region::Chama, Product::Jinchuang, 5, 1);
}

#[test]
fn blocked_escape_pauses_in_the_field_but_a_blocked_city_route_stops_safely() {
    let wallet = 10 * Product::Jinchuang.price();
    for (label, city) in [("outside", false), ("inside", true)] {
        let mut run = Hunt::start(label, Region::Chama, ANCHOR, 5, shortage(wallet));
        if city {
            run.until(MINUTE, |s| s.scene() == Scene::Town);
        }
        let scene = run.scene();
        barricade(&mut run);
        run.until(5 * 60, |s| !s.pilot().enabled());
        let stats = run.pilot().stats;
        run.advance(120);
        assert_eq!(run.scene(), scene);
        assert_eq!(run.halted(), !city, "{}", run.pilot().status());
        assert_eq!(run.pilot().stats.ticks, stats.ticks);
        assert_eq!((stats.trips, stats.spent), (0, 0));
        assert_eq!(run.get::<Bag>().gold, wallet);
        assert_eq!(run.disk().bag.gold, wallet);
    }
}

fn patrol(school: crate::character::School, minutes: usize) {
    patrol_at(school, minutes, Region::Pine);
}

fn patrol_at(school: crate::character::School, minutes: usize, region: Region) {
    let (mut profile, anchor, _) = super::auto_long::setup(region, 10);
    profile.school = school;
    profile.progress.school = profile.school;
    profile.weapon = profile.school.starter(WeaponId(1));
    profile.life = profile.progress.stats().max_life;
    let mut run = Hunt::from_profile(&format!("{region:?}-{school:?}-{minutes}"), profile, anchor);
    let (mut shots, mut last) = (0, 0);
    let mut damage = [0_i64; 3];
    let (mut cuts, mut misses, mut pinned) = (0, 0, 0);
    let mut casts = [0_usize; 3];
    let mut lost = [0_usize; 5];
    let mut targets = [0_usize; 4];
    let mut missed_needles = 0;
    let mut waiting = 0;
    let mut last_silk_tick = None;
    let mut previous: Vec<(crate::enemy::MobId, u64)> = Vec::new();
    let (mut throws, mut empty, mut current) = (0, 0, None);
    for minute in 1..=minutes {
        let mut costs = Vec::with_capacity(MINUTE);
        let (mut peak, mut checks) = (0, 0);
        for _ in 0..MINUTE {
            let arena = run.app.world().resource::<Arenas>().get(run.scene());
            peak = peak.max(arena.arrows.len());
            checks += arena.arrows.len() * arena.mobs.len();
            let start = std::time::Instant::now();
            run.step();
            costs.push(start.elapsed().as_micros());
            let c = &run.get::<Hero>().combat;
            if let Some(silk) = &c.silk {
                let mut cut = false;
                waiting += usize::from(run.pilot().status() == "等待安全出招");
                // 停顿步保留动作年龄，出手和命中窗口只统计一次。
                if let Some(a) = silk.action
                    && last_silk_tick.replace(c.tick) != Some(c.tick)
                {
                    if a.age == 0 {
                        casts[usize::from(a.slot)] += 1;
                        if a.slot == 2 {
                            let distinct = silk
                                .pins
                                .iter()
                                .map(|p| p.0)
                                .collect::<std::collections::BTreeSet<_>>()
                                .len();
                            targets[distinct] += 1;
                        }
                    }
                    let loss: i64 = c
                        .damage_log
                        .iter()
                        .map(|(_, amount)| i64::from(*amount))
                        .sum();
                    damage[a.slot as usize] += loss;
                    if a.slot == 0 && a.age == a.duration / 2 && loss == 0 {
                        missed_needles += 1;
                    }
                    if a.slot == 2 && a.age == 7 {
                        cut = true;
                        cuts += 1;
                        misses += u32::from(loss == 0);
                    }
                }
                pinned += silk.pins.iter().filter(|p| !previous.contains(p)).count();
                if !cut {
                    // 步末按可观测状态归因。击杀会卸针，不能全计为断线。
                    for &(id, end) in previous.iter().filter(|p| !silk.pins.contains(p)) {
                        let arena = run.app.world().resource::<Arenas>().get(run.scene());
                        let mob = arena.mobs.iter().find(|m| m.id() == id && m.hp > 0);
                        let reason = match mob {
                            None => 0,
                            _ if end <= c.tick => 1,
                            Some(m)
                                if m.pos.xz().distance(run.get::<Hero>().feet(1.).xz()) > 9. =>
                            {
                                2
                            }
                            _ if silk.pins.len() == 3 => 3,
                            _ => 4,
                        };
                        lost[reason] += 1;
                    }
                }
                previous.clone_from(&silk.pins);
            }
            if let Some(r) = &c.rain {
                if let Some(f) = &r.flight
                    && current.is_none()
                {
                    throws += 1;
                    current = Some((f.start, false));
                }
                if let Some((start, hit)) = &mut current {
                    *hit |= r.flight_hits > 0;
                    if let Some(f) = &r.flight {
                        assert_eq!(*start, f.start, "overlapping throws");
                    } else {
                        empty += u32::from(!*hit);
                        current = None;
                    }
                }
                for (i, (_, amount)) in c.damage_log.iter().enumerate() {
                    let slot = if i < r.flight_hits {
                        1
                    } else {
                        r.action.unwrap().slot as usize
                    };
                    damage[slot] += i64::from(*amount);
                }
            }
            if let Some(b) = &run.get::<Hero>().combat.bow
                && last != b.last_shot
            {
                shots += 1;
                last = b.last_shot;
            }
        }
        costs.sort_unstable();
        let s = run.pilot().stats;
        eprintln!(
            "region={region:?} school={school:?} minute={minute} kills={} xp={} gold={} spent={} alive={} active={} doses={} peak_arrows={peak} candidate_pairs={checks} p95_us={} shots={shots} hits={}",
            s.kills,
            s.xp,
            s.gold,
            s.spent,
            run.get::<Hero>().combat.life,
            run.pilot().enabled(),
            s.doses,
            costs[MINUTE * 95 / 100],
            run.get::<Hero>().combat.bow.as_ref().map_or(0, |b| b.hits)
        );
        if school == crate::character::School::Embroiderer {
            eprintln!(
                "region={region:?} cuts={cuts} misses={misses} removed_before_cut={}/{pinned} loss_dead_expired_range_replaced_other={lost:?} casts_JKL={casts:?} missed_J={missed_needles} L_targets={targets:?} unsafe_ticks={waiting} damage_JKL={damage:?} deaths={}",
                lost.iter().sum::<usize>(),
                s.deaths
            );
        }
        if school == crate::character::School::Umbrella {
            eprintln!(
                "throws={throws} empty={empty} damage_JKL={damage:?} deaths={} sand={}",
                s.deaths, s.sand
            );
        }
        assert!(run.pilot().enabled(), "{school:?} minute {minute}");
    }
    assert!(!run.halted());
    assert!(run.pilot().stats.kills > 0);
    assert!(run.get::<Hero>().combat.life > 0);
}
#[test]
fn embroiderer_hunts_at_the_pine_camp() {
    patrol(crate::character::School::Embroiderer, 1);
}
#[test]
#[ignore = "三十分钟自动巡猎"]
fn embroiderer_half_hour_patrol() {
    patrol(crate::character::School::Embroiderer, 30);
}
#[test]
fn umbrella_hunts_at_the_pine_camp() {
    patrol(crate::character::School::Umbrella, 1);
}
#[test]
#[ignore = "三十分钟自动巡猎"]
fn umbrella_half_hour_patrol() {
    patrol(crate::character::School::Umbrella, 30);
}
#[test]
fn archer_hunts_at_the_pine_camp() {
    patrol(crate::character::School::Archer, 1);
}
#[test]
#[ignore = "30 minutes of simulated patrol"]
fn archer_half_hour_patrol() {
    patrol(crate::character::School::Archer, 30);
}
#[test]
#[ignore = "paired half-hour control at the same level, camp and enhancement"]
fn swordsman_half_hour_control() {
    patrol(crate::character::School::Swordsman, 30);
}

#[test]
#[ignore = "四门派中后期各三十分钟自动巡猎"]
fn embroiderer_mid_late_patrol() {
    use crate::character::School::*;
    for region in [Region::Sun, Region::Empyrean] {
        for school in [Embroiderer, Swordsman, Archer, Umbrella] {
            if school != Embroiderer && std::env::var_os("SWORDMAN_SILK_ONLY").is_some() {
                continue;
            }
            patrol_at(school, 30, region);
        }
    }
}

mod comparison;

#[test]
#[ignore = "四章十七野各用绣娘打出第一次真实击杀并结算经验"]
fn embroiderer_first_kill_in_each_field() {
    for region in Region::ALL {
        let (mut profile, anchor, _) = super::auto_long::setup(region, 10);
        profile.school = crate::character::School::Embroiderer;
        profile.progress.school = profile.school;
        profile.weapon = profile.school.starter(WeaponId(1));
        profile.life = profile.progress.stats().max_life;
        let mut run = Hunt::from_profile(&format!("silk-first-{region:?}"), profile, anchor);
        let mut flying = false;
        for _ in 0..MINUTE {
            run.step();
            flying |= run
                .get::<Hero>()
                .combat
                .silk
                .as_ref()
                .is_some_and(|s| s.action.is_some_and(|a| a.slot == 0));
            if run.pilot().stats.kills > 0 {
                break;
            }
        }
        let stats = run.pilot().stats;
        eprintln!(
            "{region:?} steps={} kills={} xp={}",
            stats.ticks, stats.kills, stats.xp
        );
        assert!(flying && stats.kills > 0 && stats.xp > 0, "{region:?}");
        assert_eq!(run.scene(), Scene::Field(region));
    }
}
