use super::*;
use crate::scene::Region;
fn join(id: u64) -> Event {
    Event {
        actor: id,
        epoch: 1,
        change: Change::Join {
            name: format!("侠{id}"),
            saved: Save {
                school: "Swordsman".into(),
                profile: String::new(),
                level: 1,
                xp: 0,
                gold: 0,
            },
        },
    }
}
fn act(actor: u64, sequence: u32, s: Social) -> Event {
    Event {
        actor,
        epoch: 1,
        change: Change::Operation {
            sequence,
            data: serde_json::to_string(&Operation::Social(s)).unwrap(),
        },
    }
}
#[test]
fn channels_invites_transfer_and_rate_limits() {
    use Social::*;
    let mut d = District::default();
    d.step((1..=5).map(join).collect()).unwrap();
    for i in 2..=5 {
        d.step(vec![
            act(1, i, Invite(format!("侠{i}"))),
            act(i.into(), 1, Accept),
        ])
        .unwrap();
    }
    assert_eq!(d.player(1).social.party.len(), 4);
    assert!(d.player(5).social.party.is_empty());
    d.step(vec![
        act(1, 6, Lead("侠2".into())),
        act(3, 2, Leave),
        act(2, 2, Say(Channel::Team, "队聊".into())),
        act(2, 3, Say(Channel::World, "刷屏".into())),
    ])
    .unwrap();
    assert_eq!(d.player(4).social.party[0].0, 2);
    assert!(d.player(4).social.messages.back().unwrap().contains("队聊"));
    assert!(d.player(3).social.messages.is_empty());
    assert!(d.player(5).social.messages.is_empty());
    d.step(vec![
        act(4, 2, Block("侠1".into())),
        act(1, 7, Say(Channel::World, "世界消息".into())),
        act(5, 2, Say(Channel::Direct("侠3".into()), "密信".into())),
    ])
    .unwrap();
    assert!(d.player(3).social.messages.back().unwrap().contains("密信"));
    assert!(
        !d.player(4)
            .social
            .messages
            .iter()
            .any(|m| m.contains("世界消息"))
    );
    assert!(
        d.player(2)
            .social
            .messages
            .back()
            .unwrap()
            .contains("世界消息")
    );
    d.step(vec![act(2, 4, Disband)]).unwrap();
    assert!(d.player(1).social.party.is_empty());
}
#[test]
fn hundred_player_hotspot_overflow_transfer_rejoin_and_stale_input() {
    let mut d = District::default();
    d.step((1..=101).map(join).collect()).unwrap();
    assert_eq!(d.lines[&1].players.len(), 100);
    assert_eq!(d.routes[&101], 2);
    let mut motion = protocol::stream::Encoder::motion();
    let mut motion_receiver = protocol::stream::Decoder::default();
    let mut fields = protocol::stream::Encoder::fields();
    let mut field_receiver = protocol::stream::Decoder::default();
    let mut sparse = protocol::stream::Encoder::sparse();
    let mut receiver = protocol::stream::Decoder::default();
    let mut encoder = protocol::stream::Encoder::default();
    let mut decoder = protocol::stream::Decoder::default();
    let mut bytes = 0;
    let mut full = 0;
    let start = std::time::Instant::now();
    for i in 1..=30 {
        let events = if i == 1 {
            (1..=100)
                .map(|actor| {
                    let mut e = super::super::tests::keys(actor, 1, 0);
                    if let Change::Keys(a) = &mut e.change {
                        a.axis = [1, 0];
                    }
                    e
                })
                .collect()
        } else {
            vec![]
        };
        let frames = d.step(events).unwrap();
        // Key changes pull the 100 movers' snapshots forward, so only
        // steps that snapshot the whole crowd are compared.
        if frames.len() != 101 {
            continue;
        }
        full += 1;
        let f = frames.iter().find(|x| x.actor == 1).unwrap();
        let wire = encoder.encode(f);
        let (tick, picture) = decoder.decode(&wire, f.epoch).unwrap();
        let restored = receiver.decode(&sparse.encode(f), f.epoch).unwrap();
        assert_eq!(
            field_receiver.decode(&fields.encode(f), f.epoch).unwrap(),
            restored
        );
        assert_eq!(
            motion_receiver.decode(&motion.encode(f), f.epoch).unwrap(),
            restored
        );
        assert_eq!(restored.0, tick);
        assert_eq!(restored.1, picture);
        assert_eq!(tick, f.tick);
        assert_eq!(crate::multiplayer::peer_count(&picture), 99);
        bytes += f.legacy().len();
        assert_eq!(crate::multiplayer::peer_count(&f.legacy()), 99);
        assert_eq!(
            crate::multiplayer::peer_count(
                &frames.iter().find(|x| x.actor == 101).unwrap().legacy()
            ),
            0
        );
    }
    assert!(full >= 5, "{full}");
    eprintln!(
        "30 district ticks {:?}, 10 actor payloads {bytes} bytes",
        start.elapsed()
    );
    d.step(vec![
        act(101, 1, Social::Line(1)),
        act(1, 2, Social::Say(Channel::Nearby, "同图".into())),
    ])
    .unwrap();
    d.step(vec![]).unwrap();
    assert_eq!(d.routes[&101], 2);
    assert!(
        !d.player(101)
            .social
            .messages
            .iter()
            .any(|x| x.contains("同图"))
    );
    d.step(vec![act(1, 3, Social::Line(2))]).unwrap();
    let saved = loop {
        let f = d.step(vec![]).unwrap();
        if let Some(x) = f.into_iter().find(|x| x.actor == 1) {
            break x.saved;
        }
    };
    assert_eq!(d.routes[&1], 2);
    assert_eq!(d.player(1).binding.accepted, 3);
    d.step(vec![Event {
        actor: 1,
        epoch: 1,
        change: Change::Leave,
    }])
    .unwrap();
    d.step(vec![
        Event {
            actor: 1,
            epoch: 2,
            change: Change::Join {
                name: "侠1".into(),
                saved,
            },
        },
        act(1, 10, Social::Line(1)),
    ])
    .unwrap();
    d.step(vec![]).unwrap();
    assert_eq!(d.routes[&1], 2);
    assert_eq!(d.player(1).binding.accepted, 0);
}

