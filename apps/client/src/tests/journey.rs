//! One continuous pure-hunt run. No quest turn-ins, shopping or synthetic rewards.
use super::*;
use crate::{
    character::{Character, CharacterId, LocalPlayer, WeaponId},
    input::{Actions, InputQueue, PlayerCommand, SlotInput, Travel},
    inventory::{Bag, EnemyRank, Item, MEDICINE_TICKS},
    progression::Progress,
    quests::Quests,
    scene::{Region, Scene},
    town::Visit,
};
use std::{collections::HashSet, time::Instant};

const ACTOR: CharacterId = CharacterId(1);
const MINUTE: u64 = 60 * 60;

// Start with the same local waypoints as the Lv.15 endurance control.
const SOUTH: &[(f32, f32)] = &[
    (-6., 24.),
    (-17., 38.),
    (-20., 50.),
    (-9., 62.),
    (-20., 50.),
    (-38., 46.),
    (-61., 48.),
    (-73., 56.),
    (-78., 61.),
    (-68., 72.),
    (-57., 84.),
    (-52., 81.),
    (-57., 84.),
    (-68., 72.),
    (-73., 56.),
    (-61., 48.),
    (-38., 46.),
    (-20., 50.),
    (-9., 62.),
    (0., 74.),
    (15., 90.),
    (7., 104.),
    (15., 90.),
    (29., 83.),
    (39., 73.),
    (47., 88.),
    (38., 104.),
    (53., 104.),
    (65., 128.),
    (77., 134.),
    (53., 118.),
];

fn destination(level: u16) -> Region {
    match level {
        1..=14 => Region::Chama,
        15..=29 => Region::Pine,
        _ => Region::Reed,
    }
}

#[derive(Default, Debug)]
struct Patrol {
    next: usize,
    reverse: bool,
    since: u64,
}

impl Patrol {
    fn waypoint(&mut self, region: Region, level: u16, pos: Vec2, tick: u64) -> Vec2 {
        // Pine and Reed follow each map's road to increasingly dense camps.
        let (start, end) = match (region, level) {
            (Region::Chama, 1..=3) => (2, 4),
            (Region::Chama, 4..=6) => (2, 17),
            (Region::Chama, 7..=9) => (2, 26),
            (Region::Chama, _) => (2, SOUTH.len() - 1),
            (Region::Pine, 15..=19) => regions::camp_span(region, 12..=20),
            (Region::Pine, 20..=24) => regions::camp_span(region, 17..=24),
            (Region::Pine, _) => regions::camp_span(region, 22..=28),
            (Region::Reed, _) => regions::camp_span(region, 29..=35),
            _ => unreachable!(),
        };
        let point = |i: usize| match region {
            Region::Chama => Vec2::from(SOUTH[i]),
            _ => crate::terrain::routes(region)[0].0[i],
        };
        if pos.distance(point(self.next)) < 2. || tick - self.since >= 16 * 60 {
            self.since = tick;
            if self.next >= end {
                self.reverse = true;
            } else if self.next <= start {
                self.reverse = false;
            }
            if self.reverse {
                self.next -= 1;
            } else {
                self.next += 1;
            }
        }
        point(self.next)
    }

    fn actions(&mut self, app: &App, level: u16, tick: u64) -> Actions {
        let h = hero(app);
        let goal = destination(level);
        let mut input = Actions::default();
        if h.combat.life <= 0 {
            input.travel = Some(Travel::Interact);
            return input;
        }
        let Scene::Field(region) = visit(app).scene else {
            assert!(visit(app).in_town());
            *self = Self {
                since: tick,
                ..default()
            };
            let pos = Visit::local(h);
            let gate = goal.gate();
            // Follow the inn street, then skirt the fountain to the east or west.
            let d = if goal != Region::Chama && pos.y > 6. {
                Vec2::NEG_Y
            } else if goal != Region::Chama && pos.x.abs() < 7. {
                Vec2::X * gate.x.signum()
            } else if goal != Region::Chama && pos.y > 0.15 {
                Vec2::NEG_Y
            } else {
                gate - pos
            };
            if gate.distance(pos) < 3. {
                input.travel = Some(Travel::Interact);
            } else {
                input.direction = d.normalize_or_zero().round();
            }
            return input;
        };
        let feet = h.feet(1.);
        let pos = (feet - region.origin()).xz();
        let target = mobs(app)
            .iter()
            .filter(|m| m.hp > 0)
            .map(|m| (m.pos - feet).xz())
            .filter(|d| d.length_squared() < 6.5 * 6.5 && region.clear_line(pos, pos + *d))
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        if let Some(d) = target {
            self.since = tick;
            let ready = h.combat.cooldown[1] == 0 && h.combat.swing.is_none();
            if ready && d.length() < 3.1 {
                if h.grounded {
                    input.jump = true;
                } else {
                    input.slots[1] = SlotInput {
                        pressed: true,
                        held: true,
                    };
                }
            } else if d.length() < 2.2 {
                input.slots[0].held = true;
            }
            input.direction = d.normalize_or_zero().round();
        } else if region != goal {
            if h.recall.ticks == 0 {
                input.travel = Some(Travel::ReturnToInn);
            }
        } else {
            let waypoint = self.waypoint(region, level, pos, tick);
            input.direction = (waypoint - pos).normalize_or_zero().round();
            input.jump = h.grounded && tick - self.since > 120 && tick.is_multiple_of(60);
        }
        input
    }
}

