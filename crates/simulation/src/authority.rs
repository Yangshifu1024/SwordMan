//! Server-only entry into the original Bevy schedules. No window, renderer,
//! player profile store or keyboard. The authenticated host owns the clock.
use crate::{
    character::{Character, CharacterId},
    input::InputQueue,
    inventory::Bag,
    loot::Journal,
    movement::Hero,
    multiplayer::{Operation, Teammate},
    progression::Progress,
    quests::Quests,
    save::Profile,
    scene::{Arenas, Scene},
    services::{self, Customer},
    town::Visit,
};
use bevy::{prelude::*, time::TimeUpdateStrategy};
use protocol::{
    Binding,
    world::{Change, Command as Event, Save, Update as Report},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, time::Duration};

// The collision solver can alternate between tiny offsets on flat ground.
// Keep full precision in the simulation and quantize only durable positions.
fn metres(value: f32) -> f32 {
    (value * 1000.).round() as i32 as f32 / 1000.
}
type PartyPositions = std::collections::HashMap<u64, Teammate>;

fn teammate(id: u64, line: u16, entity: EntityRef<'_>) -> Teammate {
    let h = entity.get::<Hero>().unwrap();
    let v = entity.get::<Visit>().unwrap();
    let p = entity.get::<Progress>().unwrap();
    Teammate {
        id,
        line,
        scene: v.scene,
        pos: ((v.position(h) * 4.).round() * 0.25).to_array(),
        level: p.level,
        life: h.combat.life,
        max_life: p.stats().max_life,
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    last_raid: u64,
    profile: Profile,
    scene: Scene,
    point: Vec2,
    #[serde(default)]
    peace: u16,
    #[serde(default)]
    line: u16,
    life: i32,
    cooldown: [u8; 3],
    #[serde(default)]
    height: Option<f32>,
    #[serde(default)]
    drops: Vec<crate::loot::Drop>,
}
impl Record {
    fn decode(data: &str) -> serde_json::Result<Self> {
        let mut record: serde_json::Value = serde_json::from_str(data)?;
        if let Some(profile) = record.get_mut("profile") {
            crate::inventory::migrate_bag(profile);
        }
        if let Some(drops) = record.get_mut("drops").and_then(|v| v.as_array_mut()) {
            drops.retain(|drop| drop["stack"]["item"] != "RareGear");
        }
        let mut record: Self = serde_json::from_value(record)?;
        let profile = &mut record.profile;
        profile.quests.migrate_cargo(&mut profile.bag);
        if !profile.quests.needs_cargo() {
            record
                .drops
                .retain(|d| d.stack.item != crate::inventory::Item::Quest);
        }
        Ok(record)
    }
}

mod challenges;
mod district;
#[cfg(headless)]
pub mod operator;
mod rewards;
struct Player {
    // 仅复用上次归一化记录的序列化结果。它不是已提交基线，也不参与判断提交成功。
    durable_cache: Option<Box<(Record, std::sync::Arc<str>)>>,
    last_raid: u64,
    ledger: crate::endgame::Ledger,
    social: crate::multiplayer::Community,
    entity: Entity,
    binding: Binding,
    /// Server tick at which the latest accepted Intent arrived.
    accepted_at: u64,
    last: u64,
    /// 已写入上一张快照的确认序号，覆盖普通输入、托管心跳与社交操作。
    sent_ack: u32,
    /// Tick of the last snapshot.
    sent: u64,
    safe: Vec2,
    travel: crate::waypoints::Travel,
}
use crate::simulation::Costs;
// App and its plugin registry are bound to the constructing thread. After
// startup the headless app has a single Main schedule, no sub-apps or render
// resources. Keep only the Send + Sync World and follow SubApp::update.
struct LineWorld(World);
impl LineWorld {
    fn world(&self) -> &World {
        &self.0
    }
    fn world_mut(&mut self) -> &mut World {
        &mut self.0
    }
    fn update(&mut self) {
        self.0.run_schedule(bevy::app::Main);
        self.0.clear_trackers();
    }
}
// 仅用于序列化与 durable 比较，字段顺序与 serde 属性必须与 Bag、Profile、Record 严格一致。
#[derive(Serialize)]
struct BagRef<'a> {
    gold: u64,
    slots: &'a [crate::inventory::Stack],
    filter: &'a crate::inventory::Filter,
    locked: &'a std::collections::BTreeSet<crate::inventory::Item>,
    unlocked: &'a std::collections::BTreeSet<crate::inventory::Product>,
    quick: crate::inventory::Item,
    auto: u8,
    medicine_cd: u16,
    pity: u16,
    rng: u64,
}
#[derive(Serialize)]
struct ProfileRef<'a> {
    #[serde(skip_serializing_if = "crate::endgame::Ledger::empty")]
    endgame: &'a crate::endgame::Ledger,
    discovery: &'a crate::waypoints::Discovery,
    #[serde(skip_serializing_if = "crate::scene::LeaderWaits::is_empty")]
    leader_waits: &'a crate::scene::LeaderWaits,
    auto: &'a crate::auto::History,
    id: CharacterId,
    name: &'a str,
    school: crate::character::School,
    weapon: crate::character::Weapon,
    inn: crate::character::InnId,
    progress: &'a Progress,
    life: i32,
    bag: BagRef<'a>,
    quests: &'a Quests,
    region: Option<crate::scene::Region>,
    city: crate::scene::City,
    safe: [f32; 2],
}
#[cfg(test)]
#[derive(Serialize)]
struct RecordRef<'a> {
    last_raid: u64,
    profile: ProfileRef<'a>,
    scene: Scene,
    point: Vec2,
    peace: u16,
    line: u16,
    life: i32,
    cooldown: [u8; 3],
    height: Option<f32>,
    drops: &'a [crate::loot::Drop],
}
#[derive(Serialize)]
struct RecordTailRef<'a> {
    scene: Scene,
    point: Vec2,
    peace: u16,
    line: u16,
    life: i32,
    cooldown: [u8; 3],
    height: Option<f32>,
    drops: &'a [crate::loot::Drop],
}
fn build_record_json(
    last_raid: u64,
    client_profile_json: &[u8],
    rng: u64,
    tail: &RecordTailRef<'_>,
) -> io::Result<String> {
    use std::io::Write;
    let mut out = Vec::with_capacity(client_profile_json.len() + 256);
    write!(out, r#"{{"last_raid":{last_raid},"profile":"#)?;
    if rng == 0 {
        out.extend_from_slice(client_profile_json);
    } else {
        let pos = client_profile_json
            .windows(8)
            .rposition(|w| w == b"\"rng\":0}")
            .ok_or_else(|| io::Error::other("missing rng marker in serialized profile"))?;
        out.extend_from_slice(&client_profile_json[..pos + 6]);
        write!(out, "{rng}")?;
        out.extend_from_slice(&client_profile_json[pos + 7..]);
    }
    let tail_start = out.len();
    serde_json::to_writer(&mut out, tail)?;
    debug_assert_eq!(out[tail_start], b'{');
    out[tail_start] = b',';
    String::from_utf8(out).map_err(io::Error::other)
}
#[allow(clippy::too_many_arguments)]
fn same_durable(
    cached: &Record,
    last_raid: u64,
    c: &Character,
    h: &Hero,
    v: &Visit,
    p: &Progress,
    bag: &Bag,
    q: &Quests,
    log: &Journal,
    travel: &crate::waypoints::Travel,
    ledger: &crate::endgame::Ledger,
    line: u16,
) -> bool {
    let region = if let Scene::Field(r) = v.scene {
        Some(r)
    } else {
        None
    };
    let city = if v.in_town() && h.grounded && h.support_y.abs() < 0.15 {
        v.scene.home()
    } else {
        v.home()
    };
    let cp = &cached.profile;
    cached.last_raid == last_raid
        && cached.scene == v.scene
        && cached.point == Vec2::ZERO
        && cached.peace == u16::from(travel.combat != 0)
        && cached.line == line
        && cached.life == i32::from(h.combat.life > 0)
        && cached.cooldown == h.combat.cooldown.map(|n| u8::from(n != 0))
        && cached.height.is_none()
        && cp.endgame == *ledger
        && cp.discovery == travel.discovery
        && cp.leader_waits.is_empty()
        && cp.auto == crate::auto::History::default()
        && cp.id == c.id
        && cp.name == c.name
        && cp.school == c.school
        && cp.weapon == c.weapon
        && cp.inn == c.inn
        && cp.progress == *p
        && cp.life == i32::from(h.combat.life.max(1) > 0)
        && cp.bag.gold == bag.gold
        && cp.bag.slots == bag.slots
        && cp.bag.filter == bag.filter
        && cp.bag.locked == bag.locked
        && cp.bag.unlocked == bag.unlocked
        && cp.bag.quick == bag.quick
        && cp.bag.auto == bag.auto
        && cp.bag.medicine_cd == u16::from(bag.medicine_cd != 0)
        && cp.bag.pity == bag.pity
        && cp.bag.rng == bag.rng
        && cp.quests == *q
        && cp.region == region
        && cp.city == city
        && cp.safe == [0.; 2]
        && cached.drops.len() == log.drops.len()
        && log
            .drops
            .iter()
            .zip(&cached.drops)
            .all(|(live, old)| live.matches_durable(old))
}
type Cell = (Scene, i32, i32);
fn peer_view(hero: &Hero) -> std::borrow::Cow<'_, Hero> {
    if let Some(s) = hero.combat.silk.as_ref() {
        let mut peer = hero.clone();
        peer.combat.silk = s.pose();
        peer.combat.cooldown = [0; 3];
        std::borrow::Cow::Owned(peer)
    } else if let Some(r) = hero.combat.rain.as_ref() {
        let mut peer = hero.clone();
        peer.combat.rain = Some(Box::new(r.pose()));
        peer.combat.cooldown = [0; 3];
        std::borrow::Cow::Owned(peer)
    } else if let Some(b) = hero.combat.bow.as_ref() {
        let mut peer = hero.clone();
        peer.combat.bow = Some(Box::new(b.pose()));
        peer.combat.cooldown = [0; 3];
        std::borrow::Cow::Owned(peer)
    } else {
        std::borrow::Cow::Borrowed(hero)
    }
}

