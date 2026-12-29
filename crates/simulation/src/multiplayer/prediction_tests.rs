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
    .init_asset::<bevy::gltf::Gltf>()
    .init_asset::<WorldAsset>()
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
    .init_resource::<crate::settings::Settings>()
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
fn online_alerts_follow_snapshots_without_replaying_on_login_reconnect_or_reenable() {
    let (mut app, _) = client_app();
    let mut push = |epoch, tick, online, enabled| {
        let settings = &mut app
            .world_mut()
            .resource_mut::<crate::settings::Settings>()
            .notifications;
        settings.friend_online = enabled;
        settings.guild_online = enabled;
        let mut frame = make_snapshot(
            Hero::in_town(crate::town::SPAWN),
            Visit::start(),
            vec![],
            false,
            0,
        );
        let s = &mut frame.6;
        s.name = "行者1".into();
        let state = if online { "在线" } else { "离线" };
        s.roster.contacts.push(("山月".into(), state.into()));
        s.roster.guild = "白鹭盟".into();
        s.roster
            .members
            .push(("归云客".into(), format!("会长 · {state}")));
        app.world()
            .resource::<Bridge>()
            .inject(epoch, tick, 0, frame);
        app.update();
        let net = app.world().resource::<Network>();
        assert_eq!(&net.arrivals[..5], &[0; 5]);
        net.arrivals[5]
    };
    assert_eq!(push(1, 3, true, true), 0);
    assert_eq!(push(1, 6, false, true), 0);
    assert_eq!(push(1, 9, true, false), 0);
    assert_eq!(push(1, 12, true, true), 0);
    assert_eq!(push(1, 15, false, true), 0);
    assert_eq!(push(2, 3, true, true), 0);
    assert_eq!(push(2, 6, false, true), 0);
    assert_eq!(push(2, 9, true, true), 2);
    assert_eq!(push(2, 12, true, true), 2);
    let net = app.world().resource::<Network>();
    assert_eq!(net.logs[5][0], "好友「山月」上线了");
    assert_eq!(net.logs[5][1], "公会成员「归云客」上线了");
}

