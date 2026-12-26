use super::*;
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