fn cell(h: &Hero) -> (i32, i32) {
    let pos = h.feet(1.);
    ((pos.x / 48.).floor() as i32, (pos.z / 48.).floor() as i32)
}
// 同机压测才记录超过约半步预算的分线阶段，不在常规路径读取环境变量。
fn trace_slow_stages() -> bool {
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACE.get_or_init(|| std::env::var("SWORDMAN_TRACE_ACK").as_deref() == Ok("1"))
}

/// 每个任务只写自己的角色。所有任务都由同一个 scope 直接创建，Bevy 按提交顺序
/// 返回各批结果，保持 BTreeMap 的角色顺序。退出作用域后再清除一次性提示。
fn encode_crowd(
    mut players: Vec<(&u64, &mut Player)>,
    encode: impl Fn(u64, &mut Player) -> io::Result<Report> + Sync,
) -> io::Result<Vec<Report>> {
    use bevy::tasks::{TaskPool, TaskPoolBuilder};
    static POOL: std::sync::OnceLock<TaskPool> = std::sync::OnceLock::new();
    let pool = POOL.get_or_init(|| {
        TaskPoolBuilder::new()
            .num_threads(2)
            .thread_name("snapshot".into())
            .build()
    });
    let mut frames = Vec::with_capacity(players.len());
    let size = players.len().div_ceil(3);
    let chunks = pool.scope(|scope| {
        for chunk in players.chunks_mut(size) {
            let encode = &encode;
            scope.spawn(async move {
                chunk
                    .iter_mut()
                    .map(|(id, p)| encode(**id, p))
                    .collect::<io::Result<Vec<_>>>()
            });
        }
    });
    for chunk in chunks {
        frames.extend(chunk?);
    }
    Ok(frames)
}