fn setup() -> App {
    let mut app = simulation();
    app.edit_schedule(FixedUpdate, |schedule| {
        schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
    app.add_systems(
        Startup,
        (town::simulation_colliders, crate::terrain::colliders),
    );
    app.world_mut().spawn((
        LocalPlayer,
        Character::swordsman(ACTOR, "隼", WeaponId(1)),
        Hero::in_town(town::SPAWN),
        Visit::start(),
        Bag {
            auto: 50,
            ..default()
        },
    ));
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    app
}

// All Avian colliders here are static. After startup, run the production
// command, sweep, combat and settlement systems without the other schedules.
fn step(app: &mut App, tick: u64, actions: Actions, full_frame: bool) {
    app.world_mut()
        .resource_mut::<InputQueue>()
        .submit(PlayerCommand {
            actor: ACTOR,
            sequence: tick,
            actions,
        });
    if full_frame {
        app.update();
    } else {
        let mut clock = app.world_mut().resource_mut::<Time<Fixed>>();
        let dt = clock.timestep();
        clock.advance_by(dt);
        app.world_mut().run_schedule(FixedUpdate);
    }
}

fn invest(progress: &mut Progress) {
    // One point of recovery for early sustain, then attack, shockwave and pace.
    for (index, cap) in [(6, 1), (0, 20), (6, 5), (14, 20), (8, 20)] {
        while progress.points() > 0 && progress.qigong[index] < cap {
            progress.train(index).unwrap();
        }
    }
    assert_eq!(progress.points(), 0);
}

#[derive(Clone, Copy, Default)]
struct Totals {
    ticks: u64,
    xp: u64,
    kills: usize,
    elites: usize,
    deaths: u32,
    returns: u32,
    used: u32,
    gold: u64,
    sand: u32,
    medicine: i64,
}
impl Totals {
    fn report(&mut self, start: Self, bag: &Bag, p: &Progress, region: Region, scope: &str) {
        self.gold = bag.gold;
        self.sand = bag.count(Item::Sand);
        self.medicine = Item::MEDICINES
            .iter()
            .map(|&i| i64::from(bag.count(i)))
            .sum();
        let seconds = (self.ticks - start.ticks) as f64 / 60.;
        let xp = self.xp - start.xp;
        println!(
            "journey {scope} region={region:?} level={} tick={} seconds={seconds:.2} xp={xp} xp_h={:.1} kills={} elites={} deaths={} returns={} gold_net={} sand_net={} medicine_net={} medicine_used={} total_xp={} total_seconds={:.2} qigong={:?}",
            p.level,
            self.ticks,
            xp as f64 * 3600. / seconds,
            self.kills - start.kills,
            self.elites - start.elites,
            self.deaths - start.deaths,
            self.returns - start.returns,
            self.gold - start.gold,
            self.sand - start.sand,
            self.medicine - start.medicine,
            self.used - start.used,
            self.xp,
            self.ticks as f64 / 60.,
            p.qigong,
        );
    }
}

#[test]
fn fixed_journey_matches_full_updates_through_first_loot() {
    let mut app = setup();
    let mut reference = setup();
    let mut patrol = Patrol::default();
    let (a, b) = (local_entity(&app), local_entity(&reference));
    for tick in 1..=1_800 {
        let level = app.world().get::<Progress>(a).unwrap().level;
        let input = patrol.actions(&app, level, tick);
        step(&mut app, tick, input, false);
        step(&mut reference, tick, input, true);
        assert_eq!(visit(&app).scene, visit(&reference).scene);
        assert_eq!(feet(&app), feet(&reference));
        assert_eq!(hero(&app).combat.life, hero(&reference).combat.life);
        assert_eq!(
            app.world().get::<Progress>(a),
            reference.world().get::<Progress>(b)
        );
        assert_eq!(app.world().get::<Bag>(a), reference.world().get::<Bag>(b));
    }
    assert!(app.world().get::<Bag>(a).unwrap().gold > 0);
    assert!(app.world().get::<Progress>(a).unwrap().level > 1);
}

#[test]
#[ignore = "Continuous pure hunting to Lv.50 with real field combat, drops and travel"]
fn pure_hunt_to_level_50() {
    drop(fresh());
}
pub(super) fn fresh() -> (App, u32) {
    let mut app = setup();
    let player = local_entity(&app);
    let mut patrol = Patrol::default();
    let mut totals = Totals::default();
    let mut region_start = totals;
    let mut milestone = totals;
    let mut region = Region::Chama;
    let mut killed = HashSet::new();
    let mut rolls = Bag::default();
    let mut last_kill = 0;
    let started = app.world().resource::<Time<Fixed>>().elapsed();
    let wall = Instant::now();
    loop {
        let p = app.world().get::<Progress>(player).unwrap();
        let (level, xp, needed) = (p.level, p.xp, p.needed());
        let alive = hero(&app).combat.life > 0;
        let was_field = matches!(visit(&app).scene, Scene::Field(_));
        totals.ticks += 1;
        let tick = totals.ticks;
        let actions = patrol.actions(&app, level, tick);
        step(&mut app, tick, actions, false);
        if app.world().get::<Progress>(player).unwrap().level != level {
            invest(&mut app.world_mut().get_mut::<Progress>(player).unwrap());
        }
        let p = app.world().get::<Progress>(player).unwrap();
        let b = app.world().get::<Bag>(player).unwrap();
        let h = hero(&app);
        let scene = visit(&app).scene;
        totals.used += u32::from(b.medicine_cd == MEDICINE_TICKS);
        totals.deaths += u32::from(alive && h.combat.life == 0);
        if let Scene::Field(r) = scene {
            region = r;
        } else if was_field {
            totals.returns += 1;
            // Count the last kills and the interrupted or successful recall
            // in their real field. The town walk belongs to the next leg.
            if destination(level) != region {
                totals.report(region_start, b, p, region, "area");
                region_start = totals;
            }
        }
        if p.level != level || xp != p.xp {
            last_kill = tick;
            let before = totals.kills;
            for m in mobs(&app).iter().filter(|m| m.hp == 0 && m.fallen == 20) {
                if killed.insert(m.id()) {
                    totals.kills += 1;
                    totals.elites += usize::from(m.kind.rank() == EnemyRank::Elite);
                    if crate::balance::field_rewards_allowed(level, m.level) {
                        rolls.field_loot(m.kind.rank(), m.level);
                    }
                }
            }
            assert!(totals.kills > before);
            assert_eq!((rolls.rng, rolls.pity), (b.rng, b.pity));
            totals.xp += if p.level == level {
                p.xp - xp
            } else {
                needed - xp + p.xp
            };
        }
        let pos = match scene {
            Scene::Field(r) => (h.feet(1.) - r.origin()).xz(),
            _ => Visit::local(h),
        };
        assert!(
            tick - last_kill < MINUTE * 2 && tick < MINUTE * 24 * 60,
            "journey stalled at tick={tick} level={level} scene={scene:?} pos={pos:?} life={} patrol={patrol:?} last_kill={last_kill} actions={actions:?}",
            h.combat.life
        );
        if p.level != level || tick.is_multiple_of(10 * MINUTE) {
            println!(
                "journey tick={tick} scene={scene:?} level={} xp={} kills={} deaths={} life={} pos={pos:?} time={:.1}s",
                p.level,
                totals.xp,
                totals.kills,
                totals.deaths,
                h.combat.life,
                wall.elapsed().as_secs_f64()
            );
        }
        if p.level != level {
            assert_eq!(p.level, level + 1);
            if p.level.is_multiple_of(5) {
                totals.report(milestone, b, p, region, "milestone");
                milestone = totals;
                p.validate().unwrap();
                b.validate().unwrap();
                assert_eq!(region, destination(level));
            }
            if p.level == 50 {
                totals.report(region_start, b, p, region, "area");
                totals.report(Totals::default(), b, p, region, "total");
                let cost: u64 = (1..50)
                    .map(|level| Progress { level, ..default() }.needed())
                    .sum();
                assert_eq!(totals.xp, cost + p.xp);
                break;
            }
        }
    }
    let clock = app.world().resource::<Time<Fixed>>();
    assert_eq!(
        clock.elapsed() - started,
        clock.timestep() * totals.ticks as u32
    );
    assert!(!app.world().get::<Quests>(player).unwrap().north_open());
    assert!(totals.returns >= 2);
    (app, totals.ticks as u32)
}
