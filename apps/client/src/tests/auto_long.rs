//! Wall time is measured separately from the 60 Hz simulation. The player
//! starts at the named camp with a saved loadout. After the one toggle, only
//! the production pilot may issue commands, travel or transact. A stop is an
//! observation, never a cue to respawn, move the anchor or top up the bag.
//! The separate control uses scripted ordinary commands from the same save
//! fixture in the Sun ruins. It never enables or drives the production pilot.
use super::*;
use crate::{
    auto::{Halt, Pilot},
    character::{Character, CharacterId, InnId, LocalPlayer, WeaponId},
    enemy::MobId,
    input::{Actions, InputQueue, PlayerCommand, SlotInput},
    inventory::{Bag, Item, MEDICINE_TICKS, Product, Stack},
    progression::{MAX_RANK, Progress},
    quests::{Npc, Quest, Quests, Stage},
    save::{Profile, Session},
    scene::{Region, Scene},
    terrain,
    town::Visit,
    wild::Kind,
};
use std::{collections::HashSet, time::Instant};

const WINDOW: u32 = 30 * 60 * 60;
const HOUR: u32 = 2 * WINDOW;
const WALLET: u64 = 5_000;
const LIMIT: u32 = 10;
const RADIUS: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Auto,
    Control,
}

// Same starting camp, gear, levels, medicine, pocket money and patrol radius
// as the half-hour Sun run. Only the source of the actions changes here.
fn control(app: &App, anchor: Vec2) -> Actions {
    let r = Region::Sun;
    let h = hero(app);
    let local = (feet(app) - r.origin()).xz();
    let level = app
        .world()
        .get::<Progress>(local_entity(app))
        .unwrap()
        .level;
    let target = mobs(app)
        .iter()
        .filter(|m| m.hp > 0 && !m.elite() && crate::balance::field_rewards_allowed(level, m.level))
        .map(|m| (m.pos - r.origin()).xz())
        .filter(|&point| {
            point.distance_squared(anchor) <= f32::from(RADIUS).powi(2)
                && r.clear_line(local, point)
        })
        .map(|point| point - local)
        .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    let Some(d) = target else {
        let delta = anchor - local;
        return Actions {
            direction: if delta.length_squared() > 1. {
                delta.normalize().round()
            } else {
                Vec2::ZERO
            },
            ..default()
        };
    };
    let mut act = Actions {
        direction: d.normalize_or_zero().round(),
        ..default()
    };
    if d.length_squared() < 3.1 * 3.1 && h.combat.cooldown[1] == 0 && h.combat.swing.is_none() {
        if h.grounded {
            act.jump = true;
        } else {
            act.slots[1] = SlotInput {
                pressed: true,
                held: true,
            };
        }
    } else if d.length_squared() < 2.2 * 2.2 {
        act.slots[0].held = true;
    }
    act
}

// Scenario setup only. Open the existing story gate without transferring the
// rewards to the benchmark's inventory or experience totals.
fn permissions(region: Region, level: u16) -> Quests {
    let mut q = Quests::default();
    if region == Region::Gorge {
        q.kill(Region::Chama, Kind::Iron);
        q.rescue().unwrap();
        q.refresh(level);
        let mut dummy = Progress { level, ..default() };
        for (task, r, kind, npc) in [
            (Quest::Pine, Region::Pine, Kind::Charcoal, Npc::Ink),
            (Quest::Reed, Region::Reed, Kind::Hook, Npc::Boatman),
        ] {
            for _ in 0..task.details().target {
                q.kill(r, kind);
            }
            q.deliver(task, npc, &mut dummy, &mut Bag::default())
                .unwrap();
        }
        assert!(q.north_open());
    }
    q.refresh_at(region.city().home(), level);
    q
}