#[test]
fn party_telemetry_syncs_across_scenes_and_lines_and_clears_on_leave() {
    use Social::*;
    let mut d = District::default();
    d.step((1..=3).map(join).collect()).unwrap();
    d.step(vec![
        act(1, 1, Invite("侠2".into())),
        act(2, 1, Accept),
        act(1, 2, Invite("侠3".into())),
        act(3, 1, Accept),
    ])
    .unwrap();
    // Move actor 2 to Pine field, actor 3 to line 2.
    {
        let r = d.lines.get_mut(&1).unwrap();
        let e2 = r.players[&2].entity;
        let w = r.app.world_mut();
        w.resource_mut::<Arenas>()
            .get_mut(Scene::Field(Region::Pine));
        *w.get_mut::<Visit>(e2).unwrap() = Visit {
            scene: Scene::Field(Region::Pine),
            ..default()
        };
        w.get_mut::<Hero>(e2)
            .unwrap()
            .reset_to(Hero::field(Region::Pine, vec2(12., 34.)));
    }
    d.transfer_line(3, 1, 2, Scene::Town);
    let mut frames = d.step(vec![]).unwrap();
    // 换线时跨线缓存本步就应更新。成员列表在观察者的首张快照中刷新，
    // 上一步若已提前确认组队操作，则本步受两步最小间隔约束。
    assert_eq!(d.remote_mates[&2].scene, Scene::Field(Region::Pine));
    assert_eq!(d.remote_mates[&3].line, 2);
    for _ in 0..3 {
        if frames.iter().any(|f| f.actor == 1) {
            break;
        }
        frames = d.step(vec![]).unwrap();
    }
    assert!(frames.iter().any(|f| f.actor == 1));
    let m1 = &d.player(1).social.members;
    assert_eq!(m1.len(), 2);
    let m2 = m1.iter().find(|m| m.id == 2).unwrap();
    assert_eq!(m2.line, 1);
    assert_eq!(m2.scene, Scene::Field(Region::Pine));
    assert!((m2.pos[0] - 12.).abs() <= 0.25 && (m2.pos[1] - 34.).abs() <= 0.25);
    let m3 = m1.iter().find(|m| m.id == 3).unwrap();
    assert_eq!(m3.line, 2);
    assert_eq!(m3.scene, Scene::Town);
    d.step(vec![act(2, 2, Leave)]).unwrap();
    assert_eq!(d.player(1).social.members.len(), 1);
    assert!(d.player(2).social.members.is_empty());
    d.step(vec![act(1, 3, Disband)]).unwrap();
    assert!(d.player(1).social.members.is_empty());
    assert!(d.player(3).social.members.is_empty());
}

