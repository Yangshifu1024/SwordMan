const PEER_BUFFER_DEFAULT: f32 = 0.075;
const PEER_BUFFER_MIN: f32 = 0.060;
const PEER_BUFFER_MAX: f32 = 0.200;
const PEER_EXTRAPOLATE_MAX: f32 = 0.100;

pub(crate) struct PeerClock {
    initialized: bool,
    est_tick: f64,
    pub(crate) buffer_secs: f32,
    target_buffer_secs: f32,
    last_peer_arrival: Option<f64>,
    intervals: std::collections::VecDeque<f32>,
}

impl Default for PeerClock {
    fn default() -> Self {
        Self {
            initialized: false,
            est_tick: 0.,
            buffer_secs: PEER_BUFFER_DEFAULT,
            target_buffer_secs: PEER_BUFFER_DEFAULT,
            last_peer_arrival: None,
            intervals: std::collections::VecDeque::new(),
        }
    }
}

impl PeerClock {
    fn observe(&mut self, tick: u64, now: f64, distinct_peer_step: bool, same_line: bool) {
        if !self.initialized || !same_line || (tick as f64 - self.est_tick).abs() > 30. {
            self.initialized = true;
            self.est_tick = tick as f64;
            self.last_peer_arrival = Some(now);
            if !same_line {
                self.intervals.clear();
                self.buffer_secs = PEER_BUFFER_DEFAULT;
                self.target_buffer_secs = PEER_BUFFER_DEFAULT;
            }
            return;
        }
        let drift = tick as f64 - self.est_tick;
        self.est_tick += drift * if drift > 0. { 0.25 } else { 0.05 };
        if distinct_peer_step {
            if let Some(prev) = self.last_peer_arrival {
                let dt = (now - prev) as f32;
                if (0.015..=0.50).contains(&dt) {
                    if self.intervals.len() == 32 {
                        self.intervals.pop_front();
                    }
                    self.intervals.push_back(dt);
                    if self.intervals.len() >= 4 {
                        let mut sorted: Vec<f32> = self.intervals.iter().copied().collect();
                        sorted.sort_unstable_by(f32::total_cmp);
                        let p95 = sorted[(sorted.len() * 95).div_ceil(100) - 1];
                        self.target_buffer_secs =
                            (p95 * 1.15).clamp(PEER_BUFFER_MIN, PEER_BUFFER_MAX);
                    }
                }
            }
            self.last_peer_arrival = Some(now);
        }
    }

    fn advance(&mut self, dt: f32) {
        if !self.initialized {
            return;
        }
        self.est_tick += f64::from(dt) * f64::from(game_core::TICK_HZ);
        let rate = if self.target_buffer_secs > self.buffer_secs {
            8.
        } else {
            1.5
        };
        self.buffer_secs +=
            (self.target_buffer_secs - self.buffer_secs) * (1. - (-rate * dt).exp());
        self.buffer_secs = self.buffer_secs.clamp(PEER_BUFFER_MIN, PEER_BUFFER_MAX);
    }

    pub(crate) fn render_tick(&self) -> f64 {
        self.est_tick - f64::from(self.buffer_secs) * f64::from(game_core::TICK_HZ)
    }
}

struct PeerSample {
    tick: u64,
    feet: Vec3,
    velocity: Vec3,
    yaw: f32,
    stride: f32,
    hero: Hero,
}

#[derive(Default)]
pub(crate) struct PeerTimeline {
    samples: std::collections::VecDeque<PeerSample>,
    catchup_offset: Vec3,
}

impl PeerTimeline {
    fn is_reused_block(&self, hero: &Hero) -> bool {
        let Some(last) = self.samples.back() else {
            return false;
        };
        last.hero.combat.life > 0
            && hero.combat.life > 0
            && (hero.combat.tick, hero.combat.stop, hero.placement)
                == (
                    last.hero.combat.tick,
                    last.hero.combat.stop,
                    last.hero.placement,
                )
    }

    fn push(
        &mut self,
        tick: u64,
        hero: Hero,
        same_line: bool,
        current_visible: Vec3,
        render_tick: f64,
    ) -> bool {
        let feet = hero.feet(1.);
        let reset = !same_line
            || self.samples.back().is_some_and(|last| {
                last.hero.placement != hero.placement
                    || (last.hero.combat.life == 0 && hero.combat.life > 0)
                    || last.feet.distance_squared(feet) > 36.
            });
        if reset {
            self.samples.clear();
            self.catchup_offset = Vec3::ZERO;
        } else if self.is_reused_block(&hero)
            || self.samples.back().is_some_and(|last| tick <= last.tick)
        {
            return false;
        }
        let was_extrapolating = self
            .samples
            .back()
            .is_some_and(|last| render_tick > last.tick as f64);
        self.samples.push_back(PeerSample {
            tick,
            feet,
            velocity: hero.velocity,
            yaw: hero.yaw,
            stride: hero.stride,
            hero,
        });
        while self.samples.len() > 2 && self.samples[1].tick as f64 <= render_tick {
            self.samples.pop_front();
        }
        while self.samples.len() > 16 {
            self.samples.pop_front();
        }
        if was_extrapolating
            && let Some((_, raw_feet, ..)) = self.evaluate(render_tick)
            && current_visible.distance_squared(raw_feet) < 2.25
        {
            self.catchup_offset = current_visible - raw_feet;
        }
        true
    }

