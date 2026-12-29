use crate::{
    character::{Character, CharacterId, LocalPlayer},
    enemy::Demon,
    input::InputQueue,
    inventory::Bag,
    loot::Journal,
    movement::Hero,
    progression::Progress,
    quests::Quests,
    save::Profile,
    scene::Arenas,
    town::Visit,
};
use bevy::prelude::*;
use protocol::{Intent, Request};

#[derive(Component)]
pub(crate) struct Other {
    pub(crate) id: CharacterId,
    pub hero: Hero,
    pub progress: Progress,
    pub tassel: bool,
    pub ornament: Option<crate::endgame::Honor>,
    pub(crate) timeline: PeerTimeline,
}
#[derive(Component)]
struct Label(Entity);

type SequencedAction = (u32, crate::input::Actions);
type StagedAction = (u32, crate::input::Actions, bool);

pub(crate) struct PredictedTick {
    // Latest intent at the end of the step, including steps with no new input.
    pub seq: u32,
    pub actions: Vec<SequencedAction>,
    // True when this step introduced a new movement or edge state rather than a pure hold keepalive.
    pub state_changed: bool,
}

const PREDICT_LIMIT: usize = 120;
const KEEPALIVE_SECS: f64 = 0.06;
#[path = "multiplayer/motion.rs"]
mod motion;

fn env_flag(name: &str) -> bool {
    !matches!(
        std::env::var(name)
            .ok()
            .as_deref()
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("0" | "false")
    )
}

#[derive(Resource)]
pub(crate) struct Network {
    pub(crate) motion: motion::Tracks,
    pub ledger: crate::endgame::Ledger,
    social: Community,
    mates: Vec<PartyMate>,
    active_actor: Option<CharacterId>,
    show_host: bool,
    logs: [std::collections::VecDeque<String>; 6],
    arrivals: [u64; 6],
    seen_info: u64,
    refill: Option<(Order, u64)>,
    waiting: Option<(u32, u64)>,
    epoch: u32,
    sequence: u32,
    receipt: u32,
    notice: u64,
    previous: ([i8; 2], u8),
    last: f64,
    pub operations: Vec<Operation>,
    pub leaving: bool,
    pub(crate) predict: bool,
    pub(crate) peer_timeline: bool,
    synced: bool,
    server_tick: u64,
    server_placement: u64,
    intent_seq: u32,
    acked_seq: u32,
    acked_ticks: u64,
    staged_inputs: Vec<StagedAction>,
    history: std::collections::VecDeque<PredictedTick>,
    pub(crate) corrections: u64,
    pub(crate) last_error: f32,
    diagnostics: Diagnostics,
    pub(crate) peer_clock: PeerClock,
}

impl Default for Network {
    fn default() -> Self {
        Self {
            motion: default(),
            ledger: default(),
            social: default(),
            mates: Vec::new(),
            active_actor: None,
            show_host: false,
            logs: default(),
            arrivals: default(),
            seen_info: 0,
            refill: None,
            waiting: None,
            epoch: 0,
            sequence: 0,
            receipt: 0,
            notice: 0,
            previous: ([0, 0], 0),
            last: 0.,
            operations: Vec::new(),
            leaving: false,
            predict: env_flag("SWORDMAN_PREDICT"),
            peer_timeline: env_flag("SWORDMAN_PEER_TIMELINE"),
            synced: false,
            server_tick: 0,
            server_placement: 0,
            intent_seq: 0,
            acked_seq: 0,
            acked_ticks: 0,
            staged_inputs: Vec::new(),
            history: std::collections::VecDeque::new(),
            corrections: 0,
            last_error: 0.,
            diagnostics: default(),
            peer_clock: PeerClock::default(),
        }
    }
}

use crate::native_online::Bridge;

#[derive(Clone, Copy)]
pub(crate) struct WarpCaller<'a> {
    pub line: u16,
    pub scene: crate::scene::Scene,
    pub pos: Vec2,
    pub hero: &'a Hero,
    pub level: u16,
    pub north_open: bool,
    pub combat: u16,
    pub in_boss_fight: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct PartyMate {
    pub id: u64,
    pub name: std::sync::Arc<str>,
    pub leader: bool,
    pub line: u16,
    pub scene: crate::scene::Scene,
    pub pos: Vec2,
    pub world_feet: Option<Vec3>,
    pub level: u16,
    pub life: i32,
    pub max_life: i32,
}

impl PartyMate {
    pub(crate) fn can_warp(&self, line: u16, scene: crate::scene::Scene, pos: Vec2) -> bool {
        self.life > 0
            && crate::waypoints::Point::at(self.scene).is_some()
            && !(self.line == line && self.scene == scene && self.pos.distance(pos) <= WARP_RADIUS)
    }