#[test]
fn cross_line_positions_follow_snapshot_cadence_and_forced_transfers() {
    use Social::*;
    let mut d = District::default();
    d.step((1..=3).map(join).collect()).unwrap();
    d.transfer_line(3, 1, 2, Scene::Town);
    d.step(vec![act(1, 1, Invite("侠2".into())), act(2, 1, Accept)])
        .unwrap();
    d.step(vec![]).unwrap();
    assert!(d.remote_mates.is_empty());
    assert_eq!(d.player(1).social.members[0].line, 1);

    // Transfer just after a scheduled snapshot, then request a forced frame.
    d.transfer_line(2, 1, 2, Scene::Town);
    d.lines.get_mut(&1).unwrap().force.insert(1);
    d.step(vec![]).unwrap();
    assert_eq!(d.player(1).social.members[0].line, 2);
    assert_eq!(d.remote_mates.len(), 2);
    let last = d.remote_mates[&2].pos;
    let r = d.lines.get_mut(&2).unwrap();
    let e = r.players[&2].entity;
    r.app
        .world_mut()
        .get_mut::<Hero>(e)
        .unwrap()
        .reset_to(Hero::in_city(Scene::Town, vec2(6., 3.)));
    d.step(vec![]).unwrap();
    assert_eq!(d.remote_mates[&2].pos, last);
    d.step(vec![]).unwrap();
    assert_ne!(d.remote_mates[&2].pos, last);
    assert_eq!(d.player(1).social.members[0].pos, d.remote_mates[&2].pos);

    d.transfer_line(2, 2, 1, Scene::Town);
    d.lines.get_mut(&1).unwrap().force.insert(1);
    d.step(vec![]).unwrap();
    assert!(d.remote_mates.is_empty());
    assert_eq!(d.player(1).social.members[0].line, 1);
}

