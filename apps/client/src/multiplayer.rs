//! Online presentation uses the local game's ECS components and HUD.
use crate::{
    inventory::{Filter, Item},
    services::Order,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
pub(crate) enum Operation {
    Challenge(Challenge),
    Social(Social),
    Order(Order),
    Waypoint(crate::scene::Scene),
    Options {
        filter: Filter,
        locked: BTreeSet<Item>,
        quick: Item,
        auto: u8,
        sort: bool,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Challenge {
    Enter(crate::endgame::Trial, bool),
    Cycle(bool),
    Claim,
}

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
    id: CharacterId,
    pub hero: Hero,
    pub progress: Progress,
    pub tassel: bool,
    pub ornament: Option<crate::endgame::Honor>,
}
#[derive(Component)]
struct Label(CharacterId);
#[derive(Resource, Default)]
pub(crate) struct Network {
    pub ledger: crate::endgame::Ledger,
    social: Community,
    show_host: bool,
    logs: [std::collections::VecDeque<String>; 6],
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
}

use crate::native_online::Bridge;

mod hall;
mod market;
pub fn install(app: &mut App) {
    hall::install(app);
    app.insert_resource(Time::<Fixed>::from_hz(game_core::TICK_HZ.into()))
        .init_resource::<Network>()
        .init_resource::<InputQueue>()
        .init_resource::<Arenas>()
        .add_systems(Startup, crate::endgame::colliders)
        .add_systems(
            PreUpdate,
            (receive, animate)
                .chain()
                .before(crate::settings::MenuInput),
        )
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
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Crowd {
    Packed(String),
    Local(Vec<Peer>),
}
impl Crowd {
    fn unpack(self, me: CharacterId) -> Option<Vec<Peer>> {
        use base64::Engine;
        match self {
            Self::Local(v) => Some(v),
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
    mut pilot: Single<&mut crate::auto::Pilot, With<LocalPlayer>>,
    mut others: Query<(Entity, &mut Other)>,
    assets: Res<AssetServer>,
    ink: Res<crate::hud::Ink>,
) {
    let (epoch, wire) = link.frame();
    if net.epoch != epoch {
        *net = Network { epoch, ..default() };
        *travel = default();
        *panels = default();
        *menu = default();
        **pilot = default();
    }
    if epoch == 0 {
        for (entity, _) in &others {
            cmd.entity(entity).despawn();
        }
        return;
    }
    if wire.is_empty() {
        return;
    }
    let (profile, mut visit, mut hero, journal, nearby, mobs, social) =
        match serde_json::from_str::<Snapshot>(&wire) {
            Ok(value) => value,
            Err(e) => {
                error!("World frame rejected: {e}");
                return;
            }
        };
    let Some(nearby) = nearby.unpack(profile.id) else {
        return;
    };
    let same_line = net.social.line == social.line;
    if social.proposal.is_some() && net.social.proposal.is_none() {
        panels.notify("秘境准备 · 按 Enter 打开江湖确认".into());
    }
    if let Some(message) = social.messages.back()
        && net.social.messages.back() != Some(message)
        && !message.starts_with('〔')
    {
        panels.notify(message.clone());
    }
    net.ledger = profile.endgame;
    net.ingest(&social, &journal);
    net.social = social;
    let (mut c, mut h, mut v, mut p, mut b, mut q, mut j) = local.into_inner();
    if v.scene != visit.scene && matches!(visit.scene, crate::scene::Scene::Trial(..)) {
        *panels = default();
    }
    if c.id == profile.id && v.scene == visit.scene {
        if same_line {
            hero.reconcile(&h);
        }
        visit.map = v.map;
        visit.reading &= !v.map && !panels.blocks();
    }
    travel.discovery = profile.discovery;
    *c = Character {
        id: profile.id,
        name: profile.name,
        school: profile.school,
        weapon: profile.weapon,
        inn: profile.inn,
    };
    *v = visit;
    *h = hero;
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
    if let Some((tick, text)) = j.notice.take()
        && tick > net.notice
    {
        net.notice = tick;
        panels.notify(text);
    }
    let scene = v.scene;
    let arena = arenas.get_mut(scene);
    arena.mobs = mobs;
    arena.trial = net.social.run.take();
    arenas.retain_occupied(|s| s == scene);
    for (entity, other) in &others {
        if !nearby.iter().any(|(id, ..)| *id == other.id) {
            cmd.entity(entity).despawn();
        }
    }
    for (id, name, hero, progress, tassel, ornament) in nearby {
        let mut next = Other {
            id,
            hero,
            progress,
            tassel,
            ornament,
        };
        if let Some((_, mut other)) = others.iter_mut().find(|(_, o)| o.id == id) {
            if same_line {
                next.hero.reconcile(&other.hero);
            }
            *other = next;
            continue;
        }
        crate::view::remote(&mut cmd, &assets, next);
        cmd.spawn((
            Label(id),
            Text::new(name),
            TextLayout::justify(Justify::Center),
            TextFont::from_font_size(15.).with_font(ink.body.clone()),
            TextColor(Color::srgb_u8(255, 222, 151)),
            BackgroundColor(Color::srgba_u8(6, 29, 37, 210)),
            bevy::ui::FocusPolicy::Pass,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                width: px(132),
                ..default()
            },
        ));
    }
}
fn labels(
    mut cmd: Commands,
    people: Query<&Other>,
    mut labels: Query<(Entity, &Label, &mut Node)>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::view::WorldCamera>>,
    visit: Single<&Visit, With<LocalPlayer>>,
) {
    for (e, id, mut node) in &mut labels {
        let Some(peer) = people.iter().find(|other| other.id == id.0) else {
            cmd.entity(e).despawn();
            continue;
        };
        let point = peer.hero.display_feet(1.) + Vec3::Y * 2.2;
        if !visit.map
            && let Ok(pos) = camera.0.world_to_viewport(camera.1, point)
        {
            node.display = Display::Flex;
            node.left = px(pos.x - 66.);
            node.top = px(pos.y - 18.);
        } else {
            node.display = Display::None;
        }
    }
}

fn transmit(
    mut net: ResMut<Network>,
    link: Res<Bridge>,
    mut queue: ResMut<InputQueue>,
    pilot: Single<&crate::auto::Pilot, With<LocalPlayer>>,
    time: Res<Time<Real>>,
) {
    let hold = queue.between_samples() && pilot.enabled() && !net.restock_pending();
    let a = queue.drain_online();
    if std::mem::take(&mut net.leaving) {
        link.leave();
        return;
    }
    let epoch = net.epoch;
    if epoch == 0 {
        net.operations.clear();
        return;
    }
    let now = time.elapsed_secs_f64();
    let mut intent = Intent::sample(a, epoch, net.sequence + 1);
    // A 120 Hz rendering frame need not contain a 60 Hz pilot tick.
    // Retain held controls only. Never repeat an edge.
    if hold {
        (intent.axis, intent.held) = net.previous;
    }
    let sample = (intent.axis, intent.held);
    let refresh = sample != ([0, 0], 0) && now - net.last >= 0.08;
    if net.previous != sample
        || refresh
        || intent.pressed != 0
        || a.jump
        || a.medicine
        || a.travel.is_some()
    {
        net.previous = sample;
        net.last = now;
        net.sequence = intent.sequence;
        link.send(serde_json::to_string(&Request::Intent(intent)).unwrap());
    }
    if let Some((order, before)) = net.refill.take() {
        net.operations.push(Operation::Order(order));
        net.waiting = Some((net.sequence + net.operations.len() as u32, before));
    }
    for op in std::mem::take(&mut net.operations) {
        net.sequence += 1;
        let request = Request::Operation {
            epoch,
            sequence: net.sequence,
            data: serde_json::to_string(&op).unwrap(),
        };
        link.send(serde_json::to_string(&request).unwrap());
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub(crate) enum Social {
    Market(u64, game_core::economy::Action),
    Browse(usize),
    Host(bool),
    Raid,
    Directory(game_core::community::Action, String),
    Propose(crate::endgame::Trial),
    Ready(u64, bool),
    Line(u16),
    Invite(String),
    Accept,
    Reject,
    Leave,
    Lead(String),
    Disband,
    Block(String),
    Say(Channel, String),
}
#[derive(Serialize, Deserialize, Clone, Default)]
pub(crate) enum Channel {
    #[default]
    Nearby,
    World,
    Guild,
    Team,
    Direct(String),
}
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Community {
    #[serde(default)]
    pub serial: u64,
    #[serde(default)]
    pub nonce: u64,
    #[serde(default)]
    pub market: String,
    #[serde(default)]
    pub hosting: bool,
    #[serde(default)]
    pub remaining: u64,
    #[serde(default)]
    pub report: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<crate::endgame::Run>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<(u64, crate::endgame::Trial, bool)>,
    pub line: u16,
    pub name: String,
    #[serde(default, skip_serializing_if = "game_core::community::Roster::empty")]
    pub roster: game_core::community::Roster,
    pub party: Vec<(u64, String)>,
    pub invite: Option<(u64, String)>,
    pub messages: std::collections::VecDeque<String>,
    #[serde(skip)]
    pub next_change: u64,
    #[serde(skip)]
    pub next_chat: u64,
    #[serde(skip)]
    pub expires: u64,
}
impl Community {
    pub fn note(&mut self, s: &str) {
        self.serial = self.serial.saturating_add(1);
        if self.messages.len() >= 12 {
            self.messages.pop_front();
        }
        self.messages.push_back(s.into());
    }
}
#[cfg(test)]
pub(crate) fn peer_count(data: &str) -> usize {
    let (p, _, _, _, crowd, _, _) = serde_json::from_str::<Snapshot>(data).unwrap();
    crowd.unpack(p.id).unwrap().len()
}

fn animate(
    time: Res<Time<Real>>,
    net: Res<Network>,
    mut local: Single<&mut Hero, With<LocalPlayer>>,
    mut peers: Query<&mut Other>,
) {
    if net.epoch == 0 {
        return;
    }
    let [x, z] = net.previous.0;
    let dir = vec2(x as f32, z as f32).normalize_or_zero();
    local.animate_network(time.delta_secs(), Some(dir));
    for mut peer in &mut peers {
        peer.hero.animate_network(time.delta_secs(), None);
    }
}

impl Network {
    pub fn restock_pending(&self) -> bool {
        self.refill.is_some() || self.waiting.is_some()
    }
    pub fn restock(&mut self, order: Order, gold: u64) {
        self.refill = Some((order, gold));
    }
}

impl Network {
    fn ingest(&mut self, s: &Community, j: &Journal) {
        if self.social.party.first() != s.party.first() {
            self.logs[2].clear()
        }
        if self.social.roster.guild != s.roster.guild {
            self.logs[4].clear()
        }
        let count = if s.serial < self.social.serial {
            s.serial
        } else {
            s.serial - self.social.serial
        };
        for line in s.messages.iter().rev().take(count as usize).rev() {
            let Some(channel) = ["〔附近", "〔世界", "〔队伍", "〔私聊", "〔公会"]
                .iter()
                .position(|tag| line.starts_with(tag))
            else {
                continue;
            };
            if channel == 2 && s.party.is_empty() {
                continue;
            }
            self.logs[channel].push_back(line.clone());
        }
        let count = if j.serial < self.seen_info {
            j.serial
        } else {
            j.serial - self.seen_info
        };
        self.logs[5].extend(j.lines.iter().rev().take(count as usize).rev().cloned());
        self.seen_info = j.serial;
        for log in &mut self.logs {
            while log.len() > 100 {
                log.pop_front();
            }
        }
    }
    pub(crate) fn hosting_panel(&mut self) {
        self.show_host = true;
    }
}

#[test]
fn channel_buffers_never_duplicate_repeated_snapshots() {
    let mut n = Network::default();
    let mut s = Community::default();
    let mut j = Journal::default();
    s.note("〔世界〕行者  出发");
    j.note("金币 +5".into());
    n.ingest(&s, &j);
    n.social = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    n.ingest(&s, &j);
    assert_eq!(n.logs[1].len(), 1);
    assert!(n.logs[2].is_empty());
    j.note("金币 +5".into());
    n.ingest(&s, &j);
    assert_eq!(n.logs[5].len(), 2);
}