    pub(crate) fn warp_block_label(&self, caller: WarpCaller<'_>) -> Option<&'static str> {
        use crate::scene::{Region, Scene};
        if self.life <= 0 {
            Some("败北")
        } else if matches!(self.scene, Scene::Court(_)) {
            Some("演武")
        } else if matches!(self.scene, Scene::Trial(..)) {
            Some("秘境")
        } else if matches!(caller.scene, Scene::Court(_) | Scene::Trial(..)) {
            Some("限外")
        } else if caller.hero.combat.life <= 0 {
            Some("倒地")
        } else if caller.in_boss_fight {
            Some("决战")
        } else if caller.level < self.scene.home().coach_level() {
            Some("未达")
        } else if self.scene == Scene::Field(Region::Gorge) && !caller.north_open {
            Some("未通")
        } else if self.line != caller.line && caller.combat > 0 {
            Some("交战")
        } else if !caller.hero.grounded
            || caller.hero.recall.ticks > 0
            || caller.hero.combat.stop > 0
            || caller.hero.combat.busy()
        {
            Some("蓄势")
        } else if !self.can_warp(caller.line, caller.scene, caller.pos) {
            Some("身旁")
        } else {
            None
        }
    }

    pub(crate) fn can_warp_from(&self, caller: WarpCaller<'_>) -> bool {
        self.warp_block_label(caller).is_none()
    }
}

// Sample the interpolated bodies once, after receive/animate. At most three
// lookups are needed, even in a crowded scene. Keep the slots and names
// between frames and use telemetry outside the visible neighbourhood.
fn refresh_party(
    mut net: ResMut<Network>,
    local: Single<(&Character, &Visit), With<LocalPlayer>>,
    peers: Query<&Other>,
) {
    let (actor, visit) = *local;
    if net.party_len() < 2 {
        net.mates.clear();
        return;
    }
    let Network { social, mates, .. } = &mut *net;
    let mut len = 0;
    for (index, (id, name)) in social.party.iter().enumerate() {
        if *id == actor.id.0 {
            continue;
        }
        let telemetry = social.members.iter().find(|m| m.id == *id);
        let live = telemetry
            .is_none_or(|m| m.line == social.line && m.scene == visit.scene)
            .then(|| peers.iter().find(|p| p.id.0 == *id))
            .flatten();
        let (line, scene, pos, world_feet, level, life, max_life) = if let Some(peer) = live {
            let feet = peer.hero.display_feet(1.);
            (
                social.line,
                visit.scene,
                (feet - visit.scene.origin()).xz(),
                Some(feet),
                peer.progress.level,
                peer.hero.combat.life,
                telemetry.map_or_else(|| peer.progress.stats().max_life, |m| m.max_life),
            )
        } else if let Some(m) = telemetry {
            let pos = Vec2::from(m.pos);
            let feet = (m.line == social.line && m.scene == visit.scene).then(|| {
                let y = match m.scene {
                    crate::scene::Scene::Field(r) => crate::terrain::height(r, pos),
                    _ => 0.,
                };
                m.scene.origin() + vec3(pos.x, y, pos.y)
            });
            (m.line, m.scene, pos, feet, m.level, m.life, m.max_life)
        } else {
            continue;
        };
        let name = mates
            .get(len)
            .filter(|m| m.name.as_ref() == name)
            .map_or_else(|| std::sync::Arc::from(name.as_str()), |m| m.name.clone());
        let mate = PartyMate {
            id: *id,
            name,
            leader: index == 0,
            line,
            scene,
            pos,
            world_feet,
            level,
            life,
            max_life: max_life.max(1),
        };
        if let Some(slot) = mates.get_mut(len) {
            *slot = mate;
        } else {
            mates.push(mate);
        }
        len += 1;
    }
    mates.truncate(len);
}

#[path = "multiplayer/hall.rs"]
pub(crate) mod hall;
#[path = "multiplayer/indicator.rs"]
pub(crate) mod indicator;
#[path = "multiplayer/market.rs"]
mod market;
#[path = "multiplayer/presence.rs"]
mod presence;
pub fn install(app: &mut App) {
    hall::install(app);
    indicator::install(app);
    app.insert_resource(Time::<Fixed>::from_hz(game_core::TICK_HZ.into()))
        .init_resource::<Network>()
        .init_resource::<InputQueue>()
        .init_resource::<Arenas>()
        .add_systems(Startup, crate::endgame::colliders)
        .add_systems(
            PreUpdate,
            (receive, animate, refresh_party)
                .chain()
                .before(crate::settings::MenuInput),
        )
        .add_systems(FixedUpdate, predict_step.after(crate::auto::AutoControl))
        .add_systems(Update, labels)
        .add_systems(Last, transmit);
    crate::auto::simulation(app);
}

type LocalState<'a> = (
    &'a mut Character,
    &'a mut Hero,
    &'a mut Visit,
    &'a mut Progress,
    &'a mut Bag,
    &'a mut Quests,
    &'a mut Journal,
);
type Peer = (
    CharacterId,
    String,
    Hero,
    Progress,
    bool,
    Option<crate::endgame::Honor>,
);
pub(crate) enum Crowd {
    Reused,
    Packed(String),
    Local(Vec<Peer>),
}
// Stream peers directly into their final representation. An untagged enum
// would first buffer every field of every Hero as intermediate serde values.
impl<'de> Deserialize<'de> for Crowd {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Peers;
        impl<'de> serde::de::Visitor<'de> for Peers {
            type Value = Crowd;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("null, an array of nearby players, or a compressed crowd")
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Crowd, E> {
                Ok(Crowd::Reused)
            }
            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Crowd, E> {
                Ok(Crowd::Packed(value.into()))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, seq: A) -> Result<Crowd, A::Error> {
                Vec::deserialize(serde::de::value::SeqAccessDeserializer::new(seq))
                    .map(Crowd::Local)
            }
        }
        deserializer.deserialize_any(Peers)
    }
}
impl Crowd {
    fn unpack(self, me: CharacterId) -> Option<Vec<Peer>> {
        use base64::Engine;
        match self {
            Self::Reused => None,
            Self::Local(mut v) => {
                v.retain(|x| x.0 != me);
                Some(v)
            }
            Self::Packed(encoded) => {
                let compressed = base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .ok()?;
                let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(
                    &compressed,
                    protocol::MAX_FRAME,
                )
                .ok()?;
                let mut peers: Vec<Peer> = serde_json::from_slice(&bytes).ok()?;
                peers.retain(|x| x.0 != me);
                Some(peers)
            }
        }
    }
}
pub(crate) type Snapshot = (Profile, Visit, Hero, Journal, Crowd, Vec<Demon>, Community);