#[test]
fn portable_warp_moves_to_safe_spot_across_maps_and_lines_with_gates() {
    use Social::*;
    let mut d = District::default();
    d.step((1..=4).map(join).collect()).unwrap();
    d.step(vec![
        act(1, 1, Invite("侠2".into())),
        act(2, 1, Accept),
        act(1, 2, Invite("侠3".into())),
        act(3, 1, Accept),
    ])
    .unwrap();
    // Same-line cross-map warp from Town to Pine (no waypoint discovery required).
    {
        let r = d.lines.get_mut(&1).unwrap();
        let e2 = r.players[&2].entity;
        let w = r.app.world_mut();
        w.resource_mut::<Arenas>()
            .get_mut(Scene::Field(Region::Pine));
        *w.get_mut::<Visit>(e2).unwrap() = Visit {
            scene: Scene::Field(Region::Pine),
            ..default()
        };
        let target_pos = vec2(0., 30.);
        w.get_mut::<Hero>(e2)
            .unwrap()
            .reset_to(Hero::field(Region::Pine, target_pos));
    }
    d.step(vec![act(1, 3, Warp(2))]).unwrap();
    assert_eq!(d.scene(1), Scene::Field(Region::Pine));
    {
        let r = &d.lines[&1];
        let e1 = r.players[&1].entity;
        let e2 = r.players[&2].entity;
        let p1 = r
            .app
            .world()
            .get::<Visit>(e1)
            .unwrap()
            .position(r.app.world().get::<Hero>(e1).unwrap());
        let p2 = r
            .app
            .world()
            .get::<Visit>(e2)
            .unwrap()
            .position(r.app.world().get::<Hero>(e2).unwrap());
        assert!(Region::Pine.walkable(p1));
        assert!(p1.distance(p2) <= 4.0);
    }
    // Too close (≤ 4m) is rejected with helpful note.
    d.step(vec![act(1, 4, Warp(2))]).unwrap();
    assert!(d.player(1).social.messages.back().unwrap().contains("身旁"));
    // Non-teammate rejected.
    d.step(vec![act(1, 5, Warp(4))]).unwrap();
    assert!(d.player(1).social.messages.back().unwrap().contains("队友"));
    // Elevated ramp / raised route check: terrain height is applied.
    {
        let r = d.lines.get_mut(&1).unwrap();
        let e2 = r.players[&2].entity;
        let e1 = r.players[&1].entity;
        let (track, _) = crate::terrain::raised_route(Region::Pine).unwrap();
        let mid = track[track.len() / 2];
        let h_mid = crate::terrain::height(Region::Pine, mid);
        let w = r.app.world_mut();
        let mut h2 = Hero::field(Region::Pine, mid);
        if h_mid > 0. {
            h2.lift_to(h_mid);
        }
        w.get_mut::<Hero>(e2).unwrap().reset_to(h2);
        w.get_mut::<Hero>(e1)
            .unwrap()
            .reset_to(Hero::field(Region::Pine, vec2(0., 13.)));
    }
    d.step(vec![act(1, 6, Warp(2))]).unwrap();
    {
        let r = &d.lines[&1];
        let h1 = r.app.world().get::<Hero>(r.players[&1].entity).unwrap();
        let v1 = r.app.world().get::<Visit>(r.players[&1].entity).unwrap();
        let expected_y = crate::terrain::height(Region::Pine, v1.position(h1));
        assert!((h1.support_y - expected_y).abs() < 0.01);
    }
    // Cross-line warp merges caller onto target's line.
    d.transfer_line(3, 1, 2, Scene::Town);
    d.step(vec![act(1, 7, Warp(3))]).unwrap();
    assert_eq!(d.routes[&1], 2);
    assert_eq!(d.scene(1), Scene::Town);
    // City level gate blocks Lv.1 warping to Chixia (Lv.50).
    {
        let r = d.lines.get_mut(&2).unwrap();
        let e3 = r.players[&3].entity;
        let w = r.app.world_mut();
        w.resource_mut::<Arenas>().get_mut(Scene::Chixia);
        *w.get_mut::<Visit>(e3).unwrap() = Visit::in_city(crate::scene::City::Chixia);
        w.get_mut::<Hero>(e3)
            .unwrap()
            .reset_to(Hero::in_city(Scene::Chixia, crate::town::SPAWN));
    }
    d.step(vec![act(1, 8, Warp(3))]).unwrap();
    assert_eq!(d.scene(1), Scene::Town);
    assert!(
        d.player(1)
            .social
            .messages
            .back()
            .unwrap()
            .contains("Lv.50")
    );
    // Gorge north gate blocks caller without clues.
    {
        let r = d.lines.get_mut(&2).unwrap();
        let e3 = r.players[&3].entity;
        let w = r.app.world_mut();
        w.resource_mut::<Arenas>()
            .get_mut(Scene::Field(Region::Gorge));
        *w.get_mut::<Visit>(e3).unwrap() = Visit {
            scene: Scene::Field(Region::Gorge),
            ..default()
        };
        w.get_mut::<Hero>(e3)
            .unwrap()
            .reset_to(Hero::field(Region::Gorge, vec2(0., 20.)));
    }
    d.step(vec![act(1, 9, Warp(3))]).unwrap();
    assert_eq!(d.scene(1), Scene::Town);
    assert!(d.player(1).social.messages.back().unwrap().contains("线索"));
    // Airborne caller rejected.
    {
        let r = d.lines.get_mut(&2).unwrap();
        let e3 = r.players[&3].entity;
        let e1 = r.players[&1].entity;
        let w = r.app.world_mut();
        *w.get_mut::<Visit>(e3).unwrap() = Visit {
            scene: Scene::Field(Region::Pine),
            ..default()
        };
        w.get_mut::<Hero>(e3)
            .unwrap()
            .reset_to(Hero::field(Region::Pine, vec2(0., 30.)));
        w.get_mut::<Hero>(e1).unwrap().grounded = false;
    }
    d.step(vec![act(1, 10, Warp(3))]).unwrap();
    assert_eq!(d.scene(1), Scene::Town);
    // Dead caller rejected.
    {
        let r = d.lines.get_mut(&2).unwrap();
        let e1 = r.players[&1].entity;
        let mut h1 = r.app.world_mut().get_mut::<Hero>(e1).unwrap();
        h1.grounded = true;
        h1.combat.life = 0;
    }
    d.step(vec![act(1, 11, Warp(3))]).unwrap();
    assert_eq!(d.scene(1), Scene::Town);
    // Target in Court rejected.
    {
        let r = d.lines.get_mut(&2).unwrap();
        let e1 = r.players[&1].entity;
        let e3 = r.players[&3].entity;
        let w = r.app.world_mut();
        w.get_mut::<Hero>(e1).unwrap().combat.life = 10;
        *w.get_mut::<Visit>(e3).unwrap() = Visit {
            scene: Scene::Court(1),
            ..default()
        };
        w.get_mut::<Hero>(e3).unwrap().reset_to(Hero::default());
    }
    d.step(vec![act(1, 12, Warp(3))]).unwrap();
    assert_eq!(d.scene(1), Scene::Town);
    assert!(
        d.player(1)
            .social
            .messages
            .back()
            .unwrap()
            .contains("演武场")
    );
    // Full line rejects cross-line warp.
    let mut d_full = District::default();
    d_full.step((1..=101).map(join).collect()).unwrap();
    d_full
        .step(vec![act(1, 1, Invite("侠101".into())), act(101, 1, Accept)])
        .unwrap();
    d_full.step(vec![act(101, 2, Warp(1))]).unwrap();
    assert_eq!(d_full.routes[&101], 2);
    assert!(
        d_full
            .player(101)
            .social
            .messages
            .back()
            .unwrap()
            .contains("已满")
    );
}