struct Realm {
    local_mates: PartyPositions,
    blocks: BTreeMap<Cell, std::sync::Arc<protocol::stream::Block>>,
    /// Snapshot every player this step, regardless of cadence.
    force_frame: bool,
    /// Snapshot these players this step: wallet settlement or autopilot
    /// hand-back.
    force: std::collections::BTreeSet<u64>,
    raid: challenges::Raid,
    // Live worker only. A persisted room number cannot authorize re-entry.
    reservations: BTreeMap<u64, (Scene, u64)>,
    app: LineWorld,
    players: BTreeMap<u64, Player>,
    line: u16,
    tick: u64,
}
impl Realm {
    fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            avian3d::prelude::PhysicsPlugins::default(),
            crate::simulation::Simulation,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / game_core::TICK_HZ as f64,
        )))
        .add_systems(
            Startup,
            (
                crate::court::colliders,
                crate::town::simulation_colliders,
                crate::terrain::colliders,
            ),
        );
        app.init_resource::<Costs>()
            .insert_resource(crate::auto::SharedSimulation);
        app.init_resource::<rewards::Credit>().add_systems(
            FixedUpdate,
            rewards::distribute
                .after(crate::movement::step)
                .before(crate::loot::settle),
        );
        app.finish();
        app.cleanup();
        // Small ECS schedules cost less to execute inline. Parallelism belongs
        // between independent maps, never between ordered operations on a hero.
        for (_, schedule) in app
            .world_mut()
            .resource_mut::<bevy::ecs::schedule::Schedules>()
            .iter_mut()
        {
            schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
        }
        for _ in 0..4 {
            app.update();
        }
        Self {
            app: LineWorld(std::mem::take(app.world_mut())),
            blocks: default(),
            local_mates: default(),
            force_frame: false,
            force: default(),
            raid: default(),
            reservations: default(),
            players: default(),
            line: 1,
            tick: 0,
        }
    }
    fn join(&mut self, id: u64, epoch: u32, name: String, saved: Save) -> io::Result<()> {
        if self
            .players
            .get(&id)
            .is_some_and(|p| p.binding.epoch >= epoch)
        {
            return Ok(());
        }
        let school = match saved.school.as_str() {
            "Swordsman" => crate::character::School::Swordsman,
            "Embroiderer" => crate::character::School::Embroiderer,
            "Umbrella" => crate::character::School::Umbrella,
            "Archer" => crate::character::School::Archer,
            _ => return Err(io::Error::other("unknown school")),
        };
        let mut record = if saved.profile.is_empty() {
            let mut profile = Profile {
                name: name.clone(),
                ..Profile::fresh(CharacterId(id), school)
            };
            profile.progress.level = saved.level.try_into().map_err(io::Error::other)?;
            profile.progress.xp = saved.xp as u64;
            profile.bag.gold = saved.gold as u64;
            profile.progress.validate().map_err(io::Error::other)?;
            let life = profile.progress.stats().max_life;
            profile.life = life;
            Record {
                last_raid: 0,
                profile,
                scene: Scene::Town,
                point: crate::town::SPAWN,
                peace: 0,
                line: 1,
                life,
                cooldown: default(),
                height: None,
                drops: vec![],
            }
        } else {
            Record::decode(&saved.profile)?
        };
        let p = record.profile;
        p.progress.validate().map_err(io::Error::other)?;
        if p.school != school
            || p.progress.school != school
            || !school.accepts(p.weapon)
            || !(0..=p.progress.stats().max_life).contains(&record.life)
            || p.id != CharacterId(id)
            || p.name != name
            || !record.point.is_finite()
        {
            return Err(io::Error::other("invalid saved character"));
        }
        let world = self.app.world_mut();
        if let Some(old) = self.players.remove(&id) {
            let scene = world.get::<Visit>(old.entity).unwrap().scene;
            self.reservations.insert(id, (scene, self.tick + 3600));
            world
                .resource_mut::<Arenas>()
                .get_mut(scene)
                .arrows
                .retain(|a| a.owner.0 != id);
            world.despawn(old.entity);
        }
        let resume = self.reservations.remove(&id).is_some_and(|(room, until)| {
            room == record.scene
                && self.tick < until
                && world.resource::<Arenas>().active_group(room)
        });
        if !resume && matches!(record.scene, Scene::Court(_) | Scene::Trial(..)) {
            record.scene = p.city.scene();
            record.point = p.safe.into();
            record.height = None;
        }
        world.resource_mut::<Arenas>().get_mut(record.scene);
        let mut hero = Hero::at(record.scene, record.point);
        if let Some(y) = record.height {
            hero.restore_height(y);
        }
        hero.combat.life = record.life;
        hero.combat.cooldown = record.cooldown;
        let mut travel = crate::waypoints::Travel::default();
        travel.restore(&p);
        travel.combat = record.peace;
        let character = Character {
            id: p.id,
            name,
            school: p.school,
            weapon: p.weapon,
            inn: p.inn,
        };
        let entity = world
            .spawn((
                character,
                crate::input::InputCursor(u64::from(epoch) << 32),
                hero,
                Visit {
                    scene: record.scene,
                    court_origin: p.city,
                    return_point: resume.then(|| p.safe.into()),
                    ..default()
                },
                p.progress,
                p.bag,
                p.quests,
                Journal {
                    drops: record.drops,
                    online: true,
                    ..default()
                },
            ))
            .id();
        self.players.insert(
            id,
            Player {
                durable_cache: None,
                last_raid: record.last_raid,
                ledger: p.endgame,
                social: default(),
                entity,
                binding: Binding {
                    actor: p.id,
                    epoch,
                    accepted: 0,
                },
                accepted_at: 0,
                last: self.tick,
                sent_ack: 0,
                sent: 0,
                safe: p.safe.into(),
                travel,
            },
        );
        Ok(())
    }

    fn command(&mut self, event: Event) -> io::Result<()> {
        let Event {
            actor,
            epoch,
            change,
        } = event;
        if let Change::Join { name, saved } = change {
            return self.join(actor, epoch, name, saved);
        }
        let Some(player) = self
            .players
            .get_mut(&actor)
            .filter(|p| p.binding.epoch == epoch)
        else {
            return Ok(());
        };
        let world = self.app.world_mut();
        match change {
            Change::Keys(intent) => {
                if let Some(command) = player.binding.accept(intent) {
                    player.accepted_at = self.tick;
                    player.last = self.tick;
                    world.resource_mut::<InputQueue>().submit(command);
                }
            }
            Change::Operation { sequence, data } if sequence > player.binding.accepted => {
                player.binding.accepted = sequence;
                if let Ok(order) = serde_json::from_str::<Operation>(&data) {
                    operate(world, player, order, self.tick);
                }
            }
            Change::Leave | Change::Disconnect => {
                let room = world.get::<Visit>(player.entity).unwrap().scene;
                if world.resource::<Arenas>().active_group(room) {
                    self.reservations.insert(actor, (room, self.tick + 3600));
                }
                world
                    .resource_mut::<Arenas>()
                    .get_mut(room)
                    .arrows
                    .retain(|a| a.owner.0 != actor);
                world.despawn(player.entity);
                self.players.remove(&actor);
            }
            _ => (),
        }
        Ok(())
    }
    #[cfg(all(test, not(headless)))]
    fn step(&mut self, events: Vec<Event>) -> io::Result<Vec<Report>> {
        self.step_with_parties(events, &PartyPositions::default(), true)
    }

    fn step_with_parties(
        &mut self,
        events: Vec<Event>,
        remote_mates: &PartyPositions,
        single_line: bool,
    ) -> io::Result<Vec<Report>> {
        let start = std::time::Instant::now();
        self.app.world_mut().resource_mut::<Costs>().0 = [0; 6];
        self.tick += 1;
        self.reservations.retain(|_, (_, until)| *until > self.tick);
        for event in events {
            self.command(event)?;
        }
        // Hold active input across transient cross-region jitter / TCP
        // retransmits (750 ms at 60 Hz) while still braking stalled clients.
        const STALE_INPUT_TICKS: u64 = 45;
        for p in self.players.values() {
            if self.tick - p.last >= STALE_INPUT_TICKS
                && self
                    .app
                    .world()
                    .get::<crate::auto::Pilot>(p.entity)
                    .is_none_or(|pilot| !pilot.enabled())
            {
                self.app
                    .world_mut()
                    .get_mut::<Hero>(p.entity)
                    .unwrap()
                    .release_stale_input();
            }
        }
        self.app.world_mut().resource_mut::<rewards::Credit>().teams = self
            .players
            .iter()
            .filter_map(|(id, p)| p.social.party.first().map(|x| (*id, x.0)))
            .collect();
        let world_start = std::time::Instant::now();
        self.app.update();
        let world_end = std::time::Instant::now();
        for (&id, p) in &self.players {
            if self
                .app
                .world()
                .get::<crate::auto::Pilot>(p.entity)
                .is_some_and(|bot| !bot.enabled())
            {
                self.force.insert(id);
            }
        }
        self.advance_raid();
        self.advance_challenges();
        let state = self.app.world_mut();
        let mut field_threat = BTreeMap::<Scene, (bool, Vec<usize>)>::new();
        if self.players.len() >= 4 {
            let arenas = state.resource::<Arenas>();
            for player in self.players.values() {
                let scene = state.get::<Visit>(player.entity).unwrap().scene;
                if matches!(scene, Scene::Field(_)) && !field_threat.contains_key(&scene) {
                    let mobs = &arenas.get(scene).mobs;
                    let mut attacking = false;
                    let mut chasing = Vec::new();
                    for (i, m) in mobs.iter().enumerate() {
                        if m.hp <= 0 {
                            continue;
                        }
                        if m.windup > 0 || m.slash > 0 {
                            attacking = true;
                            chasing.clear();
                            break;
                        }
                        if m.home.is_none_or(|home| home.chase) {
                            chasing.push(i);
                        }
                    }
                    field_threat.insert(scene, (attacking, chasing));
                }
            }
        }
        for player in self.players.values_mut() {
            let e = state.entity(player.entity);
            let h: &Hero = e.get().unwrap();
            let v: &Visit = e.get().unwrap();
            let q: &Quests = e.get().unwrap();
            let p: &Progress = e.get().unwrap();
            let mut notice = None;
            if let Some(&(attacking, ref chasing)) = field_threat.get(&v.scene) {
                let arenas = state.resource::<Arenas>();
                let mobs = &arenas.get(v.scene).mobs;
                let feet = h.feet(1.);
                let hostile_mob = attacking || chasing.iter().any(|&i| mobs[i].can_target(feet));
                crate::waypoints::observe_actor_with_threat(
                    &mut player.travel,
                    (h, v, q, p),
                    false,
                    hostile_mob,
                    |msg| notice = Some(msg),
                );
            } else {
                crate::waypoints::observe_actor(
                    &mut player.travel,
                    (h, v, q, p),
                    false,
                    state.resource::<Arenas>(),
                    |msg| notice = Some(msg),
                );
            }
            if let Some(msg) = notice {
                state.get_mut::<Journal>(player.entity).unwrap().notice = Some((self.tick, msg));
            }
        }
        let snapshot = std::time::Instant::now();
        let sim_us = snapshot.duration_since(start).as_micros() as u64;
        self.app.world_mut().resource_mut::<Costs>().0[0] = sim_us;
        if sim_us >= 8_000 && trace_slow_stages() {
            eprintln!(
                "slow_sim line={} tick={} before_us={} world_us={} after_us={}",
                self.line,
                self.tick,
                world_start.duration_since(start).as_micros(),
                world_end.duration_since(world_start).as_micros(),
                snapshot.duration_since(world_end).as_micros()
            );
        }
        // 常规快照 20 Hz。新确认可提前到间隔两步的首个时机，即使按键未变。
        // 结算或托管交接仍可立即出帧。共享块继续按原节奏刷新。
        let force = std::mem::take(&mut self.force);
        let cadence = self.force_frame || self.tick.is_multiple_of(3);
        let tick = self.tick;
        let due: std::collections::BTreeSet<u64> = self
            .players
            .iter()
            .filter(|&(id, p)| {
                let gap = tick - p.sent;
                self.force_frame
                    || force.contains(id)
                    || gap >= 4
                    || gap >= 2 && (p.sent_ack != p.binding.accepted || cadence)
            })
            .map(|(&id, _)| id)
            .collect();
        if due.is_empty() {
            return Ok(vec![]);
        }
        let batch_size = due.len();
        let due = |actor: &u64| due.contains(actor);
        for p in self.players.values() {
            let mut actor = self.app.world_mut().entity_mut(p.entity);
            if let Some(msg) = actor.get_mut::<Hero>().unwrap().recall.notice.take() {
                actor.get_mut::<Journal>().unwrap().notice = Some((self.tick, msg.into()));
            }
        }
        let world = self.app.world();
        // Encode the crowd once per occupied scene, independent of viewer count.
        let mut groups = BTreeMap::<Scene, Vec<_>>::new();
        self.local_mates.clear();
        for p in self.players.values() {
            let e = world.entity(p.entity);
            let c = e.get::<Character>().unwrap();
            if !p.social.party.is_empty() {
                self.local_mates
                    .insert(c.id.0, teammate(c.id.0, self.line, e));
            }
            groups
                .entry(e.get::<Visit>().unwrap().scene)
                .or_default()
                .push((
                    c.id,
                    &c.name,
                    e.get::<Hero>().unwrap(),
                    e.get::<Progress>().unwrap(),
                    e.get::<Bag>()
                        .unwrap()
                        .unlocked
                        .contains(&crate::inventory::Product::Tassel),
                    p.ledger.ornament,
                ));
        }
        // Adjacent 48 m cells cover the visible neighbourhood, including
        // observers standing at the edge. Co-located players share all peers.
        // Between cadence steps forced players reuse the last cadence blocks;
        // a cell entered since then gets a fresh block, the next cadence base.
        let previous = if cadence {
            std::mem::take(&mut self.blocks)
        } else {
            BTreeMap::new()
        };

        let mut peer_views: BTreeMap<Scene, Vec<_>> = BTreeMap::new();
        type RawPeer<'a> = (
            CharacterId,
            &'a String,
            &'a Hero,
            &'a Progress,
            bool,
            Option<crate::endgame::Honor>,
        );
        type PeerView<'a> = (
            CharacterId,
            &'a String,
            std::borrow::Cow<'a, Hero>,
            &'a Progress,
            bool,
            Option<crate::endgame::Honor>,
        );
        fn build_views<'a>(group: &[RawPeer<'a>], compact: bool) -> Vec<PeerView<'a>> {
            group
                .iter()
                .map(|&(id, name, hero, progress, tassel, ornament)| {
                    let mut view = peer_view(hero);
                    if compact {
                        view.to_mut().compact_peer_motion();
                    }
                    (id, name, view, progress, tassel, ornament)
                })
                .collect()
        }

        for (&scene, group) in &groups {
            if group.len() <= 6 {
                peer_views.insert(scene, build_views(group, false));
                continue;
            }
            let dense = group.len() >= 48;
            let mut need_views = false;
            for player in group.iter() {
                let (x, z) = cell(player.2);
                let key = (scene, x, z);
                if self.blocks.contains_key(&key) || !cadence && !due(&player.0.0) {
                    continue;
                }
                // Only remote bodies are interpolated at 10 Hz in large
                // crowds. Keep local corrections, projectiles and mobs at
                // 20 Hz. A newly visible cell still needs an immediate base.
                if dense
                    && cadence
                    && !self.force_frame
                    && !tick.is_multiple_of(6)
                    && let Some(block) = previous.get(&key)
                {
                    self.blocks.insert(key, block.clone());
                    continue;
                }
                need_views = true;
            }
            if !need_views {
                continue;
            }
            let views = build_views(group, dense);
            let mut audiences: BTreeMap<Vec<u64>, std::sync::Arc<protocol::stream::Block>> =
                BTreeMap::new();
            let mut peers = Vec::with_capacity(views.len());
            let mut ids = Vec::with_capacity(views.len());
            for player in &views {
                let (x, z) = cell(&player.2);
                let key = (scene, x, z);
                if self.blocks.contains_key(&key) || !cadence && !due(&player.0.0) {
                    continue;
                }
                peers.clear();
                ids.clear();
                for p in &views {
                    let (i, j) = cell(&p.2);
                    if x.abs_diff(i) <= 1 && z.abs_diff(j) <= 1 {
                        peers.push(p);
                        ids.push(p.0.0);
                    }
                }
                let block = if let Some(cached) = audiences.get(ids.as_slice()) {
                    std::sync::Arc::clone(cached)
                } else {
                    let raw = serde_json::to_string(&peers)?;
                    let block = std::sync::Arc::new(protocol::stream::Block::new(
                        raw,
                        previous.get(&key).map(AsRef::as_ref),
                    ));
                    audiences.insert(ids.clone(), std::sync::Arc::clone(&block));
                    block
                };
                self.blocks.insert(key, block);
            }
        }
        // All recipients see the same monster and projectile state for this tick.
        // Lazily serialize each visible monster and build arrow pictures once per scene.
        let arenas = world.resource::<Arenas>();
        let scene_cache: BTreeMap<_, _> = groups
            .keys()
            .map(|&scene| {
                let cache: Vec<_> = (0..arenas.get(scene).mobs.len())
                    .map(|_| std::sync::OnceLock::new())
                    .collect();
                (scene, (cache, std::sync::OnceLock::new()))
            })
            .collect();
        let private_start = std::time::Instant::now();
        let batch = self.players.iter_mut().filter(|(actor, _)| due(actor));
        let encode = |actor: u64, player: &mut Player| -> io::Result<Report> {
            let social = &mut player.social;
            social.members.clear();
            social
                .members
                .extend(social.party.iter().filter_map(|(id, _)| {
                    if *id == actor {
                        return None;
                    }
                    self.local_mates
                        .get(id)
                        .or_else(|| remote_mates.get(id))
                        .copied()
                }));
            let e = world.entity(player.entity);
            let c = e.get::<Character>().unwrap();
            let h = e.get::<Hero>().unwrap();
            let v = e.get::<Visit>().unwrap();
            let p = e.get::<Progress>().unwrap();
            let bag = e.get::<Bag>().unwrap();
            let q = e.get::<Quests>().unwrap();
            let log = e.get::<Journal>().unwrap();
            let grounded_town = v.in_town() && h.grounded && h.support_y.abs() < 0.15;
            if grounded_town {
                player.safe = v.position(h).map(metres);
            }
            let safe = v.return_point.unwrap_or(player.safe).to_array();
            let city = if grounded_town {
                v.scene.home()
            } else {
                v.home()
            };
            let region = if let Scene::Field(r) = v.scene {
                Some(r)
            } else {
                None
            };
            let scene = v.scene;
            let empty_waits = crate::scene::LeaderWaits::default();
            let default_auto = crate::auto::History::default();
            let client_profile = ProfileRef {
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
                    rng: 0,
                },
                quests: q,
                region,
                city,
                safe,
            };
            let tail = RecordTailRef {
                scene,
                point: v.position(h).map(metres),
                peace: player.travel.combat,
                line: self.line,
                life: h.combat.life,
                cooldown: h.combat.cooldown,
                height: Some(metres(h.feet(1.).y)),
                drops: &log.drops,
            };
            // Build the array in parts, recording the exact byte offset. This
            // avoids copying and searching a base64 crowd string per recipient.
            let mut data = Vec::with_capacity(4096);
            data.push(b'[');
            serde_json::to_writer(&mut data, &client_profile)?;
            let profile_end = data.len();
            data.push(b',');
            serde_json::to_writer(&mut data, v)?;
            data.push(b',');
            serde_json::to_writer(&mut data, h)?;
            data.push(b',');
            serde_json::to_writer(&mut data, log)?;
            data.push(b',');
            let saved = Save {
                school: match c.school {
                    crate::character::School::Archer => "Archer",
                    crate::character::School::Embroiderer => "Embroiderer",
                    crate::character::School::Umbrella => "Umbrella",
                    crate::character::School::Swordsman => "Swordsman",
                }
                .into(),
                profile: build_record_json(player.last_raid, &data[1..profile_end], bag.rng, &tail)?,
                level: p.level.into(),
                xp: p.xp as i64,
                gold: bag.gold as i64,
            };
            player.social.run = world.resource::<Arenas>().get(scene).trial.clone();
            if let Some(run) = player.social.run.as_mut().filter(|r| r.raid) {
                run.contribution = self.raid.damage(actor);
            }
            let mobs = &world.resource::<Arenas>().get(scene).mobs;
            let (x, z) = cell(h);
            let key = (scene, x, z);
            // Coalesce position, drop countdown/magnet ticks, medicine cooldown
            // ticks, and non-lethal combat HP ticks. Persist transitions to/from
            // active/alive and drop spawn/pickup/expiry immediately. All new
            // fields default to durable.
            let durable = if let Some(cached) = &player.durable_cache
                && same_durable(
                    &cached.0,
                    player.last_raid,
                    c,
                    h,
                    v,
                    p,
                    bag,
                    q,
                    log,
                    &player.travel,
                    &player.ledger,
                    self.line,
                ) {
                std::sync::Arc::clone(&cached.1)
            } else {
                let mut profile = services::snapshot(c, h, v, p, bag, q, None);
                profile.safe = [0.; 2];
                profile.life = i32::from(profile.life > 0);
                profile.bag.medicine_cd = u16::from(profile.bag.medicine_cd != 0);
                profile.discovery = player.travel.discovery.clone();
                profile.endgame = player.ledger.clone();
                let mut drops = log.drops.clone();
                for drop in &mut drops {
                    drop.coalesce_for_durable();
                }
                let record = Record {
                    last_raid: player.last_raid,
                    profile,
                    scene,
                    point: Vec2::ZERO,
                    line: self.line,
                    peace: u16::from(player.travel.combat != 0),
                    life: i32::from(h.combat.life > 0),
                    cooldown: h.combat.cooldown.map(|n| u8::from(n != 0)),
                    height: None,
                    drops,
                };
                let json: std::sync::Arc<str> = serde_json::to_string(&record)?.into();
                player.durable_cache = Some(Box::new((record, std::sync::Arc::clone(&json))));
                json
            };
            let block = if let Some(shared) = self.blocks.get(&key) {
                let pos = data.len();
                data.extend_from_slice(b"[]");
                Some((pos, 2, shared.clone()))
            } else {
                let peers: Vec<_> = peer_views[&scene]
                    .iter()
                    .filter(|x| x.0 != c.id)
                    .collect();
                serde_json::to_writer(&mut data, &peers)?;
                None
            };
            data.extend_from_slice(b",[");
            let (cache, shots) = &scene_cache[&scene];
            let feet = h.feet(1.);
            let mut first = true;
            for (mob, entry) in mobs.iter().zip(cache) {
                if !(v.in_town()
                    || mob.kind.is_leader()
                    || mob.pos.distance_squared(feet) < 35. * 35.)
                {
                    continue;
                }
                if !first {
                    data.push(b',');
                }
                first = false;
                let raw = entry
                    .get_or_init(|| serde_json::to_string(mob))
                    .as_ref()
                    .map_err(|e| io::Error::other(e.to_string()))?;
                data.extend_from_slice(raw.as_bytes());
            }
            data.extend_from_slice(b"],");
            let arena = world.resource::<Arenas>().get(scene);
            player.social.flights.clear();
            player.social.salvos.clear();
            // 箭矢投影只依赖本步场景。百人同屏时每支箭只量化一次，每位观察者
            // 仍单独裁剪可见范围，并以各自的 flights 下标关联齐射。
            let pictures = shots.get_or_init(|| {
                arena
                    .arrows
                    .iter()
                    .filter_map(|a| a.picture(false))
                    .collect::<Vec<_>>()
            });
            for pic in pictures
                .iter()
                .chain(arena.flashes.iter().map(|(pic, _)| pic))
            {
                if !pic.anchor.near(feet) {
                    continue;
                }
                let index = player.social.flights.len() as u16;
                player.social.flights.push(pic.anchor);
                if !pic.extras.is_empty() {
                    player.social.salvos.push(crate::archery::Salvo(
                        index,
                        pic.dist_cm,
                        pic.extras.clone(),
                    ));
                }
            }
            player.social.ack_tick = player.accepted_at;
            serde_json::to_writer(&mut data, &player.social)?;
            data.push(b']');
            let data = String::from_utf8(data).map_err(io::Error::other)?;
            let frame = Report {
                actor,
                epoch: player.binding.epoch,
                tick: self.tick,
                ack: player.binding.accepted,
                saved,
                durable,
                block,
                data,
            };
            player.sent = self.tick;
            player.sent_ack = player.binding.accepted;
            Ok(frame)
        };
        // 战斗和共享块已结算。只有单线大批量快照拆分个人编码，多线沿用分线并行。
        let frames = if single_line && batch_size >= 48 {
            encode_crowd(batch.collect(), encode)?
        } else {
            batch
                .map(|(&id, player)| encode(id, player))
                .collect::<io::Result<_>>()?
        };
        for (actor, player) in &self.players {
            if !due(actor) {
                continue;
            }
            let mut log = self
                .app
                .world_mut()
                .get_mut::<Journal>(player.entity)
                .unwrap();
            log.sand_chime = false;
            log.rare = None;
            log.milestone = None;
        }
        let end = std::time::Instant::now();
        let snapshot_us = end.duration_since(snapshot).as_micros() as u64;
        self.app.world_mut().resource_mut::<Costs>().0[1] = snapshot_us;
        if snapshot_us >= 8_000 && trace_slow_stages() {
            eprintln!(
                "slow_snapshot line={} tick={} frames={} shared_us={} private_us={}",
                self.line,
                tick,
                batch_size,
                private_start.duration_since(snapshot).as_micros(),
                end.duration_since(private_start).as_micros()
            );
        }
        Ok(frames)
    }
}
fn operate(world: &mut World, player: &mut Player, op: Operation, tick: u64) {
    let entity = player.entity;
    world.resource_scope(|world, mut arenas: Mut<Arenas>| {
        let mut q = world.query::<(
            &mut Character,
            &mut Hero,
            &mut Visit,
            &mut Progress,
            &mut Bag,
            &mut Quests,
            &mut Journal,
        )>();
        let Ok((mut c, mut h, mut v, mut p, mut bag, mut quests, mut log)) =
            q.get_mut(world, entity)
        else {
            return;
        };
        match op {
            Operation::Social(_) => {}
            Operation::Challenge(action) => {
                use crate::multiplayer::Challenge::*;
                let msg = match action {
                    Enter(t, resume) => {
                        let floor = if t == crate::endgame::Trial::Tower && resume {
                            player.ledger.resume()
                        } else {
                            1
                        };
                        match crate::endgame::enter(&mut v, &mut h, &p, &mut arenas, t, floor) {
                            Ok(()) => return,
                            Err(err) => err,
                        }
                    }
                    _ if !v.in_town() || p.level != 200 => return,
                    Cycle(adorn) => {
                        let old = player.ledger.clone();
                        player.ledger.cycle(adorn);
                        if old == player.ledger {
                            "尚未解锁，完成挑战后可穿戴".into()
                        } else {
                            "穿戴已保存".into()
                        }
                    }
                    Claim => {
                        let got = player.ledger.claim(&mut bag);
                        if got == 0 {
                            "暂无待领材料，或行囊已满".into()
                        } else {
                            format!("已领取淬锋砂 × {got}")
                        }
                    }
                };
                log.notice = Some((tick, msg));
            }
            Operation::Waypoint(scene) => {
                match crate::waypoints::destination(
                    &player.travel,
                    scene,
                    (&h, &v, &quests, &p),
                    false,
                    &mut arenas,
                ) {
                    Ok(point) => {
                        crate::waypoints::arrive(&mut player.travel, &mut h, &mut v, point);
                        log.note(format!("抵达    {}", point.name));
                    }
                    Err(e) => log.note(e.into()),
                }
            }
            Operation::Order(order) => {
                let mut customer = Customer {
                    character: &mut c,
                    hero: &mut h,
                    visit: &mut v,
                    progress: &mut p,
                    bag: &mut bag,
                    quests: &mut quests,
                };
                let ticket = customer.prepare(None, order);
                let result = customer.execute(None, &mut arenas, &ticket);
                log.receipt = Some((player.binding.accepted, result));
            }
            Operation::Options {
                filter,
                locked,
                quick,
                auto,
                sort,
            } => {
                let mut staged = bag.clone();
                staged.filter = filter;
                staged.locked = locked;
                staged.quick = quick;
                staged.auto = auto;
                if sort {
                    staged.sort();
                }
                if staged.validate().is_ok() {
                    *bag = staged;
                }
            }
        }
    });
}
pub(crate) fn project_motion_frame(committed: &Report, live: &Report) -> Option<Report> {
    use serde::de::IgnoredAny;
    if committed.actor != live.actor
        || committed.epoch != live.epoch
        || live.tick <= committed.tick
    {
        return None;
    }
    let (c_profile, c_visit, c_hero, c_journal, _, _, mut c_social): (
        crate::save::Profile,
        Visit,
        Hero,
        Journal,
        IgnoredAny,
        IgnoredAny,
        crate::multiplayer::Community,
    ) = serde_json::from_str(&committed.data).ok()?;
    let (_, l_visit, l_hero, _, l_crowd, l_mobs, l_social): (
        IgnoredAny,
        Visit,
        Hero,
        IgnoredAny,
        serde_json::Value,
        Vec<crate::enemy::Demon>,
        crate::multiplayer::Community,
    ) = serde_json::from_str(&live.data).ok()?;
    if c_visit.scene != l_visit.scene || c_social.line != l_social.line {
        return None;
    }
    let hero_ref = if live.ack == committed.ack {
        c_social.ack_tick = l_social.ack_tick;
        &l_hero
    } else {
        &c_hero
    };
    c_social.flights = l_social.flights;
    c_social.salvos = l_social.salvos;
    c_social.members = l_social.members;
    c_social.run = l_social.run;

    let mut data = Vec::with_capacity(live.data.len());
    data.push(b'[');
    serde_json::to_writer(&mut data, &c_profile).ok()?;
    data.push(b',');
    serde_json::to_writer(&mut data, &c_visit).ok()?;
    data.push(b',');
    serde_json::to_writer(&mut data, hero_ref).ok()?;
    data.push(b',');
    serde_json::to_writer(&mut data, &c_journal).ok()?;
    data.push(b',');
    let block = if let Some((_, _, ref shared)) = live.block {
        let pos = data.len();
        data.extend_from_slice(b"[]");
        Some((pos, 2, shared.clone()))
    } else {
        serde_json::to_writer(&mut data, &l_crowd).ok()?;
        None
    };
    data.push(b',');
    serde_json::to_writer(&mut data, &l_mobs).ok()?;
    data.push(b',');
    serde_json::to_writer(&mut data, &c_social).ok()?;
    data.push(b']');
    let data = String::from_utf8(data).ok()?;
    Some(Report {
        actor: committed.actor,
        epoch: committed.epoch,
        tick: live.tick,
        ack: committed.ack,
        saved: committed.saved.clone(),
        durable: committed.durable.clone(),
        block,
        data,
    })
}