#[derive(bevy::ecs::system::SystemParam)]
struct PredictEnv<'w, 's> {
    slide: avian3d::prelude::MoveAndSlide<'w, 's>,
    fixed: Res<'w, Time<Fixed>>,
    real: Res<'w, Time<Real>>,
}

fn apply_predicted_input(
    hero: &mut Hero,
    visit: &Visit,
    character: &Character,
    actions: &crate::input::Actions,
    arena: &crate::enemy::Arena,
) {
    if hero.recall.ticks > 0 {
        crate::recall::command(hero, visit, character.inn, actions, arena);
    }
    if hero.combat.life > 0 {
        hero.apply_input(actions, character.slots());
    }
}

#[allow(clippy::too_many_arguments)]
fn receive(
    mut cmd: Commands,
    link: Res<Bridge>,
    mut net: ResMut<Network>,
    local: Single<LocalState, With<LocalPlayer>>,
    mut arenas: ResMut<Arenas>,
    mut travel: ResMut<crate::waypoints::Travel>,
    mut panels: ResMut<crate::panels::Panels>,
    mut menu: ResMut<crate::settings::Menu>,
    settings: Res<crate::settings::Settings>,
    mut pilot: Single<&mut crate::auto::Pilot, With<LocalPlayer>>,
    mut others: Query<(Entity, &mut Other)>,
    assets: Res<AssetServer>,
    ink: Res<crate::hud::Ink>,
    env: PredictEnv,
    mut queue: ResMut<InputQueue>,
) {
    let (epoch, mut frames) = link.drain_frames();
    let mut reconnected_in_world = false;
    let mut saved_chat = None;
    let mut prev_actor = net.active_actor;
    if net.epoch != epoch {
        if net.epoch != 0 {
            // 旧连接因背压暂存的输入不能交给新角色。
            queue.clear();
        }
        reconnected_in_world = net.epoch != 0 && epoch != 0;
        if reconnected_in_world {
            saved_chat = Some((
                std::mem::take(&mut net.logs),
                net.arrivals,
                net.seen_info,
            ));
        } else {
            prev_actor = None;
        }
        link.set_applied_peers_rev(epoch, 0);
        let (predict, peer_timeline) = (net.predict, net.peer_timeline);
        *net = Network {
            epoch,
            active_actor: prev_actor,
            predict,
            peer_timeline,
            ..default()
        };
        if !reconnected_in_world {
            *travel = default();
            *panels = default();
            *menu = default();
            **pilot = default();
        }
    }
    if epoch == 0 {
        link.set_applied_peers_rev(0, 0);
        for (entity, _) in &others {
            cmd.entity(entity).despawn();
        }
        return;
    }
    let Some((tick, ack, mut peers_rev, frame)) = frames.pop_back() else {
        return;
    };
    if tick <= net.server_tick {
        return;
    }
    let now = env.real.elapsed_secs_f64();
    for (mid_tick, _, mid_rev, mid_frame) in frames {
        if mid_tick <= net.server_tick || mid_tick >= tick {
            continue;
        }
        let (mid_profile, _, _, _, mid_nearby, mid_mobs, mid_social) = *mid_frame;
        let mid_same_line = net.social.line == mid_social.line;
        if net.synced && mid_same_line {
            net.motion.push(&mid_mobs, mid_tick, now, true);
        }
        if net.peer_timeline
            && mid_same_line
            && let Some(unpacked) = mid_nearby.unpack(mid_profile.id)
        {
            let existing: std::collections::HashMap<_, _> =
                others.iter().map(|(e, o)| (o.id, e)).collect();
            let distinct = unpacked.iter().any(|(id, _, ph, ..)| match existing.get(id) {
                Some(&entity) => others
                    .get(entity)
                    .ok()
                    .is_none_or(|(_, other)| !other.timeline.is_reused_block(ph)),
                None => true,
            });
            net.peer_clock.observe(mid_tick, now, distinct, mid_same_line);
            let render_tick = net.peer_clock.render_tick();
            for (id, _, ph, ..) in unpacked {
                if let Some(&entity) = existing.get(&id)
                    && let Ok((_, mut other)) = others.get_mut(entity)
                {
                    let vis = other.hero.display_feet(1.);
                    other
                        .timeline
                        .push(mid_tick, ph, mid_same_line, vis, render_tick);
                }
            }
            if mid_rev != 0 {
                peers_rev = peers_rev.max(mid_rev);
            }
        }
    }
    let stats = &mut net.diagnostics;
    if let Some(last) = stats.arrival.replace(now) {
        stats.max_gap_ms = stats.max_gap_ms.max((now - last) * 1000.);
    }
    let prev_server_tick = net.server_tick;
    net.server_tick = tick;
    let (profile, mut visit, mut hero, journal, nearby, mobs, social) = *frame;
    net.active_actor = Some(profile.id);
    if reconnected_in_world {
        if prev_actor == Some(profile.id) {
            if let Some((logs, arrivals, seen_info)) = saved_chat {
                net.logs = logs;
                net.arrivals = arrivals;
                net.seen_info = seen_info;
            }
            if pilot.enabled()
                && (hero.combat.life <= 0
                    || social.hosting
                    || !matches!(visit.scene, crate::scene::Scene::Field(_)))
            {
                **pilot = default();
            }
            panels.notify("已自动重新连接至江湖".into());
        } else {
            *travel = default();
            *panels = default();
            *menu = default();
            **pilot = default();
        }
    }
    let reused_peers = matches!(nearby, Crowd::Reused);
    let nearby = if reused_peers {
        None
    } else if let Some(unpacked) = nearby.unpack(profile.id) {
        Some(unpacked)
    } else {
        warn!("Peer crowd block rejected at tick {tick}");
        link.set_applied_peers_rev(epoch, 0);
        None
    };
    let same_line = net.social.line == social.line;
    let ack_tick = social.ack_tick;
    let hosting = social.hosting;
    if social.proposal.is_some() && net.social.proposal.is_none() {
        panels.notify("秘境准备 · 请在右侧邀请框确认".into());
    }
    if let Some(message) = social.messages.back()
        && net.social.messages.back() != Some(message)
        && !message.starts_with('〔')
    {
        panels.notify(message.clone());
    }
    net.ledger = profile.endgame;
    if let Some(message) = net.ingest(&social, &journal, settings.notifications) {
        panels.queue_online(message);
    }
    net.social = social;
    let (mut c, mut h, mut v, mut p, mut b, mut q, mut j) = local.into_inner();
    if v.scene != visit.scene && matches!(visit.scene, crate::scene::Scene::Trial(..)) {
        *panels = default();
    }
    let same_actor_scene = c.id == profile.id && v.scene == visit.scene;
    if !same_actor_scene || !same_line {
        link.set_applied_peers_rev(epoch, 0);
    }
    if same_actor_scene {
        visit.map = v.map;
        visit.reading &= !v.map && !panels.blocks();
    }
    let continuous =
        net.synced && same_actor_scene && same_line && hero.placement == net.server_placement;
    let autoplay = hosting || pilot.enabled();
    let can_predict = net.predict && continuous && hero.combat.life > 0 && !autoplay;
    travel.discovery = profile.discovery;
    *c = Character {
        id: profile.id,
        name: profile.name,
        school: profile.school,
        weapon: profile.weapon,
        inn: profile.inn,
    };
    *v = visit;
    *p = profile.progress;
    *b = profile.bag;
    *q = profile.quests;
    *j = journal;
    if let Some((seq, effect)) = j.receipt.take()
        && seq > net.receipt
    {
        net.receipt = seq;
        if let Some((expected, before)) = net.waiting
            && seq >= expected
        {
            net.waiting = None;
            if seq == expected {
                pilot.restocked(
                    before.saturating_sub(b.gold),
                    effect.as_ref().err().map(String::as_str),
                );
            } else {
                crate::panels::apply_effect(&mut panels, &c, &mut v, &p, effect);
            }
        } else {
            crate::panels::apply_effect(&mut panels, &c, &mut v, &p, effect);
        }
    }
    if let Some((notice_tick, text)) = j.notice.take()
        && notice_tick > net.notice
    {
        net.notice = notice_tick;
        panels.notify(text);
    }
    let scene = v.scene;
    {
        let arena = arenas.get_mut(scene);
        if continuous && autoplay && h.combat.life > 0 {
            net.motion.begin_local(&h);
        }
        net.motion.push(&mobs, tick, now, continuous);
        if autoplay && hero.combat.life > 0 {
            net.motion.push_local(&hero);
        } else {
            net.motion.clear_local();
        }
        arena.mobs = mobs;
        arena.pictures = std::mem::take(&mut net.social.flights);
        arena.salvos = std::mem::take(&mut net.social.salvos);
        arena.trial = net.social.run.take();
    }
    arenas.retain_occupied(|s| s == scene);
    net.server_placement = hero.placement;
    net.synced = true;
    if !can_predict || net.history.len() >= PREDICT_LIMIT {
        let overflow = can_predict && net.history.len() >= PREDICT_LIMIT;
        net.history.clear();
        net.staged_inputs.clear();
        net.acked_seq = net.intent_seq.min(ack);
        net.acked_ticks = 0;
        if overflow {
            let err = hero.reconcile_predicted(&h, env.fixed.overstep_fraction());
            net.last_error = err;
            net.diagnostics.peak = net.diagnostics.peak.max(err);
            if err >= crate::movement::SNAP_DISTANCE {
                net.corrections += 1;
            }
        } else if !autoplay && !net.predict && continuous {
            hero.reconcile(&h);
        }
        *h = hero;
    } else {
        if net.intent_seq == 0
            && net
                .history
                .iter()
                .all(|t| t.seq == 0 && t.actions.is_empty())
        {
            net.history.clear();
        } else {
            // An ACK can land inside a step containing several render frames.
            // Retire earlier steps, but keep this step for its unconfirmed inputs.
            let target_seq = net
                .history
                .iter()
                .flat_map(|t| std::iter::once(t.seq).chain(t.actions.iter().map(|a| a.0)))
                .filter(|&seq| seq <= ack)
                .fold(net.acked_seq, u32::max);
            if target_seq > 0 {
                while net
                    .history
                    .front()
                    .is_some_and(|t| t.seq == 0 && t.actions.is_empty())
                {
                    net.history.pop_front();
                }
                let confirmed_change = net
                    .history
                    .iter()
                    .any(|t| t.state_changed && t.actions.iter().any(|(seq, _)| *seq <= ack));
                if confirmed_change {
                    while net.history.front().is_some_and(|t| t.seq < target_seq) {
                        net.history.pop_front();
                    }
                    let switched = target_seq != net.acked_seq;
                    if switched {
                        net.acked_seq = target_seq;
                        net.acked_ticks = 0;
                    }
                    let total = if ack_tick > 0 && tick >= ack_tick {
                        tick - ack_tick + 1
                    } else if switched {
                        1
                    } else {
                        net.acked_ticks + tick.saturating_sub(prev_server_tick)
                    };
                    let mut drop_now = total.saturating_sub(net.acked_ticks);
                    while drop_now > 0
                        && net
                            .history
                            .front()
                            .is_some_and(|t| t.seq == target_seq || !t.state_changed)
                    {
                        net.history.pop_front();
                        drop_now -= 1;
                    }
                    net.acked_ticks = total;
                } else {
                    // Pure continuation / keepalive stream: retire by exact
                    // server tick progress without snapping to a jittered
                    // keepalive's arrival tick, and never cross an unconfirmed
                    // state change.
                    let mut drop_now = tick.saturating_sub(prev_server_tick);
                    let mut dropped = 0u64;
                    while drop_now > 0 && net.history.front().is_some_and(|t| !t.state_changed) {
                        net.history.pop_front();
                        drop_now -= 1;
                        dropped += 1;
                    }
                    net.acked_seq = target_seq;
                    net.acked_ticks = net.acked_ticks.saturating_add(dropped);
                }
            }
        }
        net.staged_inputs.retain(|(seq, _, _)| *seq > ack);
        let mut replayed = hero;
        let scene_arena = arenas.get(scene);
        for pt in &net.history {
            for (seq, act) in &pt.actions {
                if *seq <= ack {
                    continue;
                }
                apply_predicted_input(&mut replayed, &v, &c, act, scene_arena);
            }
            replayed.step_predicted(&c, &v, &p, &scene_arena.mobs, &env.slide, &env.fixed);
        }
        let err = replayed.reconcile_predicted(&h, env.fixed.overstep_fraction());
        net.last_error = err;
        net.diagnostics.peak = net.diagnostics.peak.max(err);
        if ack_tick > 0 {
            net.diagnostics.ack_age = net.diagnostics.ack_age.max(tick.saturating_sub(ack_tick));
        }
        if err >= crate::movement::SNAP_DISTANCE {
            debug!(
                "movement snap tick={tick} ack={ack} input_age={} history={} error={err:.3} previous_tick={prev_server_tick}",
                tick.saturating_sub(ack_tick),
                net.history.len()
            );
            net.corrections += 1;
        }
        *h = replayed;
    }
    let Some(nearby) = nearby else {
        if net.peer_timeline && same_actor_scene && same_line {
            net.peer_clock
                .observe(tick, env.real.elapsed_secs_f64(), false, same_line);
        }
        return;
    };
    let mut existing: std::collections::HashMap<_, _> =
        others.iter().map(|(e, o)| (o.id, e)).collect();
    if net.peer_timeline {
        let distinct_peer_step = nearby.iter().any(|(id, _, h, ..)| match existing.get(id) {
            Some(&entity) => others
                .get(entity)
                .ok()
                .is_none_or(|(_, other)| !other.timeline.is_reused_block(h)),
            None => true,
        });
        net.peer_clock.observe(
            tick,
            env.real.elapsed_secs_f64(),
            distinct_peer_step,
            same_line,
        );
    }
    let render_tick = net.peer_clock.render_tick();
    for (id, name, hero, progress, tassel, ornament) in nearby {
        if let Some(entity) = existing.remove(&id)
            && let Ok((_, mut other)) = others.get_mut(entity)
        {
            if net.peer_timeline {
                let current_visible = other.hero.display_feet(1.);
                other
                    .timeline
                    .push(tick, hero, same_line, current_visible, render_tick);
                other.progress = progress;
                other.tassel = tassel;
                other.ornament = ornament;
            } else {
                let mut next = Other {
                    id,
                    hero,
                    progress,
                    tassel,
                    ornament,
                    timeline: PeerTimeline::default(),
                };
                if same_line {
                    next.hero.reconcile_peer(&other.hero);
                }
                *other = next;
            }
            continue;
        }
        let mut timeline = PeerTimeline::default();
        if net.peer_timeline {
            timeline.push(tick, hero.clone(), same_line, hero.feet(1.), render_tick);
        }
        let mut next = Other {
            id,
            hero,
            progress,
            tassel,
            ornament,
            timeline,
        };
        if net.peer_timeline {
            next.timeline.sample_into(&mut next.hero, render_tick, 0.);
        }
        let owner = crate::view::remote(&mut cmd, &assets, next);
        cmd.spawn((
            Label(owner),
            bevy::ui::RelativeCursorPosition::default(),
            Text::new(name),
            TextLayout::justify(Justify::Center),
            TextFont::from_font_size(15.).with_font(ink.body.clone()),
            TextColor(Color::srgb_u8(255, 222, 151)),
            BackgroundColor(Color::srgba_u8(6, 29, 37, 210)),
            bevy::ui::FocusPolicy::Pass,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: px(0.),
                top: px(0.),
                width: px(132),
                ..default()
            },
        ));
    }
    for entity in existing.into_values() {
        cmd.entity(entity).despawn();
    }
    if peers_rev != 0 && same_line {
        link.set_applied_peers_rev(epoch, peers_rev);
    }
}
fn labels(
    mut cmd: Commands,
    people: Query<&Other>,
    mut labels: Query<(Entity, &Label, &mut Node, &mut UiTransform)>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::view::WorldCamera>>,
    visit: Single<&Visit, With<LocalPlayer>>,
) {
    let project = crate::nameplates::projector(camera.0, camera.1);
    let unit = camera
        .0
        .logical_viewport_size()
        .map_or(1., crate::hud::scale)
        .max(0.82);
    for (e, id, mut node, mut offset) in &mut labels {
        let Ok(peer) = people.get(id.0) else {
            cmd.entity(e).despawn();
            continue;
        };
        let point = peer.hero.display_feet(1.) + Vec3::Y * 2.2;
        if !visit.map
            && let Some(pos) = project(point)
        {
            // Preserve absolute anchoring without invalidating UI layout
            // for every moving nameplate on every render frame.
            offset.set_if_neq(UiTransform {
                scale: Vec2::splat(unit),
                ..UiTransform::from_xy(px(pos.x - 66.), px(pos.y - 9. * (1. + unit)))
            });
            if node.display != Display::Flex {
                node.display = Display::Flex;
            }
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }
}

#[derive(Default)]
struct Diagnostics {
    arrival: Option<f64>,
    max_gap_ms: f64,
    peak: f32,
    ack_age: u64,
    last_snaps: u64,
}
impl Network {
    pub(crate) fn report_motion(&mut self) {
        let d = &mut self.diagnostics;
        eprintln!(
            "online line={} hard_snaps={} max_error={:.3} max_snapshot_gap_ms={:.1} max_ack_age_ticks={} mob_buffer_ms={:.1}",
            self.social.line,
            self.corrections.saturating_sub(d.last_snaps),
            d.peak,
            d.max_gap_ms,
            d.ack_age,
            self.motion.buffer_ms()
        );
        *d = Diagnostics {
            arrival: d.arrival,
            last_snaps: self.corrections,
            ..default()
        };
    }
    pub(crate) fn line(&self) -> u16 {
        self.social.line
    }
    pub(crate) fn party_len(&self) -> usize {
        if self.epoch == 0 || self.social.line == 0 {
            0
        } else {
            self.social.party.len()
        }
    }
    pub(crate) fn party_mates(&self) -> &[PartyMate] {
        &self.mates
    }
    pub(crate) fn warp_to(&mut self, target_id: u64, pilot: &mut crate::auto::Pilot) {
        if pilot.enabled() {
            pilot.stop("传送至队友，已停止挂机");
        }
        self.operations
            .push(Operation::Social(Social::Warp(target_id)));
    }
    fn sample_and_send_intent(
        &mut self,
        link: &Bridge,
        queue: &mut InputQueue,
        pilot_enabled: bool,
        now: f64,
    ) -> Option<(crate::input::Actions, bool)> {
        link.try_send(self.epoch, || {
            let hold = queue.between_samples() && pilot_enabled && !self.restock_pending();
            let mut a = queue.drain_online();
            let mut intent = Intent::sample(a, self.epoch, self.sequence + 1);
            // A 120 Hz rendering frame need not contain a 60 Hz pilot tick.
            // Retain held controls only. Never repeat an edge.
            if hold {
                (intent.axis, intent.held) = self.previous;
                a.direction = vec2(intent.axis[0] as f32, intent.axis[1] as f32);
                for (n, slot) in a.slots.iter_mut().enumerate() {
                    slot.held = intent.held & (1 << n) != 0;
                }
            }
            let sample = (intent.axis, intent.held);
            let changed = self.previous != sample
                || intent.pressed != 0
                || intent.released != 0
                || intent.cancel
                || a.jump
                || a.medicine
                || a.travel.is_some();
            let refresh = sample != ([0, 0], 0) && now - self.last >= KEEPALIVE_SECS;
            if changed || refresh {
                self.previous = sample;
                self.last = now;
                self.sequence = intent.sequence;
                self.intent_seq = intent.sequence;
                return Some((
                    serde_json::to_string(&Request::Intent(intent)).unwrap(),
                    (a, changed),
                ));
            }
            None
        })
    }

    fn send_keepalive(&mut self, link: &Bridge, now: f64) -> Option<crate::input::Actions> {
        link.try_send(self.epoch, || {
            let (axis, held) = self.previous;
            self.sequence += 1;
            self.intent_seq = self.sequence;
            self.last = now;
            let intent = Intent {
                version: protocol::VERSION,
                epoch: self.epoch,
                sequence: self.sequence,
                axis,
                pressed: 0,
                released: 0,
                cancel: false,
                held,
                jump: false,
                medicine: false,
                travel: None,
            };
            Some((
                serde_json::to_string(&Request::Intent(intent)).unwrap(),
                crate::input::Actions {
                    direction: vec2(axis[0] as f32, axis[1] as f32),
                    slots: std::array::from_fn(|n| crate::input::SlotInput {
                        pressed: false,
                        held: held & (1 << n) != 0,
                    }),
                    ..default()
                },
            ))
        })
    }
}

type PredictActor<'a> = (
    &'a Character,
    &'a Visit,
    &'a mut Hero,
    &'a Progress,
    &'a crate::auto::Pilot,
);