#[test]
fn saturated_transport_preserves_input_operation_and_refill_sequence() {
    let (mut app, _) = client_app();
    let bridge = app.world().resource::<Bridge>();
    let snapshot = make_snapshot(
        Hero::in_town(crate::town::SPAWN),
        Visit::start(),
        vec![],
        false,
        0,
    );
    bridge.inject(1, 3, 0, snapshot);
    app.update();
    let bridge = app.world().resource::<Bridge>();
    bridge.take_pending();
    for _ in 0..64 {
        bridge.try_send(1, || Some(("queued".into(), ()))).unwrap();
    }
    let mut net = app.world_mut().resource_mut::<Network>();
    let seq = net.sequence;
    net.operations.push(Operation::Social(Social::Warp(12)));
    net.restock(Order::Rest, 42);
    submit_actions(
        &mut app,
        1,
        Actions {
            jump: true,
            ..default()
        },
    );
    app.update();
    let net = app.world().resource::<Network>();
    assert_eq!(net.sequence, seq);
    assert!(net.waiting.is_none() && net.refill.is_some());
    assert_eq!(net.operations.len(), 1);
    assert_eq!(app.world().resource::<Bridge>().take_pending().len(), 64);
    app.update();
    let messages = app.world().resource::<Bridge>().take_pending();
    assert_eq!(messages.len(), 3);
    let requests: Vec<Request> = messages
        .iter()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert!(matches!(&requests[0], Request::Intent(i) if i.jump && i.sequence == seq+1));
    assert!(matches!(&requests[1], Request::Operation{ sequence, .. } if *sequence == seq+2));
    let net = app.world().resource::<Network>();
    assert_eq!(net.waiting, Some((seq + 3, 42)));
    assert!(net.operations.is_empty() && net.refill.is_none());

    // 容量只够发送前一项，后一项留在原连接，代次切换后不得重发。
    let bridge = app.world().resource::<Bridge>();
    for _ in 0..63 {
        bridge.try_send(1, || Some(("queued".into(), ()))).unwrap();
    }
    app.world_mut()
        .resource_mut::<Network>()
        .operations
        .extend([
            Operation::Social(Social::Warp(13)),
            Operation::Social(Social::Warp(14)),
        ]);
    app.update();
    assert_eq!(app.world().resource::<Network>().operations.len(), 1);
    submit_actions(
        &mut app,
        2,
        Actions {
            jump: true,
            ..default()
        },
    );
    app.update();
    let bridge = app.world().resource::<Bridge>();
    assert_eq!(bridge.take_pending().len(), 64);
    let snapshot = make_snapshot(
        Hero::in_town(crate::town::SPAWN),
        Visit::start(),
        vec![],
        false,
        0,
    );
    bridge.inject(2, 1, 0, snapshot);
    app.update();
    assert!(app.world().resource::<Bridge>().take_pending().is_empty());
    assert!(app.world().resource::<Network>().operations.is_empty());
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
    projectile_matrix(crate::character::School::Archer);
}
#[test]
fn umbrella_prediction_matrix_one_authoritative_release() {
    projectile_matrix(crate::character::School::Umbrella);
}
#[test]
fn embroiderer_prediction_matrix_one_authoritative_slide() {
    projectile_matrix(crate::character::School::Embroiderer);
}
fn projectile_matrix(school: crate::character::School) {
    let embroidery = school == crate::character::School::Embroiderer;
    let umbrella = school == crate::character::School::Umbrella;
    let launched = |c: &crate::combat::Combat| {
        if embroidery {
            c.silk
                .as_ref()
                .and_then(|s| s.action)
                .filter(|a| a.slot == 1 && a.age >= 3)
                .map_or(0, |a| c.tick - u64::from(a.age) + 3)
        } else if umbrella {
            c.rain
                .as_ref()
                .and_then(|r| r.flight.as_ref())
                .map_or(0, |f| f.start)
        } else {
            c.bow.as_ref().map_or(0, |b| b.last_shot)
        }
    };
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
                                school: format!("{school:?}"),
                                profile: String::new(),
                                level: 1,
                                xp: 0,
                                gold: 0,
                            },
                        },
                    };
                    let mut batch = server.step(vec![cmd]);
                    if umbrella {
                        server.add_umbrella_observer();
                        batch.clear();
                    }
                    while !batch.iter().any(|frame| frame.actor == 1) {
                        batch = server.step(vec![]);
                    }
                    let init = batch.iter().find(|frame| frame.actor == 1).unwrap();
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
                    let mut seen = [false; 3];
                    let mut settled = false;
                    let mut loot = false;
                    for t in 0u64..=if umbrella { 282 } else { 184 } {
                        if t % (120 / hz) == 0 {
                            let mut latest = None;
                            while outgoing.front().is_some_and(|f| f.0 <= t) {
                                latest = outgoing.pop_front();
                            }
                            if let Some((_, tick, seq, snap)) = latest {
                                if ack == 0 && launched(&snap.2.combat) != 0 {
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
                                && launched(&app.world().get::<Hero>(entity).unwrap().combat) != 0
                            {
                                local = t / 2 + 1;
                            }
                            for raw in app.world().resource::<Bridge>().take_pending() {
                                if let Request::Intent(intent) = serde_json::from_str(&raw).unwrap()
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
                            let frames = server.step(events);
                            if umbrella && frames.len() == 2 {
                                let [a, b] = [1, 2].map(|id| {
                                    let f = frames.iter().find(|f| f.actor == id).unwrap();
                                    serde_json::from_str::<serde_json::Value>(&f.data).unwrap()
                                });
                                let flight = &a[2]["combat"]["rain"]["flight"];
                                assert_eq!(flight, &b[4][0][2]["combat"]["rain"]["flight"]);
                                assert_eq!(a[5], b[5]);
                                if let Some(age) = flight["age"].as_u64() {
                                    seen[if age < 22 {
                                        0
                                    } else if age < 94 {
                                        1
                                    } else {
                                        2
                                    }] = true;
                                } else if seen[2] {
                                    settled = true;
                                }
                                loot |= a[3]["drops"].as_array().is_some_and(|v| !v.is_empty());
                                assert!(b[3]["drops"].as_array().unwrap().is_empty());
                            }
                            for frame in frames.into_iter().filter(|f| f.actor == 1) {
                                let snap: Snapshot = serde_json::from_str(&frame.data).unwrap();
                                let shot = launched(&snap.2.combat);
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
                    if umbrella {
                        assert_eq!(seen, [true; 3]);
                        assert!(settled && loot, "return={settled}, drops={loot}");
                        assert_eq!(
                            server.mob_hp(Scene::Field(crate::scene::Region::Chama), 0),
                            0
                        );
                        assert_eq!(
                            launched(&app.world().get::<Hero>(entity).unwrap().combat),
                            0
                        );
                    }
                    let release = if embroidery {
                        press + 3
                    } else if umbrella {
                        press + 8
                    } else {
                        release
                    };
                    assert!(press > 0 && release > press && ack >= release && local > 0);
                    assert_eq!(launches, BTreeSet::from([release]));
                    rows.push_str(&format!("{hz},{rtt},{jitter},{prediction},{press},{release},{release},{ack},{local}\n"));
                }
            }
        }
    }
    if let Ok(dir) = std::env::var(if embroidery {
        "SWORDMAN_RECORD_EMBROIDERER"
    } else if umbrella {
        "SWORDMAN_RECORD_UMBRELLA"
    } else {
        "SWORDMAN_RECORD_ARCHER"
    }) {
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
            max_steady_error = max_steady_error.max(app.world().resource::<Network>().last_error);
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

#[test]
fn autopilot_and_hosting_follow_the_same_motion_as_mobs() {
    // 20 Hz snapshots, 120 Hz display. Stop both actors and miss the
    // first two stationary packets, then receive the authoritative stop.
    for hosting in [false, true] {
        let (mut app, entity) = client_app();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 120.,
        )));
        app.world_mut().resource_mut::<Network>().predict = true;
        if !hosting {
            app.world_mut()
                .entity_mut(entity)
                .insert(crate::input::InputCursor::default());
        }
        let region = crate::scene::Region::Chama;
        let scene = Scene::Field(region);
        let origin = region.origin();
        let mob_data = serde_json::to_vec(&Demon::new(0., 0., 100, 0)).unwrap();
        let mut path = Vec::new();
        let mut confirmed = Vec3::ZERO;
        for frame in 0..=144 {
            if frame % 6 == 0 && !matches!(frame, 84 | 90) {
                let x = frame.min(78) as f32 * 0.04;
                let mut hero = Hero::field(region, vec2(x, 5.));
                hero.stride = x;
                confirmed = hero.feet(1.);
                let mut mob: Demon = serde_json::from_slice(&mob_data).unwrap();
                mob.pos = confirmed + Vec3::X * 4.;
                mob.stride = x * crate::enemy::STRIDE_RATE;
                app.world().resource::<Bridge>().inject(
                    1,
                    100 + frame / 2,
                    0,
                    make_snapshot(hero, Visit { scene, ..default() }, vec![mob], hosting, 0),
                );
            }
            app.update();
            if frame == 0 && !hosting {
                app.world_mut()
                    .get_mut::<crate::auto::Pilot>(entity)
                    .unwrap()
                    .toggle();
            }
            let w = app.world();
            let hero = w.get::<Hero>(entity).unwrap();
            let net = w.resource::<Network>();
            let mob = &w.resource::<Arenas>().get(scene).mobs[0];
            let alpha = w.resource::<Time<Fixed>>().overstep_fraction();
            assert_eq!(hero.feet(1.), confirmed);
            assert_eq!(mob.pos, confirmed + Vec3::X * 4.);
            assert!(hosting || w.get::<crate::auto::Pilot>(entity).unwrap().enabled());
            path.push((
                hero.display_feet(alpha).x - origin.x,
                net.motion.pose(mob).0.x - origin.x - 4.,
            ));
        }
        let steps: Vec<_> = path[24..=78].windows(2).map(|p| p[1].0 - p[0].0).collect();
        let peak = steps.iter().copied().fold(0f32, f32::max);
        let stalled = steps.iter().filter(|&&d| d < 0.001).count();
        let reverse = path
            .windows(2)
            .map(|p| p[0].1 - p[1].1)
            .fold(0f32, f32::max);
        let drift = path[24..]
            .iter()
            .map(|(h, m)| (h - m).abs())
            .fold(0f32, f32::max);
        eprintln!(
            "hosting={hosting} peak={peak:.5} stalls={stalled}/{} mob_reverse={reverse:.5} relative_error={drift:.5}",
            steps.len()
        );
        assert!(peak < 0.055 && stalled == 0);
        assert!(reverse < 0.001 && drift < 0.002);
        assert!((path.last().unwrap().0 - 3.12).abs() < 0.001);
    }
}