    fn evaluate(&self, render_tick: f64) -> Option<(Hero, Vec3, f32, f32, Option<Vec2>)> {
        let first = self.samples.front()?;
        if render_tick <= first.tick as f64 {
            return Some((
                first.hero.clone(),
                first.feet,
                first.yaw,
                first.stride,
                None,
            ));
        }
        for pair in self.samples.iter().zip(self.samples.iter().skip(1)) {
            let (a, b) = pair;
            if render_tick <= b.tick as f64 {
                let span = (b.tick - a.tick).max(1) as f64;
                let t = ((render_tick - a.tick as f64) / span).clamp(0., 1.) as f32;
                let raw_feet = a.feet.lerp(b.feet, t);
                let diff = b.yaw - a.yaw;
                let yaw = a.yaw + diff.sin().atan2(diff.cos()) * t;
                let stride = a.stride + (b.stride - a.stride) * t;
                let flat_delta = (b.feet - a.feet).xz();
                let moving_dir =
                    (flat_delta.length_squared() > 4e-6).then(|| flat_delta.normalize());
                let mut pose_hero = if t < 1. {
                    a.hero.clone()
                } else {
                    b.hero.clone()
                };
                if let (Some(sa), Some(sb), Some(out_s)) = (
                    &a.hero.combat.swing,
                    &b.hero.combat.swing,
                    &mut pose_hero.combat.swing,
                ) && sa.started_at == sb.started_at
                    && sa.kind == sb.kind
                {
                    let f =
                        f32::from(sa.frame()) + (f32::from(sb.frame()) - f32::from(sa.frame())) * t;
                    out_s.set_frame(f.round() as u8);
                }
                return Some((pose_hero, raw_feet, yaw, stride, moving_dir));
            }
        }
        let last = self.samples.back()?;
        let over_secs = (((render_tick - last.tick as f64) / f64::from(game_core::TICK_HZ)).max(0.)
            as f32)
            .min(PEER_EXTRAPOLATE_MAX);
        let can_extrapolate =
            last.hero.combat.life > 0 && last.hero.combat.stop == 0 && last.hero.recall.ticks == 0;
        let raw_feet = if can_extrapolate {
            if last.hero.grounded {
                last.feet + vec3(last.velocity.x, 0., last.velocity.z) * over_secs
            } else {
                let mut p = last.feet
                    + last.velocity * over_secs
                    + Vec3::NEG_Y * (0.5 * 30. * over_secs * over_secs);
                p.y = p.y.max(last.hero.support_y);
                p
            }
        } else {
            last.feet
        };
        let stride = last.stride
            + if can_extrapolate {
                last.velocity.xz().length() * over_secs
            } else {
                0.
            };
        let moving_dir = (can_extrapolate
            && over_secs < PEER_EXTRAPOLATE_MAX
            && last.velocity.xz().length_squared() > 0.02)
            .then(|| last.velocity.xz().normalize());
        Some((last.hero.clone(), raw_feet, last.yaw, stride, moving_dir))
    }

    fn sample_into(&mut self, out: &mut Hero, render_tick: f64, dt: f32) {
        self.catchup_offset *= (-16. * dt).exp();
        if self.catchup_offset.length_squared() < 1e-6 {
            self.catchup_offset = Vec3::ZERO;
        }
        let Some((mut pose_hero, raw_feet, yaw, stride, moving_dir)) = self.evaluate(render_tick)
        else {
            return;
        };
        if let Some(first) = self.samples.front()
            && render_tick <= first.tick as f64
        {
            self.catchup_offset = Vec3::ZERO;
        }
        pose_hero.yaw = yaw;
        pose_hero.stride = stride;
        pose_hero.set_remote_feet(raw_feet + self.catchup_offset, moving_dir);
        *out = pose_hero;
    }
}

#[cfg(test)]
pub(crate) fn peer_count(data: &str) -> usize {
    let (p, _, _, _, crowd, _, _) = serde_json::from_str::<Snapshot>(data).unwrap();
    crowd.unpack(p.id).unwrap().len()
}

fn animate(
    time: Res<Time<Real>>,
    mut net: ResMut<Network>,
    pilot: Single<&crate::auto::Pilot, With<LocalPlayer>>,
    mut local: Single<&mut Hero, With<LocalPlayer>>,
    mut peers: Query<&mut Other>,
) {
    if net.epoch == 0 {
        return;
    }
    let dt = time.delta_secs();
    net.motion.advance(dt);
    if net.predict && net.synced && !net.social.hosting && !pilot.enabled() {
        local.decay_visual_offset(dt);
    } else {
        let [x, z] = net.previous.0;
        let dir = vec2(x as f32, z as f32).normalize_or_zero();
        local.animate_network(dt, Some(dir));
    }
    if net.peer_timeline {
        net.peer_clock.advance(dt);
        let render_tick = net.peer_clock.render_tick();
        for mut peer in &mut peers {
            let other = &mut *peer;
            other.timeline.sample_into(&mut other.hero, render_tick, dt);
        }
    } else {
        for mut peer in &mut peers {
            peer.hero.animate_network(dt, None);
        }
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
            self.logs[2].clear();
            self.arrivals[2] = 0;
        }
        if self.social.roster.guild != s.roster.guild {
            self.logs[4].clear();
            self.arrivals[4] = 0;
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
            self.arrivals[channel] += 1;
        }
        let count = if j.serial < self.seen_info {
            j.serial
        } else {
            j.serial - self.seen_info
        };
        let newest = j.lines.iter().rev().take(count as usize);
        self.arrivals[5] += newest.len() as u64;
        self.logs[5].extend(newest.rev().cloned());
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
    assert_eq!(n.arrivals, [0, 1, 0, 0, 0, 2]);
}