/// 每个服务只预建一条空线。绝不把用过的世界交给下一批玩家。
#[cfg(headless)]
#[derive(Default)]
pub struct LineReserve(std::sync::Mutex<Option<std::thread::JoinHandle<Realm>>>);

#[cfg(headless)]
impl LineReserve {
    pub fn prepare(&self) {
        let mut slot = self.0.lock().unwrap();
        if slot.is_none() {
            *slot = std::thread::Builder::new()
                .name("line-warmup".into())
                .spawn(Realm::new)
                .ok();
        }
    }

    fn take(&self) -> Realm {
        let ready = self.0.lock().unwrap().take();
        let line = ready
            .and_then(|task| task.join().ok())
            .unwrap_or_else(Realm::new);
        self.prepare();
        line
    }
}

#[cfg(headless)]
pub struct SimulationHost(district::District);
#[cfg(headless)]
impl SimulationHost {
    pub fn new(directory: game_core::community::Directory, book: String) -> io::Result<Self> {
        let mut realm = district::District::default();
        realm.directory = directory;
        realm.book = serde_json::from_str(&book)?;
        for report in realm.book.reports.values_mut() {
            *report = report.replace("托管中", "维护停机");
        }

        let former: Vec<_> = realm
            .book
            .lots
            .values()
            .filter_map(|l| l.recipient)
            .collect();
        for id in former {
            realm.book.expire(0, Some(id));
        }
        Ok(Self(realm))
    }
    pub fn manage_mob(&mut self, line: u16, id: u64, action: &str) -> Result<(), String> {
        self.0.manage_mob(line, id, action)
    }
    pub fn apply_adjustment(
        &mut self,
        id: u64,
        epoch: u32,
        edit: &operator::Adjustment,
        expected: &Save,
    ) -> Result<bool, String> {
        self.0.apply_adjustment(id, epoch, edit, expected)
    }
    pub fn set_operations(&mut self, operations: operator::Operations) {
        self.0.operations = operations;
    }
    pub fn use_reserve(&mut self, reserve: std::sync::Arc<LineReserve>) {
        self.0.reserve = Some(reserve);
    }
    pub fn forget_character(&mut self, id: u64) {
        self.0.forget_character(id);
    }
    pub fn force_snapshots(&mut self, actors: impl IntoIterator<Item = u64>) {
        self.0.force_snapshots(actors);
    }
    pub fn project_motion_frame(committed: &Report, live: &Report) -> Option<Report> {
        project_motion_frame(committed, live)
    }