pub(super) fn setup(r: Region, initial: u32) -> (Profile, Vec2, Product) {
    use Region::*;
    let (level, enhancement, camp) = match r {
        Chama => (7, 2, 7),
        Pine => (20, 10, 20),
        Reed => (23, 14, 23),
        Gorge => (38, 29, 38),
        Canyon => (60, 50, 60),
        Dunes => (75, 66, 74),
        Sun => (90, 82, 90),
        Frost => (107, 90, 108),
        Lake => (117, 92, 117),
        Mine => (128, 95, 128),
        Ridge => (137, 97, 137),
        Palace => (145, 100, 145),
        Skyway => (158, 100, 158),
        Stars => (168, 100, 168),
        Tombs => (178, 100, 178),
        Citadel => (188, 100, 188),
        Empyrean => (195, 100, 195),
    };
    let anchor = if r == Chama {
        vec2(7., 104.)
    } else {
        terrain::camps(r)
            .unwrap()
            .iter()
            .find(|c| c.level == camp)
            .unwrap()
            .center
    };
    assert!(r.spawnable(anchor));
    let mut p = Progress {
        level,
        enhancement,
        ..default()
    };
    for (i, cap) in [
        (6, 8),
        (0, MAX_RANK),
        (14, MAX_RANK),
        (8, MAX_RANK),
        (13, MAX_RANK),
        (12, MAX_RANK),
        (5, MAX_RANK),
        (4, MAX_RANK),
        (1, MAX_RANK),
        (2, MAX_RANK),
        (3, MAX_RANK),
        (7, MAX_RANK),
        (9, MAX_RANK),
        (10, MAX_RANK),
    ] {
        while p.points() > 0 && p.qigong[i] < cap {
            p.train(i).unwrap();
        }
    }
    assert_eq!(p.points(), 0);
    let quick = crate::balance::medicine(level);
    let product = Product::ALL
        .into_iter()
        .find(|p| p.contents() == [(quick, 1)])
        .unwrap();
    let mut bag = Bag {
        gold: WALLET,
        quick,
        auto: 50,
        ..default()
    };
    if initial > 0 {
        bag.grant(0, &[Stack::new(quick, initial)]).unwrap();
    }
    let profile = Profile {
        name: "听澜".into(),
        life: p.stats().max_life,
        progress: p,
        bag,
        region: Some(r),
        city: r.city().home(),
        safe: r.gate().to_array(),
        inn: InnId::RAIN,
        quests: permissions(r, level),
        ..default()
    };
    (profile, anchor, product)
}

#[derive(Default)]
struct Audit {
    credited: HashSet<MobId>,
    xp: u64,
    elite: u64,
    doses: u64,
    city_ticks: u32,
    last_kill: u32,
    longest_gap: u32,
}

impl Audit {
    fn step(&mut self, app: &App, player: Entity, r: Region, tick: u32) {
        let world = app.world();
        let scene = world.get::<Visit>(player).unwrap().scene;
        assert!(
            scene == Scene::Field(r) || scene == r.city(),
            "left the original region: {scene:?}"
        );
        let b = world.get::<Bag>(player).unwrap();
        self.doses += u64::from(b.medicine_cd == MEDICINE_TICKS);
        self.city_ticks += u32::from(scene == r.city());
        for m in world
            .resource::<Arenas>()
            .get(scene)
            .mobs
            .iter()
            .filter(|m| m.hp == 0 && m.fallen == 20)
        {
            if self.credited.insert(m.id()) {
                self.xp += m.kind.rank().experience(m.level);
                self.elite += u64::from(m.elite());
                self.longest_gap = self.longest_gap.max(tick - self.last_kill);
                self.last_kill = tick;
            }
        }
    }