#[test]
fn online_hunt_moves_and_hits_with_delayed_batched_snapshots() {
    use protocol::world::{Change, Command};
    use std::collections::VecDeque;
    let mut server = crate::authority::TestAuthority::new();
    server.join(1, 1, "行者1");
    server.prepare_hunt(1);
    let scene = Scene::Field(crate::scene::Region::Chama);
    let start = server.hero_feet(1);
    let (mut app, entity) = client_app();
    app.world_mut()
        .entity_mut(entity)
        .insert(crate::input::InputCursor::default());
    let first = (0..3).find_map(|_| server.step(vec![]).pop()).unwrap();
    app.world().resource::<Bridge>().inject(
        first.epoch,
        first.tick,
        first.ack,
        serde_json::from_str(&first.data).unwrap(),
    );
    app.update();
    app.world_mut()
        .get_mut::<crate::auto::Pilot>(entity)
        .unwrap()
        .toggle();
    let mut uplink = VecDeque::new();
    let mut downlink: VecDeque<(usize, protocol::world::Update)> = VecDeque::new();
    let mut last = start;
    let mut peak = Vec2::ZERO;
    let mut server_peak = Vec2::ZERO;
    let mut server_last = start;
    let magnitudes = |d: Vec3| vec2(d.xz().length(), d.y.abs());
    let mut confirmed = start;
    let mut batched = 0;
    for step in 0..150 {
        let mut arrivals = 0;
        while downlink.front().is_some_and(|(when, _)| *when <= step) {
            let (_, frame) = downlink.pop_front().unwrap();
            let snapshot: Snapshot = serde_json::from_str(&frame.data).unwrap();
            confirmed = snapshot.2.feet(1.);
            app.world()
                .resource::<Bridge>()
                .inject(frame.epoch, frame.tick, frame.ack, snapshot);
            arrivals += 1;
        }
        batched += usize::from(arrivals > 1);
        app.update();
        let w = app.world();
        let h = w.get::<Hero>(entity).unwrap();
        assert_eq!(h.feet(1.), confirmed);
        assert!(w.get::<crate::auto::Pilot>(entity).unwrap().enabled());
        let visible = h.display_feet(w.resource::<Time<Fixed>>().overstep_fraction());
        peak = peak.max(magnitudes(visible - last));
        last = visible;
        for raw in w.resource::<Bridge>().take_pending() {
            if let Request::Intent(i) = serde_json::from_str(&raw).unwrap() {
                uplink.push_back((
                    step + 2,
                    Command {
                        actor: 1,
                        epoch: i.epoch,
                        change: Change::Keys(i),
                    },
                ));
            }
        }
        let mut events = Vec::new();
        while uplink.front().is_some_and(|(when, _)| *when <= step) {
            events.push(uplink.pop_front().unwrap().1);
        }
        for frame in server.step(events) {
            let delay = [2, 6, 2, 3][(frame.tick / 3) as usize % 4];
            downlink.push_back((step + delay, frame));
        }
        let pos = server.hero_feet(1);
        server_peak = server_peak.max(magnitudes(pos - server_last));
        server_last = pos;
    }
    let moved = server.hero_feet(1).distance(start);
    let hp = server.mob_hp(scene, 0);
    eprintln!(
        "hunt moved={moved:.3} display_peak={peak:?} server_peak={server_peak:?} hp={hp} batched={batched}"
    );
    assert!(batched > 0 && moved > 0.8 && hp < 500);
    // The aerial plunge travels at 20 m/s. Compare both axes against
    // the actual simulation, allowing at most the 15% catch-up rate.
    assert!(peak.cmple(server_peak * 1.15 + Vec2::splat(0.001)).all());
}