#[allow(clippy::too_many_arguments)]
fn predict_step(
    mut net: ResMut<Network>,
    link: Res<Bridge>,
    mut queue: ResMut<InputQueue>,
    arenas: Res<Arenas>,
    local: Single<PredictActor, With<LocalPlayer>>,
    slide: avian3d::prelude::MoveAndSlide,
    fixed_time: Res<Time<Fixed>>,
    real_time: Res<Time<Real>>,
) {
    let (character, visit, mut hero, progress, pilot) = local.into_inner();
    if !net.predict || net.epoch == 0 || !net.synced || net.social.hosting || pilot.enabled() {
        return;
    }
    let now = real_time.elapsed_secs_f64();
    hero.resume_prediction();
    let staged = std::mem::take(&mut net.staged_inputs);
    let mut state_changed = staged.iter().any(|(_, _, changed)| *changed);
    let mut tick_actions: Vec<SequencedAction> =
        staged.into_iter().map(|(seq, a, _)| (seq, a)).collect();
    let mut hold_fallback = None;
    if !queue.between_samples() {
        if let Some((a, changed)) = net.sample_and_send_intent(&link, &mut queue, false, now) {
            state_changed |= changed;
            tick_actions.push((net.intent_seq, a));
        } else {
            hold_fallback = queue.peek_continuous();
        }
    } else if net.previous != ([0, 0], 0)
        && now - net.last >= KEEPALIVE_SECS
        && let Some(a) = net.send_keepalive(&link, now)
    {
        tick_actions.push((net.intent_seq, a));
    }
    let arena = arenas.get(visit.scene);
    for (_, a) in &tick_actions {
        apply_predicted_input(&mut hero, visit, character, a, arena);
    }
    if let Some(hold_only) = &hold_fallback {
        apply_predicted_input(&mut hero, visit, character, hold_only, arena);
    }
    hero.step_predicted(character, visit, progress, &arena.mobs, &slide, &fixed_time);
    let seq = net.intent_seq;
    net.history.push_back(PredictedTick {
        seq,
        actions: tick_actions,
        state_changed,
    });
    if net.history.len() > PREDICT_LIMIT {
        net.history.pop_front();
    }
}