#[test]
fn party_warp_respects_duels_hit_stop_and_cross_line_combat() {
    let mut d = District::default();
    d.step((1..=2).map(join).collect()).unwrap();
    d.step(vec![
        act(1, 1, Social::Invite("侠2".into())),
        act(2, 1, Social::Accept),
    ])
    .unwrap();
    d.transfer_line(2, 1, 2, Scene::Town);
    let scene = Scene::Field(Region::Sun);
    {
        let r = d.lines.get_mut(&1).unwrap();
        let e = r.players[&1].entity;
        let w = r.app.world_mut();
        w.resource_mut::<Arenas>().get_mut(scene);
        *w.get_mut::<Visit>(e).unwrap() = Visit { scene, ..default() };
        w.get_mut::<Progress>(e).unwrap().level = 100;
        let center = Region::Sun.boss_home().unwrap();
        w.get_mut::<Hero>(e)
            .unwrap()
            .reset_to(Hero::field(Region::Sun, center));
        let h = w.get::<Hero>(e).unwrap();
        assert_eq!(
            crate::recall::unavailable(
                h,
                w.get::<Visit>(e).unwrap(),
                crate::character::InnId::RAIN,
                w.resource::<Arenas>().get(scene)
            ),
            Some("决战中无法施展")
        );
    }
    d.edit(1).travel.combat = 300;
    d.step(vec![act(1, 2, Social::Warp(2))]).unwrap();
    assert_eq!(d.scene(1), scene);
    assert_eq!(d.routes[&1], 1);
    assert!(d.player(1).social.messages.back().unwrap().contains("决战"));
    let r = d.lines.get_mut(&1).unwrap();
    let e = r.players[&1].entity;
    r.app
        .world_mut()
        .get_mut::<Hero>(e)
        .unwrap()
        .reset_to(Hero::field(Region::Sun, Region::Sun.entry()));
    d.dispatch(act(1, 3, Social::Warp(2))).unwrap();
    assert_eq!(d.routes[&1], 1);
    assert!(d.player(1).social.messages.back().unwrap().contains("脱战"));
    d.edit(1).travel.combat = 0;
    d.lines
        .get_mut(&1)
        .unwrap()
        .app
        .world_mut()
        .get_mut::<Hero>(e)
        .unwrap()
        .combat
        .stop = 1;
    d.dispatch(act(1, 4, Social::Warp(2))).unwrap();
    assert_eq!(d.routes[&1], 1);
    assert!(d.player(1).social.messages.back().unwrap().contains("硬直"));
    d.lines
        .get_mut(&1)
        .unwrap()
        .app
        .world_mut()
        .get_mut::<Hero>(e)
        .unwrap()
        .combat
        .stop = 0;
    d.dispatch(act(1, 5, Social::Warp(2))).unwrap();
    assert_eq!(d.routes[&1], 2);
}