    fn report(
        &self,
        app: &App,
        start: &Profile,
        product: Product,
        tick: u32,
        wall: f32,
        mode: Mode,
    ) {
        let w = app.world();
        let player = local_entity(app);
        let h = hero(app);
        let pilot = w.get::<Pilot>(player).unwrap();
        let stats = &pilot.stats;
        let p = w.get::<Progress>(player).unwrap();
        let b = w.get::<Bag>(player).unwrap();
        let q = w.get::<Quests>(player).unwrap();
        let v = visit(app);
        let position = (feet(app) - v.scene.origin()).xz();
        let halted = w.resource::<Halt>().0;
        let active = pilot.enabled();
        let used = self.doses;
        let xp = (start.progress.level..p.level)
            .map(|level| Progress { level, ..default() }.needed())
            .sum::<u64>()
            + p.xp;
        let bought = stats.spent / product.price();
        let medicines = Item::MEDICINES
            .into_iter()
            .map(|i| u64::from(b.count(i)))
            .sum::<u64>();
        let net = i128::from(b.gold) - i128::from(start.bag.gold);
        let elapsed = f64::from(tick) / 60.;
        let gap = self.longest_gap.max(tick - self.last_kill);
        let rate = xp as f64 * 3600. / elapsed;
        let saved = w.resource::<Session>();
        println!(
            "auto mode={mode:?} map={:?} weapon={} start={} level={} ticks={tick} seconds={elapsed:.2} wall={wall:.2} pilot_ticks={} city_ticks={} kills={} elite={} xp={xp} xp_h={rate:.1} gold={} gross={} net={net} spent={} sand={} medicine={medicines} bought={bought} used={used} trips={} hp={} deaths={} gap={gap} revision={} scene={:?} pos={position:?} active={active} halt={halted} status={}",
            start.region.unwrap(),
            start.progress.enhancement,
            start.progress.level,
            p.level,
            stats.ticks,
            self.city_ticks,
            self.credited.len(),
            self.elite,
            b.gold,
            b.gold + stats.spent - start.bag.gold,
            stats.spent,
            b.count(Item::Sand),
            stats.trips,
            h.combat.life,
            u8::from(h.combat.life == 0),
            saved.revision(),
            v.scene,
            pilot.status()
        );
        assert_eq!(self.xp, xp);
        if mode == Mode::Control {
            assert!(!active && !halted);
            assert_eq!(
                (
                    stats.ticks,
                    stats.kills,
                    stats.xp,
                    stats.gold,
                    stats.sand,
                    stats.doses,
                    stats.trips
                ),
                (0, 0, 0, 0, 0, 0, 0)
            );
        } else {
            assert!(u64::from(tick).abs_diff(stats.ticks) <= 1);
            assert_eq!(
                (stats.kills, stats.xp),
                (self.credited.len() as u64, self.xp)
            );
            assert_eq!(stats.xp, xp);
            assert_eq!(b.gold + stats.spent, start.bag.gold + stats.gold);
            assert_eq!(stats.sand, u64::from(b.count(Item::Sand)));
            assert_eq!(stats.doses, used);
        }
        assert_eq!(stats.spent, bought * product.price());
        assert!(bought <= stats.trips * u64::from(LIMIT));
        assert!(medicines + used >= bought + u64::from(start.bag.count(start.bag.quick)));
        assert_eq!(b.quick, start.bag.quick);
        assert_eq!(p.enhancement, start.progress.enhancement);
        assert_eq!(p.qigong, start.progress.qigong);
        assert_eq!(w.get::<Character>(player).unwrap().inn, start.inn);
        for task in Quest::at(start.city) {
            assert_eq!(
                q.stage(task, p.level) == Stage::Done,
                start.quests.stage(task, start.progress.level) == Stage::Done
            );
        }
        b.validate().unwrap();
        q.validate().unwrap();
        p.validate().unwrap();
    }
}