#[test]
fn peer_umbrella_return_interpolates_smoothly_on_timeline() {
    let hand_y = crate::movement::HALF_HEIGHT;
    let peer_with_flight = |tick: u64, x: f32, flight: Option<(Vec3, u8)>| {
        let mut h = Hero::in_town(vec2(x, 0.));
        h.combat.tick = tick;
        let rain: crate::rain::Rain = serde_json::from_value(serde_json::json!({
            "action": null,
            "flight": flight.map(|(pos, age)| serde_json::json!({
                "start": 10,
                "pos": [pos.x, pos.y, pos.z],
                "age": age,
                "extended": false,
                "radius": 2.6,
                "target": [pos.x, pos.y, pos.z],
                "tier": 0,
                "air": false
            })),
            "guard": 0,
            "recast": 0,
            "haste": 0,
            "held": false,
            "request": null,
            "air_hits": 0,
            "mist": null
        }))
        .unwrap();
        h.combat.rain = Some(Box::new(rain));
        h
    };
    let origin = Hero::in_town(Vec2::ZERO).feet(1.);
    let mut tl = PeerTimeline::default();
    let h0 = peer_with_flight(100, 0., Some((origin + vec3(1.8, hand_y, 0.), 94)));
    let h1 = peer_with_flight(103, 0., Some((origin + vec3(0.6, hand_y, 0.), 97)));
    let h2 = peer_with_flight(106, 0., None);
    assert!(tl.push(300, h0.clone(), true, h0.feet(1.), 298.));
    assert!(tl.push(303, h1, true, h0.feet(1.), 299.));
    assert!(tl.push(306, h2, true, h0.feet(1.), 300.));

    let mut out = Hero::default();
    let mut prev_pos: Option<Vec3> = None;
    let mut distinct_positions = 0usize;
    for step in 0..=12 {
        let rt = 300. + step as f64 * 0.5;
        tl.sample_into(&mut out, rt, 1. / 120.);
        let hand = out.display_feet(1.) + Vec3::Y * hand_y;
        match out.display_rain().and_then(|r| r.flight) {
            Some(f) => {
                if let Some(prev) = prev_pos {
                    let delta = f.pos.distance(prev);
                    assert!(delta <= 0.25, "rt={rt} jump={delta:.4}");
                    if delta > 0.01 {
                        distinct_positions += 1;
                    }
                }
                prev_pos = Some(f.pos);
            }
            None => {
                if let Some(prev) = prev_pos.take() {
                    let remain = prev.distance(hand);
                    assert!(remain <= 0.25, "rt={rt} vanish_gap={remain:.4}");
                }
            }
        }
    }
    assert!(distinct_positions >= 6, "expected smooth 120 Hz steps, got {distinct_positions}");
    assert!(out.display_rain().unwrap().flight.is_none());
}

#[test]
fn rejected_peer_crowd_block_still_applies_local_state_and_ack() {
    let (mut app, entity) = client_app();
    let mut frame = make_snapshot(
        Hero::in_town(crate::town::SPAWN + Vec2::X * 4.),
        Visit::start(),
        vec![],
        false,
        0,
    );
    frame.0.progress.level = 37;
    frame.0.bag.gold = 918;
    frame.4 = Crowd::Packed("not-valid-base64!!!".into());
    app.world()
        .resource::<Bridge>()
        .inject(1, 12, 0, frame);
    app.update();
    assert_eq!(app.world().get::<Progress>(entity).unwrap().level, 37);
    assert_eq!(app.world().get::<Bag>(entity).unwrap().gold, 918);
    assert!(app.world().resource::<Network>().synced);
}