#[test]
fn notice_holds_members_even_between_snapshots_and_mixed_changes_hold_everyone() {
    use game_core::community::Action;
    let mut d = District::default();
    d.step((1..=4).map(join).collect()).unwrap();
    d.directory.act(1, Action::Found, "青墨").unwrap();
    d.directory.act(2, Action::Apply, "青墨").unwrap();
    d.directory.act(1, Action::Approve, "侠2").unwrap();
    d.refresh = true;
    d.step(vec![]).unwrap();
    d.step(vec![act(
        1,
        1,
        Social::Directory(Action::Notice, "新公告".into()),
    )])
    .unwrap();
    assert_eq!(d.directory_wait, Some([1, 2].into()));
    d.dirty = false;
    d.directory_wait = None;
    d.step(vec![
        act(3, 1, Social::Block("侠4".into())),
        act(4, 1, Social::Directory(Action::Found, "归云".into())),
    ])
    .unwrap();
    assert_eq!(d.directory_wait, Some([3, 4].into()));
    d.forget_character(99);
    d.step(vec![act(
        1,
        2,
        Social::Directory(Action::Notice, "再改".into()),
    )])
    .unwrap();
    assert!(d.dirty && d.directory_wait.is_none());
}

#[test]
fn new_sequences_acknowledge_unchanged_keys_and_social_without_replaying_old_input() {
    use crate::authority::tests::keys;
    let mut d = District::default();
    d.step(vec![join(1), join(2)]).unwrap();
    d.step(vec![]).unwrap();
    assert_eq!(d.step(vec![]).unwrap().len(), 2); // 第三步常规快照
    assert!(d.step(vec![keys(1, 1, 0)]).unwrap().is_empty());
    let frames = d
        .step(vec![
            keys(1, 2, 0),
            act(2, 1, Social::Say(Channel::World, "甲".into())),
        ])
        .unwrap();
    assert_eq!(
        frames
            .iter()
            .map(|f| (f.actor, f.tick, f.ack))
            .collect::<Vec<_>>(),
        [(1, 5, 2), (2, 5, 1)]
    );
    assert!(d.step(vec![keys(1, 1, 0)]).unwrap().is_empty());
    assert!(d.step(vec![keys(1, 2, 0)]).unwrap().is_empty());
    let frames = d.step(vec![keys(1, 3, 0)]).unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].tick, frames[0].ack), (8, 3));
}

#[test]
fn watchers_refresh_matches_full_roster_after_join_and_leave() {
    use game_core::community::Action;
    let mut d = District::default();
    let join_epoch = |id: u64, epoch: u32| Event {
        actor: id,
        epoch,
        change: Change::Join {
            name: format!("友{id}"),
            saved: Save {
                school: "Swordsman".into(),
                profile: String::new(),
                level: 1,
                xp: id as i64,
                gold: 0,
            },
        },
    };
    for id in [1, 2, 3] {
        d.directory.names.insert(id, format!("友{id}"));
    }
    d.directory.act(1, Action::Request, "友2").unwrap();
    d.directory.act(2, Action::Accept, "友1").unwrap();
    d.directory.act(1, Action::Found, "青墨").unwrap();
    d.directory.act(3, Action::Apply, "青墨").unwrap();
    d.directory.act(1, Action::Approve, "友3").unwrap();

    d.step(vec![join_epoch(1, 1), join_epoch(2, 1), join_epoch(3, 1)])
        .unwrap();
    for id in [1, 2, 3] {
        let expected = d.directory.roster(id, |i| d.routes.contains_key(&i));
        assert!(
            d.player(id).social.roster == expected,
            "roster mismatch after join for actor {id}"
        );
    }
    d.step(vec![Event {
        actor: 1,
        epoch: 1,
        change: Change::Leave,
    }])
    .unwrap();
    for id in [2, 3] {
        let expected = d.directory.roster(id, |i| d.routes.contains_key(&i));
        assert!(
            d.player(id).social.roster == expected,
            "roster mismatch after leave for actor {id}"
        );
    }
    d.step(vec![join_epoch(1, 2)]).unwrap();
    for id in [1, 2, 3] {
        let expected = d.directory.roster(id, |i| d.routes.contains_key(&i));
        assert!(
            d.player(id).social.roster == expected,
            "roster mismatch after rejoin for actor {id}"
        );
    }
}

#[test]
fn renamed_character_updates_pending_requests_on_join() {
    use game_core::community::Action;
    let mut d = District::default();
    d.directory.names.insert(1, "旧名".into());
    d.directory.names.insert(2, "侠2".into());
    d.directory.act(1, Action::Request, "侠2").unwrap();
    d.step(vec![join(2)]).unwrap();
    assert_eq!(d.player(2).social.roster.contacts[0].0, "旧名");
    d.step(vec![join(1)]).unwrap();
    assert_eq!(d.player(2).social.roster.contacts[0].0, "侠1");
}