fn run(r: Region, goal: u32, initial: u32, mode: Mode) {
    run_from(r, goal, initial, mode, setup(r, initial))
}
fn run_from(r: Region, goal: u32, initial: u32, mode: Mode, startup: (Profile, Vec2, Product)) {
    let (profile, anchor, product) = startup;
    let folder = std::env::temp_dir().join(format!(
        "swordman-auto-{mode:?}-{r:?}-{anchor:?}-{goal}-{}-{}",
        profile.progress.level,
        std::process::id()
    ));
    std::fs::create_dir(&folder).unwrap();
    let mut session = Session::open(folder.clone());
    session.enter(&profile.name).unwrap();
    session.write(profile.clone()).unwrap();
    session.reload();
    assert_eq!(session.snapshot(), profile);
    let revision = session.revision();
    let mut app = simulation();
    app.edit_schedule(FixedUpdate, |s| {
        s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
    app.add_systems(Startup, (town::simulation_colliders, terrain::colliders))
        .insert_resource(session);
    let mut h = Hero::field(r, anchor);
    h.combat.life = profile.life;
    let player = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Character::swordsman(CharacterId(1), &profile.name, WeaponId(1)),
            Visit {
                scene: Scene::Field(r),
                ..default()
            },
            h,
            profile.progress.clone(),
            profile.quests.clone(),
            profile.bag.clone(),
        ))
        .id();
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    let start = app.world().resource::<Time<Fixed>>().elapsed();
    let mut pilot = app.world_mut().get_mut::<Pilot>(player).unwrap();
    pilot.limit = LIMIT;
    pilot.radius = RADIUS;
    if mode == Mode::Auto {
        pilot.toggle();
    }
    let timer = Instant::now();
    let mut audit = Audit::default();
    println!(
        "auto-start {mode:?} {r:?} goal={goal} anchor={anchor:?} lv={} weapon={} qigong={:?} radius={RADIUS} limit={LIMIT} quick={product:?} initial={initial} gold={WALLET}",
        profile.progress.level, profile.progress.enhancement, profile.progress.qigong
    );
    for tick in 1..=goal {
        if mode == Mode::Control {
            let actions = control(&app, anchor);
            app.world_mut()
                .resource_mut::<InputQueue>()
                .submit(PlayerCommand {
                    actor: profile.id,
                    sequence: tick.into(),
                    actions,
                });
        }
        // All field and town geometry is static. Reuse warmed Avian queries.
        let mut clock = app.world_mut().resource_mut::<Time<Fixed>>();
        let dt = clock.timestep();
        clock.advance_by(dt);
        app.world_mut().run_schedule(FixedUpdate);
        audit.step(&app, player, r, tick);
        let w = app.world();
        let pilot = w.get::<Pilot>(player).unwrap();
        let dead = w.get::<Hero>(player).unwrap().combat.life == 0;
        let stopped = mode == Mode::Auto && !pilot.enabled() || w.resource::<Halt>().0 || dead;
        if stopped || tick.is_multiple_of(WINDOW) || tick == goal {
            audit.report(
                &app,
                &profile,
                product,
                tick,
                timer.elapsed().as_secs_f32(),
                mode,
            );
            assert_eq!(w.resource::<Time<Fixed>>().elapsed() - start, dt * tick);
        }
        if stopped || tick == goal {
            if dead {
                assert!(!pilot.enabled(), "death must not trigger resurrection");
            }
            assert!(
                !stopped,
                "reference patrol stopped after {tick} ticks: {}",
                pilot.status()
            );
            if !stopped {
                assert!(!audit.credited.is_empty(), "no kills");
                if initial == 0 {
                    assert!(
                        pilot.stats.spent > 0 && pilot.stats.trips > 0,
                        "empty bag never replenished"
                    );
                }
            }
            let disk = Session::open(folder.clone());
            assert_eq!(disk.error, None);
            assert_eq!(disk.snapshot().inn, profile.inn);
            assert_eq!(disk.revision(), w.resource::<Session>().revision());
            assert!(disk.revision() >= revision + pilot.stats.trips);
            println!(
                "auto-end {mode:?} {r:?} weapon={} requested={goal} actual={tick} reason={}",
                profile.progress.enhancement,
                if dead {
                    "败北"
                } else if stopped {
                    pilot.status()
                } else {
                    "已到采样时长"
                }
            );
            break;
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
#[ignore = "One 30-minute pilot sample per region and a separate ordinary-input Sun control"]
fn half_hour_per_region() {
    for r in Region::ALL {
        run(r, WINDOW, 10, Mode::Auto);
    }
    run(Region::Sun, WINDOW, 10, Mode::Control);
}

#[test]
#[ignore = "Paired 30-minute Beiming patrols at +50 and each camp's reference enhancement"]
fn beiming_enhancement_patrols() {
    for r in Scene::Beiming.gates() {
        let (reference, anchor, product) = setup(r, 10);
        let mut low = reference.clone();
        assert!(reference.progress.enhancement > 50);
        low.progress.enhancement = 50;
        low.life = low.progress.stats().max_life;
        for profile in [low, reference] {
            run_from(r, WINDOW, 10, Mode::Auto, (profile, anchor, product));
        }
    }
}

#[test]
#[ignore = "Eight hours in the sun ruins with an empty medicine bag and a Qingmo inn binding"]
fn eight_hours() {
    run(Region::Sun, 8 * HOUR, 0, Mode::Auto);
}

#[test]
#[ignore = "Lv.100 at the last ordinary camp of the available chapter"]
fn chapter_ceiling() {
    let (mut profile, _, product) = setup(Region::Sun, 10);
    profile.progress.level = 100;
    profile.life = profile.progress.stats().max_life;
    let anchor = terrain::camps(Region::Sun)
        .unwrap()
        .iter()
        .find(|c| c.level == 96)
        .unwrap()
        .center;
    run_from(
        Region::Sun,
        WINDOW,
        10,
        Mode::Auto,
        (profile, anchor, product),
    );
}

#[test]
#[ignore = "Eight hours in the far Lv.150 palace ring, empty bag and Qingmo binding"]
fn palace_eight_hours() {
    let (mut profile, _, product) = setup(Region::Palace, 0);
    let anchor = terrain::camps(Region::Palace)
        .unwrap()
        .iter()
        .filter(|camp| camp.level == 150 && camp.count > 1)
        .max_by(|a, b| a.center.y.total_cmp(&b.center.y))
        .expect("missing Lv.150 ordinary camp")
        .center;
    profile.progress.level = 150;
    while profile.progress.points() > 0 {
        profile.progress.train(2).unwrap();
    }
    profile.life = profile.progress.stats().max_life;
    run_from(
        Region::Palace,
        8 * HOUR,
        0,
        Mode::Auto,
        (profile, anchor, product),
    );
}

// Matched P6 controls. Only change the start position, never teleport a live
// pilot. Separate tests let a stopped patrol fail without masking other sites.
fn sample_anchor(r: Region, pos: Option<Vec2>) {
    let (profile, original, product) = setup(r, 10);
    let anchor = pos.unwrap_or(original);
    assert!(r.spawnable(anchor), "{r:?} {anchor}");
    let arena = crate::enemy::Arena::wild(r);
    let homes = arena
        .mobs
        .iter()
        .filter(|m| {
            !m.protected_pack()
                && m.home.is_some_and(|h| {
                    h.destination().distance(r.origin().xz() + anchor) <= f32::from(RADIUS)
                })
        })
        .count();
    println!("patrol {r:?} anchor={anchor:?} unguarded_homes={homes}");
    assert!(homes > 0);
    run_from(r, WINDOW, 10, Mode::Auto, (profile, anchor, product));
}

#[test]
#[ignore = "P6 original anchor, 108000 fixed ticks"]
fn patrol_chama_original() {
    sample_anchor(Region::Chama, None);
}
#[test]
#[ignore = "P6 matched single camp, 108000 fixed ticks"]
fn patrol_chama_west() {
    sample_anchor(Region::Chama, Some(vec2(-20., 95.)));
}
#[test]
#[ignore = "P6 matched road junction, 108000 fixed ticks"]
fn patrol_chama_junction() {
    sample_anchor(Region::Chama, Some(vec2(9., 93.)));
}
#[test]
#[ignore = "P6 original anchor, 108000 fixed ticks"]
fn patrol_gorge_original() {
    sample_anchor(Region::Gorge, None);
}
#[test]
#[ignore = "P6 matched western ledge, 108000 fixed ticks"]
fn patrol_gorge_west() {
    sample_anchor(Region::Gorge, Some(vec2(-31., 134.)));
}
#[test]
#[ignore = "P6 matched quarry junction, 108000 fixed ticks"]
fn patrol_gorge_quarry() {
    sample_anchor(Region::Gorge, Some(vec2(-24., 141.)));
}

#[test]
#[ignore = "Five half-hour patrols at the fourth chapter's ordinary camps"]
fn tianque_patrols() {
    for r in Scene::Tianque.gates() {
        run(r, WINDOW, 10, Mode::Auto);
    }
}