fn transmit(
    mut net: ResMut<Network>,
    link: Res<Bridge>,
    mut queue: ResMut<InputQueue>,
    pilot: Single<&crate::auto::Pilot, With<LocalPlayer>>,
    time: Res<Time<Real>>,
) {
    if std::mem::take(&mut net.leaving) {
        net.history.clear();
        net.staged_inputs.clear();
        link.leave();
        return;
    }
    let epoch = net.epoch;
    if epoch == 0 {
        net.operations.clear();
        net.history.clear();
        net.staged_inputs.clear();
        return;
    }
    let now = time.elapsed_secs_f64();
    let predicting = net.predict && net.synced && !net.social.hosting && !pilot.enabled();
    if predicting {
        if !queue.between_samples() {
            if let Some((a, changed)) = net.sample_and_send_intent(&link, &mut queue, false, now) {
                let seq = net.intent_seq;
                net.staged_inputs.push((seq, a, changed));
            }
        } else if net.previous != ([0, 0], 0)
            && now - net.last >= KEEPALIVE_SECS
            && let Some(a) = net.send_keepalive(&link, now)
        {
            let seq = net.intent_seq;
            net.staged_inputs.push((seq, a, false));
        }
    } else {
        net.sample_and_send_intent(&link, &mut queue, pilot.enabled(), now);
    }
    // 只移除已入队的前缀。补给回执绑定实际入队时的序号，不能预估。
    let send = |op: &Operation, sequence| {
        link.try_send(epoch, || {
            let request = Request::Operation {
                epoch,
                sequence,
                data: serde_json::to_string(op).unwrap(),
            };
            Some((serde_json::to_string(&request).unwrap(), ()))
        })
        .is_some()
    };
    let mut sent = 0;
    for op in &net.operations {
        if !send(op, net.sequence + sent + 1) {
            break;
        }
        sent += 1;
    }
    net.sequence += sent;
    net.operations.drain(..sent as usize);
    if net.operations.is_empty()
        && let Some((order, before)) = &net.refill
        && send(&Operation::Order(order.clone()), net.sequence + 1)
    {
        let before = *before;
        net.sequence += 1;
        net.waiting = Some((net.sequence, before));
        net.refill = None;
    }
}