#[test]
fn ungraceful_disconnect_restores_line_party_and_hosting_within_grace_window_unlike_explicit_leave() {
    let mut d = District::default();
    d.step(vec![join(1), join(2)]).unwrap();
    d.edit(1).travel.combat = 0;
    d.edit(2).travel.combat = 0;
    d.step(vec![
        act(1, 1, Social::Line(3)),
        act(2, 1, Social::Line(3)),
    ])
    .unwrap();
    d.step(vec![act(1, 2, Social::Invite("侠2".into()))]).unwrap();
    d.step(vec![act(2, 2, Social::Accept)]).unwrap();
    assert_eq!(d.player(1).social.party.len(), 2);

    // Move actor 2 into field and enable hosting, then trigger an ungraceful Disconnect.
    {
        let r = d.lines.get_mut(&3).unwrap();
        let e = r.players[&2].entity;
        *r.app.world_mut().get_mut::<Visit>(e).unwrap() = Visit {
            scene: Scene::Field(Region::Chama),
            ..default()
        };
    }
    d.step(vec![act(2, 3, Social::Host(true))]).unwrap();
    assert!(d.hosts.contains_key(&2));
    let mut saved = None;
    for _ in 0..4 {
        for report in d.step(vec![]).unwrap() {
            if report.actor == 2 {
                saved = Some(report.saved);
            }
        }
        if saved.is_some() {
            break;
        }
    }
    let saved = saved.expect("actor 2 field snapshot");
    d.step(vec![Event {
        actor: 2,
        epoch: 1,
        change: Change::Disconnect,
    }])
    .unwrap();
    assert!(!d.routes.contains_key(&2));
    assert!(!d.hosts.contains_key(&2));

    // Reconnect actor 2 within 60s on epoch 2 in field: restores line 3, 2-player party, and hosting.
    d.step(vec![Event {
        actor: 2,
        epoch: 2,
        change: Change::Join {
            name: "侠2".into(),
            saved: saved.clone(),
        },
    }])
    .unwrap();
    assert_eq!(d.routes[&2], 3);
    assert_eq!(
        d.player(1).social.party,
        vec![(1, "侠1".into()), (2, "侠2".into())]
    );
    assert!(d.hosts.contains_key(&2));

    // Explicit Change::Leave clears grace so a subsequent join starts clean without auto-party/hosting.
    d.step(vec![Event {
        actor: 2,
        epoch: 2,
        change: Change::Leave,
    }])
    .unwrap();
    d.step(vec![Event {
        actor: 2,
        epoch: 3,
        change: Change::Join {
            name: "侠2".into(),
            saved,
        },
    }])
    .unwrap();
    assert!(d.player(2).social.party.is_empty());
    assert!(!d.hosts.contains_key(&2));
}

#[test]
fn motion_projection_keeps_committed_economy_and_ack_while_advancing_live_tick() {
    let mut d = District::default();
    let mut f1 = d.step(vec![join(1)]).unwrap().into_iter().next();
    while f1.is_none() {
        f1 = d.step(vec![]).unwrap().into_iter().next();
    }
    let f1 = f1.unwrap();
    // Mutate uncommitted gold & sequence, step to next snapshot tick, and project from f1.
    {
        let r = d.lines.get_mut(&1).unwrap();
        let e = r.players[&1].entity;
        r.app.world_mut().get_mut::<Bag>(e).unwrap().gold = 9999;
    }
    let mut f2 = None;
    for seq in 1..=4 {
        let out = d
            .step(vec![crate::authority::tests::keys(1, seq, 0)])
            .unwrap();
        if let Some(frame) = out.into_iter().next() {
            f2 = Some(frame);
            break;
        }
    }
    let live = f2.unwrap();
    assert!(live.ack > f1.ack && live.tick > f1.tick);
    let projected = crate::authority::project_motion_frame(&f1, &live).unwrap();
    assert_eq!(projected.tick, live.tick);
    assert_eq!(projected.ack, f1.ack);
    let (profile, ..): (crate::save::Profile, serde::de::IgnoredAny, serde::de::IgnoredAny, serde::de::IgnoredAny, serde::de::IgnoredAny, serde::de::IgnoredAny, serde::de::IgnoredAny) =
        serde_json::from_str(&projected.data).unwrap();
    assert_eq!(profile.bag.gold, 0);
}