    pub fn advance(
        &mut self,
        events: Vec<Event>,
        owners: Vec<(u64, u64)>,
    ) -> io::Result<(Vec<Report>, Option<String>, protocol::world::Settlement)> {
        let realm = &mut self.0;
        realm.owners.extend(owners);
        let frames = realm.step(events)?;
        let store = std::mem::take(&mut realm.dirty)
            .then(|| serde_json::to_string(&realm.directory))
            .transpose()?;
        let dirty = std::mem::take(&mut realm.meter_dirty) || !realm.book.journal.is_empty();
        let change = protocol::world::Settlement {
            timings: realm.timings(),
            directory_wait: realm.directory_wait.take(),
            meter_wait: realm.meter_wait.take(),
            market_wait: std::mem::take(&mut realm.book.market_wait),
            market_readers: std::mem::take(&mut realm.market_readers),
            ledger: dirty
                .then(|| serde_json::to_string(&realm.book))
                .transpose()?,
            journal: std::mem::take(&mut realm.book.journal),
            required: std::mem::take(&mut realm.wallets),
            hosted: realm.hosts.keys().copied().collect(),
            pending: !realm.book.lots.is_empty(),
        };
        Ok((frames, store, change))
    }
}
#[cfg(all(test, not(headless)))]
mod tests;

#[cfg(all(test, not(headless)))]
pub(crate) use tests::TestAuthority;