/// Render the actual social UI with a disposable local roster and no socket.
#[cfg(debug_assertions)]
pub(crate) fn preview(app: &mut App) {
    let mut net = Network {
        epoch: 1,
        ..default()
    };
    net.social.line = 1;
    net.social.invite = Some((2, "归云客".into()));
    net.social
        .roster
        .contacts
        .push(("归云客".into(), "待确认".into()));
    net.logs[1].push_back("〔世界〕归云客  青竹林有人一起练剑吗？".into());
    net.logs[1].push_back("〔世界〕山月  在渡口等你。".into());
    net.logs[3].push_back("〔私聊〕长亭  组队吗？".into());
    net.arrivals = [0, 2, 0, 1, 0, 0];
    if std::env::args().any(|a| a == "--presence-preview") {
        net.synced = true;
        net.social
            .roster
            .contacts
            .push(("山月".into(), "离线".into()));
        app.add_systems(PreUpdate, preview_arrival);
    }
    app.insert_resource(net);
    hall::install(app);
    hall::preview_panel(app);
}

#[cfg(debug_assertions)]
fn preview_arrival(
    mut frame: Local<u32>,
    mut net: ResMut<Network>,
    settings: Res<crate::settings::Settings>,
    mut panels: ResMut<crate::panels::Panels>,
) {
    *frame += 1;
    if *frame == 100 {
        let mut next = Community {
            roster: net.social.roster.clone(),
            ..default()
        };
        let Some((_, state)) = next
            .roster
            .contacts
            .iter_mut()
            .find(|(name, _)| name == "山月")
        else {
            return;
        };
        *state = "在线".into();
        if let Some(message) = net.ingest(&next, &Journal::default(), settings.notifications) {
            panels.queue_online(message);
        }
        net.social.roster = next.roster;
    }
}