#[test]
fn hundred_swords_share_meshes_but_keep_independent_sockets() {
    let mut app = App::new();
    app.init_resource::<Time>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
    crate::outfit::install(&mut app);
    app.world_mut()
        .spawn((LocalPlayer, Progress::default(), Bag::default()));
    let spawn = |app: &mut App, id| {
        let root = app
            .world_mut()
            .spawn(Other {
                id: CharacterId(id),
                hero: Hero::default(),
                progress: Progress::default(),
                tassel: false,
                ornament: Some(crate::endgame::Honor::Ink),
                timeline: PeerTimeline::default(),
            })
            .id();
        let mut cmd = app.world_mut().commands();
        let sword = cmd.spawn((Transform::default(), ChildOf(root))).id();
        crate::outfit::bind(
            &mut cmd,
            sword,
            crate::character::School::Swordsman
                .definition()
                .mount
                .weapon,
        );
        app.world_mut().flush();
        root
    };
    let first = spawn(&mut app, 1);
    let assets = |app: &App| {
        (
            app.world().resource::<Assets<Mesh>>().len(),
            app.world().resource::<Assets<StandardMaterial>>().len(),
        )
    };
    app.update();
    let single = assets(&app);
    assert!(single.0 > 0 && single.1 > 0);
    let count = |app: &mut App| app.world_mut().query::<&Mesh3d>().iter(app.world()).count();
    let pieces = count(&mut app);
    for id in 2..=100 {
        spawn(&mut app, id);
    }
    app.update();
    assert_eq!(assets(&app), single);
    assert_eq!(count(&mut app), 100 * pieces);
    app.world_mut().get_mut::<Other>(first).unwrap().ornament = None;
    app.update();
    assert_eq!(count(&mut app), 100 * pieces - 1);
}

#[cfg(test)]
mod prediction_tests {
    use super::*;
    use crate::{character::WeaponId, input::Actions, scene::Scene};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn client_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            avian3d::prelude::PhysicsPlugins::default(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / f64::from(game_core::TICK_HZ),
        )))
        .insert_resource(Time::<Fixed>::from_hz(game_core::TICK_HZ.into()))
        .insert_resource(Bridge::mock(1))
        .init_resource::<Network>()
        .init_resource::<InputQueue>()
        .init_resource::<Arenas>()
        .init_resource::<crate::waypoints::Travel>()
        .init_resource::<crate::panels::Panels>()
        .init_resource::<crate::settings::Menu>()
        .insert_resource(crate::hud::Ink {
            body: Handle::default(),
            serif: Handle::default(),
            dawn: Handle::default(),
            size: Vec2::ZERO,
        })
        .add_systems(
            Startup,
            (
                crate::court::colliders,
                crate::town::simulation_colliders,
                crate::terrain::colliders,
            ),
        )
        .add_systems(PreUpdate, (receive, animate).chain())
        .add_systems(FixedUpdate, predict_step.after(crate::auto::AutoControl))
        .add_systems(Last, transmit);
        crate::auto::simulation(&mut app);
        let entity = app
            .world_mut()
            .spawn((
                LocalPlayer,
                Character::swordsman(CharacterId(1), "行者1", WeaponId(1)),
                Hero::in_town(crate::town::SPAWN),
                Visit::start(),
                crate::auto::Pilot::default(),
            ))
            .id();
        app.finish();
        app.cleanup();
        for _ in 0..4 {
            app.update();
        }
        (app, entity)
    }

    fn make_snapshot(
        hero: Hero,
        visit: Visit,
        mobs: Vec<Demon>,
        hosting: bool,
        ack_tick: u64,
    ) -> Snapshot {
        let mut profile = Profile {
            id: CharacterId(1),
            name: "行者1".into(),
            ..default()
        };
        profile.weapon = profile.school.starter(WeaponId(1));
        let social = Community {
            line: 1,
            hosting,
            ack_tick,
            ..default()
        };
        (
            profile,
            visit,
            hero,
            Journal {
                online: true,
                ..default()
            },
            Crowd::Local(vec![]),
            mobs,
            social,
        )
    }

    fn submit_actions(app: &mut App, seq: u64, actions: Actions) {
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(game_core::PlayerCommand {
                actor: CharacterId(1),
                sequence: seq,
                actions,
            });
    }

    #[test]
    fn partial_ack_replays_movement_without_repeating_jump_at_120_hz() {
        use protocol::world::{Change, Command as WireCmd};

        let mut server = crate::authority::TestAuthority::new();
        server.join(1, 1, "行者1");
        server.place_in_town(1, crate::town::SPAWN);
        let (mut app, entity) = client_app();
        let init = (0..3)
            .find_map(|_| server.step(vec![]).pop())
            .expect("initial snapshot");
        app.world().resource::<Bridge>().inject(
            init.epoch,
            init.tick,
            init.ack,
            serde_json::from_str(&init.data).unwrap(),
        );
        app.update();

        // Two render frames share one fixed step. Last sends the jump before
        // FixedUpdate samples the movement on the second frame.
        let step = app.world().resource::<Time<Fixed>>().timestep();
        let half_step = Duration::from_nanos(step.as_nanos().div_ceil(2) as u64);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(half_step));
        submit_actions(
            &mut app,
            1,
            Actions {
                jump: true,
                ..default()
            },
        );
        app.update();
        assert_eq!(app.world().resource::<Network>().staged_inputs.len(), 1);
        submit_actions(
            &mut app,
            2,
            Actions {
                direction: Vec2::X,
                ..default()
            },
        );
        app.update();
        let net = app.world().resource::<Network>();
        assert_eq!(net.history.back().unwrap().actions.len(), 2);
        let messages = app.world().resource::<Bridge>().take_pending();
        assert_eq!(messages.len(), 2);
        let Request::Intent(jump) = serde_json::from_str(&messages[0]).unwrap() else {
            panic!("expected a jump intent");
        };

        // Leave the movement in flight. The server can emit a forced snapshot
        // two ticks after the initial frame.
        server.step(vec![]);
        let report = server
            .step(vec![WireCmd {
                actor: 1,
                epoch: jump.epoch,
                change: Change::Keys(jump),
            }])
            .pop()
            .expect("jump snapshot");
        assert_eq!(report.ack, 1);
        let snapshot: Snapshot = serde_json::from_str(&report.data).unwrap();
        let confirmed_tick = snapshot.2.combat.tick;
        assert_eq!(snapshot.2.jumps(), 2);
        app.world()
            .resource::<Bridge>()
            .inject(report.epoch, report.tick, report.ack, snapshot);
        app.update();

        let hero = app.world().get::<Hero>(entity).unwrap();
        assert_eq!(hero.jumps(), 2, "confirmed jump consumed twice");
        assert!(hero.velocity.x > 0., "unconfirmed movement was lost");
        assert_eq!(hero.combat.tick, confirmed_tick + 1, "extra replay step");
    }

    #[test]
    fn archer_prediction_matrix_one_authoritative_release() {
        use protocol::world::{Change, Command as WireCmd, Save};
        use std::collections::{BTreeSet, VecDeque};
        let mut rows = String::from(
            "hz,rtt_ms,jitter_ms,prediction,press_step,release_step,launch_step,confirmation_step,local_first_step\n",
        );
        for hz in [30, 60, 120] {
            for rtt in [0, 80, 160] {
                for jitter in [0, 30] {
                    for prediction in [false, true] {
                        let (mut app, entity) = client_app();
                        app.insert_resource(TimeUpdateStrategy::ManualDuration(
                            Duration::from_secs_f64(1. / hz as f64),
                        ));
                        app.world_mut().resource_mut::<Network>().predict = prediction;
                        let mut server = crate::authority::TestAuthority::new();
                        let cmd = WireCmd {
                            actor: 1,
                            epoch: 1,
                            change: Change::Join {
                                name: "逐月".into(),
                                saved: Save {
                                    school: "Archer".into(),
                                    profile: String::new(),
                                    level: 1,
                                    xp: 0,
                                    gold: 0,
                                },
                            },
                        };
                        let mut batch = server.step(vec![cmd]);
                        while batch.is_empty() {
                            batch = server.step(vec![]);
                        }
                        let init = &batch[0];
                        app.world().resource::<Bridge>().inject(
                            1,
                            init.tick,
                            init.ack,
                            serde_json::from_str(&init.data).unwrap(),
                        );
                        app.update();
                        let start = serde_json::from_str::<Snapshot>(&init.data)
                            .unwrap()
                            .2
                            .combat
                            .tick;
                        let mut incoming: VecDeque<(u64, WireCmd)> = default();
                        let mut outgoing: VecDeque<(u64, u64, u32, Snapshot)> = default();
                        let mut launches = BTreeSet::new();
                        let (mut press, mut release, mut ack, mut local) = (0, 0, 0, 0);
                        let delay = |i: u64| (rtt * 60 + jitter * 120 * (i % 2) + 500) / 1000;
                        for t in 0u64..=184 {
                            if t % (120 / hz) == 0 {
                                let mut latest = None;
                                while outgoing.front().is_some_and(|f| f.0 <= t) {
                                    latest = outgoing.pop_front();
                                }
                                if let Some((_, tick, seq, snap)) = latest {
                                    if ack == 0
                                        && snap
                                            .2
                                            .combat
                                            .bow
                                            .as_ref()
                                            .is_some_and(|b| b.last_shot != 0)
                                    {
                                        ack = t / 2 + 1;
                                    }
                                    app.world().resource::<Bridge>().inject(1, tick, seq, snap);
                                }
                                let mut input = Actions::default();
                                input.slots[1] = crate::input::SlotInput {
                                    pressed: t == 0,
                                    held: t < 80,
                                };
                                input.released = if t == 80 { 2 } else { 0 };
                                submit_actions(&mut app, t + 1, input);
                                app.update();
                                if local == 0
                                    && app
                                        .world()
                                        .get::<Hero>(entity)
                                        .unwrap()
                                        .combat
                                        .bow
                                        .as_ref()
                                        .is_some_and(|b| b.last_shot != 0)
                                {
                                    local = t / 2 + 1;
                                }
                                for raw in app.world().resource::<Bridge>().take_pending() {
                                    if let Request::Intent(intent) =
                                        serde_json::from_str(&raw).unwrap()
                                    {
                                        incoming.push_back((
                                            t + delay(u64::from(intent.sequence)),
                                            WireCmd {
                                                actor: 1,
                                                epoch: 1,
                                                change: Change::Keys(intent),
                                            },
                                        ));
                                    }
                                }
                            }
                            if t % 2 == 0 {
                                let mut events = vec![];
                                while incoming.front().is_some_and(|f| f.0 <= t) {
                                    let (_, ev) = incoming.pop_front().unwrap();
                                    if let Change::Keys(ref k) = ev.change {
                                        if k.pressed == 2 {
                                            press = t / 2 + 1;
                                        }
                                        if k.released == 2 {
                                            release = t / 2 + 1;
                                        }
                                    }
                                    events.push(ev);
                                }
                                for frame in server.step(events) {
                                    let snap: Snapshot = serde_json::from_str(&frame.data).unwrap();
                                    let shot = snap.2.combat.bow.as_ref().unwrap().last_shot;
                                    if shot != 0 {
                                        launches.insert(shot - start);
                                    }
                                    outgoing.push_back((
                                        t + delay(frame.tick),
                                        frame.tick,
                                        frame.ack,
                                        snap,
                                    ));
                                }
                            }
                        }
                        assert!(press > 0 && release > press && ack >= release && local > 0);
                        assert_eq!(launches, BTreeSet::from([release]));
                        rows.push_str(&format!("{hz},{rtt},{jitter},{prediction},{press},{release},{release},{ack},{local}\n"));
                    }
                }
            }
        }
        if let Ok(dir) = std::env::var("SWORDMAN_RECORD_ARCHER") {
            std::fs::write(std::path::Path::new(&dir).join("latency.csv"), rows).unwrap();
        }
    }

    fn run_rtt_scenario(up_delay: usize, down_delay: usize, jitter: bool) {
        use protocol::world::{Change, Command as WireCmd};
        let mut server = crate::authority::TestAuthority::new();
        server.join(1, 1, "行者1");
        server.place_in_town(1, crate::town::SPAWN);
        let mut mob = Demon::new(crate::town::SPAWN.x + 1.1, crate::town::SPAWN.y, 20, 240);
        mob.kind = crate::wild::Kind::Fox;
        server.add_mob(Scene::Town, mob);

        let (mut app, entity) = client_app();
        let mut to_server: std::collections::VecDeque<(usize, WireCmd)> = Default::default();
        let mut to_client: std::collections::VecDeque<(usize, u32, u64, u32, Snapshot)> =
            Default::default();

        // Deliver initial baseline snapshot (server emits on cadence tick).
        let init = loop {
            let frames = server.step(vec![]);
            if !frames.is_empty() {
                break frames;
            }
        };
        let snap: Snapshot = serde_json::from_str(&init[0].data).unwrap();
        app.world()
            .resource::<Bridge>()
            .inject(init[0].epoch, init[0].tick, init[0].ack, snap);
        app.update();
        assert!(app.world().resource::<Network>().synced);

        let start_x = app.world().get::<Hero>(entity).unwrap().feet(1.).x;
        let mut local_seq = 0u64;
        let mut saw_first_tick_move = false;
        let mut saw_windup_before_hit = false;

        for t in 1..=260usize {
            // Deliver server frames scheduled for this tick.
            let mut latest = None;
            while to_client.front().is_some_and(|(at, ..)| *at <= t) {
                latest = to_client.pop_front();
            }
            if let Some((_, epoch, tick, ack, snap)) = latest {
                app.world()
                    .resource::<Bridge>()
                    .inject(epoch, tick, ack, snap);
            }

            // Scripted input sequence:
            // - Move right (1..=35), release (36..=55)
            // - Move diagonal W+D (56..=85), release (86..=105)
            // - Triple jump + flip (110, 128, 146)
            // - Swing attack while facing mob (180)
            // - Interleaved Operation mid-movement (20..=35)
            let mut actions = Actions::default();
            let send = match t {
                1..=35 => {
                    actions.direction = Vec2::X;
                    true
                }
                36 => true,
                56..=85 => {
                    actions.direction = vec2(1., -1.);
                    true
                }
                86 => true,
                110 | 128 | 146 => {
                    actions.jump = true;
                    true
                }
                180 => {
                    actions.slots[0] = crate::input::SlotInput {
                        pressed: true,
                        held: false,
                    };
                    true
                }
                _ => false,
            };
            if send {
                local_seq += 1;
                submit_actions(&mut app, local_seq, actions);
            }
            if t == 20 {
                app.world_mut()
                    .resource_mut::<Network>()
                    .operations
                    .push(Operation::Waypoint(Scene::Town));
            }

            app.update();

            if t == 1 {
                saw_first_tick_move = app.world().get::<Hero>(entity).unwrap().feet(1.).x > start_x;
            }
            if t == 180 {
                let swing_started = app
                    .world()
                    .get::<Hero>(entity)
                    .unwrap()
                    .visible_swing()
                    .is_some();
                let mob_hp = server.mob_hp(Scene::Town, 0);
                saw_windup_before_hit = swing_started && mob_hp == 20;
            }

            // Drain outgoing client messages into delayed uplink queue.
            for raw in app.world().resource::<Bridge>().take_pending() {
                match serde_json::from_str::<Request>(&raw).unwrap() {
                    Request::Intent(intent) => {
                        to_server.push_back((
                            t + up_delay,
                            WireCmd {
                                actor: 1,
                                epoch: intent.epoch,
                                change: Change::Keys(intent),
                            },
                        ));
                    }
                    Request::Operation {
                        epoch,
                        sequence,
                        data,
                    } => {
                        to_server.push_back((
                            t + up_delay,
                            WireCmd {
                                actor: 1,
                                epoch,
                                change: Change::Operation { sequence, data },
                            },
                        ));
                    }
                    _ => {}
                }
            }

            let mut arriving = Vec::new();
            while to_server.front().is_some_and(|(at, _)| *at <= t) {
                arriving.push(to_server.pop_front().unwrap().1);
            }
            for rep in server.step(arriving) {
                let snap: Snapshot = serde_json::from_str(&rep.data).unwrap();
                // Preserve socket ordering while allowing a late packet to batch with its successor.
                let delay = if jitter {
                    down_delay + [0, 2, 1, 4][(rep.tick as usize / 3) % 4]
                } else {
                    down_delay
                };
                to_client.push_back((t + delay, rep.epoch, rep.tick, rep.ack, snap));
            }
        }

        // Flush remaining packets and settle.
        for t in 261..=310usize {
            let mut latest = None;
            while to_client.front().is_some_and(|(at, ..)| *at <= t) {
                latest = to_client.pop_front();
            }
            if let Some((_, epoch, tick, ack, snap)) = latest {
                app.world()
                    .resource::<Bridge>()
                    .inject(epoch, tick, ack, snap);
            }
            app.update();
            let mut arriving = Vec::new();
            while to_server.front().is_some_and(|(at, _)| *at <= t) {
                arriving.push(to_server.pop_front().unwrap().1);
            }
            for rep in server.step(arriving) {
                let snap: Snapshot = serde_json::from_str(&rep.data).unwrap();
                to_client.push_back((t + down_delay, rep.epoch, rep.tick, rep.ack, snap));
            }
        }

        let net = app.world().resource::<Network>();
        let client_feet = app.world().get::<Hero>(entity).unwrap().feet(1.);
        let server_feet = server.hero_feet(1);
        let dist = client_feet.distance(server_feet);
        assert!(
            saw_first_tick_move,
            "RTT ({up_delay},{down_delay}): expected immediate movement on first tick"
        );
        assert!(
            saw_windup_before_hit,
            "RTT ({up_delay},{down_delay}): expected immediate swing windup without local damage"
        );
        assert_eq!(
            net.corrections, 0,
            "RTT ({up_delay},{down_delay}): unexpected hard snap, last_error={}",
            net.last_error
        );
        assert!(
            net.last_error < 0.02,
            "RTT ({up_delay},{down_delay}): steady error {} >= 0.02",
            net.last_error
        );
        assert!(
            dist < 0.005,
            "RTT ({up_delay},{down_delay}): client {client_feet:?} vs server {server_feet:?} dist={dist}"
        );
    }

    #[test]
    fn prediction_converges_under_simulated_rtt_with_holds_jumps_swings_and_operations() {
        for (up, down) in [(1, 1), (1, 2), (2, 3), (3, 3), (4, 5), (6, 6), (8, 8)] {
            run_rtt_scenario(up, down, false);
        }
        run_rtt_scenario(2, 1, true);
    }

    #[test]
    fn prediction_stays_smooth_under_high_rtt_and_uplink_retransmit_jitter() {
        use protocol::world::{Change, Command as WireCmd};
        let mut server = crate::authority::TestAuthority::new();
        server.join(1, 1, "行者1");
        server.place_in_town(1, crate::town::SPAWN);

        let (mut app, entity) = client_app();
        let mut to_server: std::collections::VecDeque<(usize, WireCmd)> = Default::default();
        let mut to_client: std::collections::VecDeque<(usize, u32, u64, u32, Snapshot)> =
            Default::default();

        let init = loop {
            let frames = server.step(vec![]);
            if !frames.is_empty() {
                break frames;
            }
        };
        let snap: Snapshot = serde_json::from_str(&init[0].data).unwrap();
        app.world()
            .resource::<Bridge>()
            .inject(init[0].epoch, init[0].tick, init[0].ack, snap);
        app.update();

        let up_delay = 8usize; // ~133 ms one-way
        let down_delay = 8usize; // ~133 ms one-way (~267 ms base RTT)
        let mut last_up_at = 0usize;
        let mut last_down_at = 0usize;
        let mut local_seq = 0u64;
        let mut max_steady_error = 0.0f32;

        // Hold movement continuously across a simulated 367 ms (22-tick) TCP
        // retransmit stall on the uplink (t=18..=39) plus bursty downlink
        // jitter, then release and settle.
        for t in 1..=140usize {
            let mut latest = None;
            while to_client.front().is_some_and(|(at, ..)| *at <= t) {
                latest = to_client.pop_front();
            }
            if let Some((_, epoch, tick, ack, snap)) = latest {
                app.world()
                    .resource::<Bridge>()
                    .inject(epoch, tick, ack, snap);
            }

            let mut actions = Actions::default();
            let send = match t {
                1..=80 => {
                    actions.direction = Vec2::X;
                    true
                }
                81 => true,
                _ => false,
            };
            if send {
                local_seq += 1;
                submit_actions(&mut app, local_seq, actions);
            }

            app.update();
            if (10..=78).contains(&t) {
                max_steady_error =
                    max_steady_error.max(app.world().resource::<Network>().last_error);
            }

            for raw in app.world().resource::<Bridge>().take_pending() {
                if let Request::Intent(intent) = serde_json::from_str::<Request>(&raw).unwrap() {
                    // Simulate a 22-tick (~367 ms) TCP uplink stall around t=18..=39
                    // that releases all stalled keepalives in one burst at t=40+up_delay.
                    let stall_until = if (18..=39).contains(&t) {
                        40 + up_delay
                    } else {
                        t + up_delay + [0, 3, 1, 5][t % 4]
                    };
                    last_up_at = last_up_at.max(stall_until);
                    to_server.push_back((
                        last_up_at,
                        WireCmd {
                            actor: 1,
                            epoch: intent.epoch,
                            change: Change::Keys(intent),
                        },
                    ));
                }
            }

            let mut arriving = Vec::new();
            while to_server.front().is_some_and(|(at, _)| *at <= t) {
                arriving.push(to_server.pop_front().unwrap().1);
            }
            for rep in server.step(arriving) {
                let snap: Snapshot = serde_json::from_str(&rep.data).unwrap();
                let arrive = t + down_delay + [0, 4, 1, 6][(rep.tick as usize / 3) % 4];
                last_down_at = last_down_at.max(arrive);
                to_client.push_back((last_down_at, rep.epoch, rep.tick, rep.ack, snap));
            }
        }

        let net = app.world().resource::<Network>();
        let client_feet = app.world().get::<Hero>(entity).unwrap().feet(1.);
        let server_feet = server.hero_feet(1);
        let dist = client_feet.distance(server_feet);
        assert_eq!(
            net.corrections, 0,
            "high-RTT jitter triggered hard snap, last_error={}",
            net.last_error
        );
        assert!(
            max_steady_error < 0.05,
            "steady hold drifted under uplink retransmit stall: max_steady_error={max_steady_error}"
        );
        assert!(
            dist < 0.005,
            "failed to converge after jitter: client={client_feet:?} server={server_feet:?} dist={dist}"
        );
    }

    #[test]
    fn prediction_smooths_small_errors_snaps_large_errors_and_resets_on_transitions() {
        let (mut app, entity) = client_app();
        let base = Hero::in_town(crate::town::SPAWN);
        app.world().resource::<Bridge>().inject(
            1,
            10,
            0,
            make_snapshot(base.clone(), Visit::start(), vec![], false, 0),
        );
        app.update();
        let before = app.world().get::<Hero>(entity).unwrap().display_feet(1.);

        // Small discrepancy (< 0.3 m): smooth via visual_offset, zero hard snaps.
        let mut small = Hero::in_town(crate::town::SPAWN + vec2(0.15, 0.));
        small.placement = base.placement;
        app.world().resource::<Bridge>().inject(
            1,
            13,
            0,
            make_snapshot(small.clone(), Visit::start(), vec![], false, 0),
        );
        app.update();
        let after_small = app.world().get::<Hero>(entity).unwrap();
        assert_eq!(app.world().resource::<Network>().corrections, 0);
        assert!(
            (after_small.display_feet(1.).x - before.x).abs() < 0.05,
            "expected smooth display_feet after small error: before={before:?} after={:?}",
            after_small.display_feet(1.)
        );
        for _ in 0..24 {
            app.update();
        }
        assert!(
            app.world()
                .get::<Hero>(entity)
                .unwrap()
                .display_feet(1.)
                .distance(small.feet(1.))
                < 0.005
        );

        // A walking correction in the old snap range must converge without a jump.
        let mut middle = Hero::in_town(crate::town::SPAWN + vec2(0.60, 0.));
        middle.placement = small.placement;
        let error = middle.reconcile_predicted(&small, 1.);
        assert!((error - 0.45).abs() < 0.001);
        assert!(middle.display_feet(1.).distance(small.feet(1.)) < 0.001);
        for _ in 0..30 {
            middle.decay_visual_offset(1. / 60.);
        }
        assert!(middle.display_feet(1.).distance(middle.feet(1.)) < 0.005);

        // High-RTT discrepancy (1.45 m < SNAP_DISTANCE): smooth via visual_offset, zero hard snaps.
        let mut high_rtt = Hero::in_town(crate::town::SPAWN + vec2(1.60, 0.));
        high_rtt.placement = small.placement;
        let high_err = high_rtt.reconcile_predicted(&small, 1.);
        assert!((high_err - 1.45).abs() < 0.001);
        assert!(high_rtt.display_feet(1.).distance(small.feet(1.)) < 0.001);
        for _ in 0..45 {
            high_rtt.decay_visual_offset(1. / 60.);
        }
        assert!(high_rtt.display_feet(1.).distance(high_rtt.feet(1.)) < 0.01);

        // Large discrepancy (beyond the correction window): immediate snap, increments corrections.
        let mut large = Hero::in_town(crate::town::SPAWN + vec2(3.20, 0.));
        large.placement = small.placement;
        app.world().resource::<Bridge>().inject(
            1,
            40,
            0,
            make_snapshot(large.clone(), Visit::start(), vec![], false, 0),
        );
        app.update();
        let after_large = app.world().get::<Hero>(entity).unwrap();
        assert_eq!(app.world().resource::<Network>().corrections, 1);
        assert!(after_large.display_feet(1.).distance(large.feet(1.)) < 0.001);

        // Seed history then verify placement change, death, scene change, hosting, and SWORDMAN_PREDICT=0.
        let seed_history = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Network>()
                .history
                .push_back(PredictedTick {
                    seq: 9,
                    actions: vec![],
                    state_changed: false,
                });
        };

        let assert_history_reset = |app: &App, expect_empty: bool| {
            let history = &app.world().resource::<Network>().history;
            assert!(
                history.iter().all(|t| t.seq != 9),
                "stale history entry seq=9 survived transition"
            );
            if expect_empty {
                assert!(
                    history.is_empty(),
                    "expected empty history, got {}",
                    history.len()
                );
            } else {
                // Same-frame FixedUpdate after PreUpdate receive may push 1 fresh idle tick.
                assert!(
                    history.len() <= 1,
                    "expected reset history, got {} entries",
                    history.len()
                );
            }
        };

        // 1. Placement teleport
        seed_history(&mut app);
        let mut tp = large.clone();
        tp.placement += 1;
        app.world().resource::<Bridge>().inject(
            1,
            45,
            0,
            make_snapshot(tp.clone(), Visit::start(), vec![], false, 0),
        );
        app.update();
        assert_history_reset(&app, false);

        // 2. Scene change
        seed_history(&mut app);
        let field_scene = || Visit {
            scene: Scene::Field(crate::scene::Region::Chama),
            ..default()
        };
        let mut in_field = Hero::field(crate::scene::Region::Chama, vec2(0., 5.));
        in_field.placement = tp.placement;
        app.world().resource::<Bridge>().inject(
            1,
            50,
            0,
            make_snapshot(in_field.clone(), field_scene(), vec![], false, 0),
        );
        app.update();
        assert_history_reset(&app, false);

        // 3. Death
        seed_history(&mut app);
        let mut dead = in_field.clone();
        dead.combat.life = 0;
        app.world().resource::<Bridge>().inject(
            1,
            55,
            0,
            make_snapshot(dead, field_scene(), vec![], false, 0),
        );
        app.update();
        assert_history_reset(&app, false);

        // 4. Hosting
        seed_history(&mut app);
        app.world().resource::<Bridge>().inject(
            1,
            60,
            0,
            make_snapshot(in_field.clone(), field_scene(), vec![], true, 0),
        );
        app.update();
        assert_history_reset(&app, true);

        // 5. SWORDMAN_PREDICT=0 fallback
        app.world_mut().resource_mut::<Network>().predict = false;
        seed_history(&mut app);
        app.world().resource::<Bridge>().inject(
            1,
            65,
            0,
            make_snapshot(in_field, field_scene(), vec![], false, 0),
        );
        app.update();
        assert_history_reset(&app, true);
    }

    #[test]
    fn peer_timeline_adapts_buffer_ignores_reused_blocks_and_caps_extrapolation() {
        let mut clock = PeerClock::default();
        // Steady 50 ms arrivals keep buffer within [0.060, 0.120].
        for i in 0..12 {
            let tick = 100 + i * 3;
            let now = f64::from(i as u32) * 0.050;
            clock.observe(tick, now, true, true);
            clock.advance(0.050);
            assert!(
                (PEER_BUFFER_MIN..=PEER_BUFFER_MAX).contains(&clock.buffer_secs),
                "buffer_secs out of bounds: {}",
                clock.buffer_secs
            );
        }
        // Jittery 30-100 ms arrivals adapt buffer upward while staying clamped.
        let mut now = 0.6;
        for (i, dt) in [0.030, 0.100, 0.035, 0.095, 0.040, 0.100, 0.050, 0.100]
            .into_iter()
            .enumerate()
        {
            now += f64::from(dt);
            clock.observe(200 + (i as u64 + 1) * 3, now, true, true);
            clock.advance(dt);
            assert!(
                (PEER_BUFFER_MIN..=PEER_BUFFER_MAX).contains(&clock.buffer_secs),
                "jitter buffer_secs out of bounds: {}",
                clock.buffer_secs
            );
        }
        assert!(clock.target_buffer_secs >= 0.095);

        // Off-cadence reused block (same combat.tick, combat.stop, placement) must be ignored.
        let origin_x = Scene::Town.origin().x;
        let peer_at = |x: f32, combat_tick: u64, placement: u64| {
            let mut h = Hero::in_town(vec2(x, 0.));
            h.velocity = vec3(6., 0., 0.);
            h.combat.tick = combat_tick;
            h.placement = placement;
            h
        };
        let mut tl = PeerTimeline::default();
        let h1 = peer_at(0., 10, 0);
        assert!(tl.push(300, h1.clone(), true, h1.feet(1.), 296.));
        // Reused block at tick 302 with same combat_tick=10 -> ignored.
        let reused = peer_at(0., 10, 0);
        assert!(!tl.push(302, reused, true, h1.feet(1.), 298.));
        // Fresh block at tick 303 with combat_tick=13 -> accepted.
        let h2 = peer_at(0.3, 13, 0);
        assert!(tl.push(303, h2, true, h1.feet(1.), 299.));

        // Monotonic constant-velocity interpolation across ticks 300..=303.
        let mut out = Hero::default();
        let mut prev_x = -1.;
        for rt in [300.0, 300.5, 301.0, 301.5, 302.0, 302.5, 303.0] {
            tl.sample_into(&mut out, rt, 0.);
            let x = out.display_feet(1.).x - origin_x;
            assert!(x >= prev_x, "non-monotonic at rt={rt}: {x} < {prev_x}");
            let expected = (rt as f32 - 300.) * 0.1;
            assert!(
                (x - expected).abs() < 0.002,
                "at rt={rt}: got {x} expected {expected}"
            );
            prev_x = x;
        }

        // Extrapolation advances along velocity up to 100 ms (0.6 m at 6 m/s) and caps there.
        tl.sample_into(&mut out, 306.0, 0.); // 3 ticks = 50 ms past 303
        assert!((out.display_feet(1.).x - origin_x - 0.6).abs() < 0.002);
        tl.sample_into(&mut out, 309.0, 0.); // 6 ticks = 100 ms past 303
        assert!((out.display_feet(1.).x - origin_x - 0.9).abs() < 0.002);
        tl.sample_into(&mut out, 315.0, 0.); // 12 ticks = 200 ms past 303 -> capped at 100 ms
        assert!((out.display_feet(1.).x - origin_x - 0.9).abs() < 0.002);

        // Placement change clears history and never blends across teleports.
        let tp = peer_at(5., 14, 1);
        assert!(tl.push(304, tp, true, out.display_feet(1.), 304.));
        tl.sample_into(&mut out, 304., 0.);
        assert!((out.display_feet(1.).x - origin_x - 5.).abs() < 0.002);
    }

    #[test]
    fn online_panels_settings_and_map_never_pause_world_or_autopilot() {
        let (mut app, entity) = client_app();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<crate::settings::Settings>()
            .init_resource::<crate::input::Controls>()
            .add_systems(
                RunFixedMainLoop,
                crate::input::read_keys.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            );
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        app.world_mut()
            .entity_mut(entity)
            .insert(crate::input::InputCursor::default());

        let base = Hero::in_town(crate::town::SPAWN);
        app.world().resource::<Bridge>().inject(
            1,
            10,
            0,
            make_snapshot(base, Visit::start(), vec![], false, 0),
        );
        app.update();
        let _ = app.world().resource::<Bridge>().take_pending();

        // Hold D to run right.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyD);
        app.update();
        let msgs = app.world().resource::<Bridge>().take_pending();
        assert!(
            msgs.iter().any(|raw| matches!(
                serde_json::from_str::<Request>(raw),
                Ok(Request::Intent(i)) if i.axis == [1, 0]
            )),
            "expected move-right intent, got {msgs:?}"
        );

        // Opening settings menu in online mode must NOT pause InputQueue or Time<Virtual>,
        // must cleanly release held manual keys, and must keep stepping prediction.
        let tick_before = app.world().get::<Hero>(entity).unwrap().combat.tick;
        app.world_mut()
            .resource_mut::<crate::settings::Menu>()
            .set_open(true);
        app.update();
        assert!(!app.world().resource::<InputQueue>().paused);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert!(app.world().get::<Hero>(entity).unwrap().combat.tick > tick_before);
        let msgs = app.world().resource::<Bridge>().take_pending();
        assert!(
            msgs.iter().any(|raw| matches!(
                serde_json::from_str::<Request>(raw),
                Ok(Request::Intent(i)) if i.axis == [0, 0] && i.held == 0
            )),
            "expected neutral release intent when opening settings, got {msgs:?}"
        );

        // World map and unfocused window also keep InputQueue unpaused.
        app.world_mut()
            .resource_mut::<crate::settings::Menu>()
            .set_open(false);
        app.world_mut().get_mut::<Visit>(entity).unwrap().map = true;
        app.update();
        assert!(!app.world().resource::<InputQueue>().paused);

        app.world_mut().get_mut::<Visit>(entity).unwrap().map = false;
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        app.update();
        assert!(!app.world().resource::<InputQueue>().paused);

        // Autopilot remains unpaused and actively ticks in the field when settings open online.
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        let field_scene = Visit {
            scene: Scene::Field(crate::scene::Region::Chama),
            ..default()
        };
        let field_hero = Hero::field(crate::scene::Region::Chama, vec2(0., 5.));
        app.world().resource::<Bridge>().inject(
            1,
            20,
            0,
            make_snapshot(field_hero, field_scene, vec![], false, 0),
        );
        app.update();
        app.world_mut()
            .get_mut::<crate::auto::Pilot>(entity)
            .unwrap()
            .toggle();
        app.world_mut()
            .resource_mut::<crate::settings::Menu>()
            .set_open(true);
        app.update();
        assert!(!app.world().resource::<InputQueue>().paused);
        let pilot = app.world().get::<crate::auto::Pilot>(entity).unwrap();
        assert!(
            pilot.enabled(),
            "autopilot should stay active while settings open"
        );
        assert!(
            pilot.stats.ticks > 0,
            "autopilot should keep ticking while settings open"
        );
    }
}
