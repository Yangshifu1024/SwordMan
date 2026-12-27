use super::*;
use crate::{
    endgame::{Trial, arena::Phase},
    multiplayer::{Challenge, Snapshot},
};
use game_core::community::Action;

fn setup(count: u64) -> District {
    roster(count, false)
}
fn roster(count: u64, mixed: bool) -> District {
    roster_with(count, if mixed { "Archer" } else { "Swordsman" })
}
fn roster_with(count: u64, school: &str) -> District {
    classes(count, &[school, "Swordsman"])
}
fn mixed_party(count: u64) -> District {
    classes(count, &["Embroiderer", "Swordsman", "Archer", "Umbrella"])
}
fn classes(count: u64, schools: &[&str]) -> District {
    let mut d = District::default();
    for actor in 1..=count {
        d.dispatch(Event {
            actor,
            epoch: 1,
            change: Change::Join {
                name: format!("客{actor}"),
                saved: Save {
                    school: schools[(actor as usize - 1) % schools.len()].into(),
                    profile: String::new(),
                    level: 200,
                    xp: 0,
                    gold: 0,
                },
            },
        })
        .unwrap();
    }
    for _ in 0..6 {
        d.step(vec![]).unwrap();
    }
    d
}
fn send(d: &mut District, actor: u64, op: Operation) {
    let p = d.player(actor);
    d.dispatch(Event {
        actor,
        epoch: p.binding.epoch,
        change: Change::Operation {
            sequence: p.binding.accepted + 1,
            data: serde_json::to_string(&op).unwrap(),
        },
    })
    .unwrap()
}
fn social(d: &mut District, id: u64, action: Social) {
    send(d, id, Operation::Social(action))
}
fn frames(d: &mut District) -> Vec<Report> {
    loop {
        let v = d.step(vec![]).unwrap();
        if !v.is_empty() {
            return v;
        }
    }
}
fn rejoin(d: &mut District, f: &Report) {
    let id = f.actor;
    d.dispatch(Event {
        actor: id,
        epoch: f.epoch,
        change: Change::Leave,
    })
    .unwrap();
    d.dispatch(Event {
        actor: id,
        epoch: f.epoch + 1,
        change: Change::Join {
            name: format!("客{id}"),
            saved: f.saved.clone(),
        },
    })
    .unwrap();
}
fn distinct_spawns(d: &District) {
    let realm = &d.lines[&1];
    let positions = realm
        .players
        .values()
        .map(|p| realm.app.world().get::<Hero>(p.entity).unwrap().feet(1.))
        .collect::<Vec<_>>();
    for (n, p) in positions.iter().enumerate() {
        assert!(positions[..n].iter().all(|q| p.distance(*q) > 1.));
    }
}
fn finish(d: &mut District, s: Scene) {
    let mut arenas = d
        .lines
        .get_mut(&1)
        .unwrap()
        .app
        .world_mut()
        .resource_mut::<Arenas>();
    let a = arenas.get_mut(s);
    a.trial.as_mut().unwrap().phase = Phase::Fight;
    for m in &mut a.mobs {
        m.hp = 0;
    }
}
#[test]
fn all_six_trials_roundtrip_the_original_ledger_and_visible_room() {
    use crate::character::School;
    check_trials(School::Swordsman);
    check_trials(School::Archer);
}
#[test]
fn umbrella_six_trials() {
    check_trials(crate::character::School::Umbrella);
}
#[test]
fn embroiderer_six_trials() {
    check_trials(crate::character::School::Embroiderer);
}
fn check_trials(school: crate::character::School) {
    for t in Trial::ALL {
        let mut d = roster_with(1, &format!("{school:?}"));
        send(&mut d, 1, Operation::Challenge(Challenge::Enter(t, true)));
        let room = d.scene(1);
        assert!(matches!(room,Scene::Trial(_,kind) if kind==t));
        let first = frames(&mut d);
        let (_, v, _, _, _, _, social) = serde_json::from_str::<Snapshot>(&first[0].data).unwrap();
        assert_eq!(v.scene, room);
        assert!(social.run.is_some());
        // Snow has three independent defences. Completing a wave must
        // advance the flag without paying the final reward early.
        if t == Trial::Snow {
            for _ in 0..2 {
                finish(&mut d, room);
                frames(&mut d);
                assert!(d.player(1).ledger.empty());
            }
        }
        finish(&mut d, room);
        let mut original = Profile::fresh(crate::character::CharacterId(1), school);
        original.progress.level = 200;
        crate::endgame::rewards::award(&mut original, t, 1, 0).unwrap();
        let paid = frames(&mut d);
        let later = frames(&mut d);
        let after: Record = serde_json::from_str(&later[0].saved.profile).unwrap();
        assert_eq!(after.profile.progress, original.progress);
        assert_eq!(after.profile.bag, original.bag);
        let record: Record = serde_json::from_str(&paid[0].saved.profile).unwrap();
        assert_eq!(record.profile.endgame, original.endgame);
        assert_eq!(record.profile.bag, original.bag);
        assert_eq!(record.profile.progress, original.progress);
        rejoin(&mut d, &paid[0]);
        assert_eq!(d.scene(1), Scene::Town);
        assert_eq!(d.player(1).ledger, original.endgame);
    }
}
#[test]
fn group_votes_recheck_membership_resume_only_live_rooms_and_pay_once() {
    group_payout(roster(4, true));
}
#[test]
fn embroiderer_leads_a_four_school_party_through_rejoin_and_payout() {
    group_payout(mixed_party(4));
}
fn group_payout(mut d: District) {
    for id in 2..=4 {
        social(&mut d, 1, Social::Invite(format!("客{id}")));
        social(&mut d, id, Social::Accept);
    }
    social(&mut d, 1, Social::Propose(Trial::Flood));
    let token = d.player(2).social.proposal.unwrap().0;
    social(&mut d, 2, Social::Ready(token, false));
    frames(&mut d);
    assert!(d.votes.is_empty());
    social(&mut d, 1, Social::Propose(Trial::Flood));
    let current = d.player(2).social.proposal.unwrap().0;
    social(&mut d, 2, Social::Ready(token, true));
    for id in 3..=4 {
        social(&mut d, id, Social::Ready(current, true));
    }
    frames(&mut d);
    assert_eq!(d.scene(1), Scene::Town);
    social(&mut d, 2, Social::Ready(current, true));
    let joined = frames(&mut d);
    distinct_spawns(&d);
    let room = d.scene(1);
    assert!(matches!(room, Scene::Trial(_, Trial::Flood)));
    for id in 2..=4 {
        assert_eq!(d.scene(id), room)
    }
    rejoin(&mut d, &joined[0]);
    assert_eq!(d.scene(1), room);
    assert_eq!(d.player(2).social.party[0].0, 2);
    let before = d.lines[&1]
        .app
        .world()
        .resource::<Arenas>()
        .get(room)
        .trial
        .as_ref()
        .unwrap()
        .tick;
    d.step(vec![]).unwrap();
    let after = d.lines[&1]
        .app
        .world()
        .resource::<Arenas>()
        .get(room)
        .trial
        .as_ref()
        .unwrap()
        .tick;
    assert_eq!(after, before + 1);
    finish(&mut d, room);
    let paid = frames(&mut d);
    frames(&mut d);
    for i in 1..=4 {
        assert_eq!(d.player(i).ledger.clears[1], 1);
    }
    rejoin(&mut d, &paid[1]);
    assert_eq!(d.scene(2), Scene::Town);
    assert_eq!(d.player(2).ledger.clears[1], 1);
}
#[test]
fn hundred_raid_participants_have_one_boss_and_individual_eligibility() {
    raid_payout(roster(100, true));
}
#[test]
fn embroiderer_mixed_raid_checks_death_credit_and_line_switch() {
    raid_payout(mixed_party(100));
}
fn raid_payout(mut d: District) {
    for id in 1..=100 {
        social(&mut d, id, Social::Raid);
    }
    distinct_spawns(&d);
    let scene = d.scene(1);
    assert!(matches!(scene, Scene::Trial(_, Trial::Wind)));
    assert!((1..=100).all(|id| d.scene(id) == scene));
    let r = d.lines.get_mut(&1).unwrap();
    let w = r.app.world_mut();
    let boss = &w.resource::<Arenas>().get(scene).mobs[0];
    assert_eq!((boss.hp, boss.max), (540_000, 540_000));
    let key = boss.id();
    for id in 1..=99 {
        let mut h = w.get_mut::<Hero>(r.players[&id].entity).unwrap();
        h.combat.damage_log.push((key, id as i32));
        if id == 99 {
            h.combat.life = 0;
        }
    }
    w.resource_mut::<Arenas>().get_mut(scene).mobs[0].hp = 0;
    r.advance_raid();
    r.advance_raid();
    let result = frames(&mut d);
    assert_eq!(result.len(), 100);
    for f in &result {
        let rec: Record = serde_json::from_str(&f.saved.profile).unwrap();
        assert_eq!(rec.last_raid > 0, f.actor <= 98);
        assert_eq!(
            rec.profile.progress.current_xp(),
            if f.actor <= 98 { 4000 } else { 0 }
        );
        assert!(rec.profile.endgame.empty());
    }
    rejoin(&mut d, &result[0]);
    d.switch(1, 2);
    social(&mut d, 1, Social::Raid);
    assert_eq!(d.scene(1), Scene::Town);
}
#[test]
fn guild_chat_and_offline_contacts_survive_directory_restore() {
    let mut d = setup(3);
    let mut action = |id, act, name: &str| {
        d.tick += 16;
        social(&mut d, id, Social::Directory(act, name.into()));
    };
    action(1, Action::Request, "客2");
    action(2, Action::Accept, "客1");
    action(1, Action::Found, "青山");
    action(2, Action::Apply, "青山");
    action(1, Action::Approve, "客2");
    d.directory = serde_json::from_str(&serde_json::to_string(&d.directory).unwrap()).unwrap();
    d.switch(2, 2);
    social(&mut d, 1, Social::Say(Channel::Guild, "会内".into()));
    assert!(d.player(2).social.messages.back().unwrap().contains("会内"));
    assert!(d.player(3).social.messages.is_empty());
    d.tick += 61;
    social(&mut d, 2, Social::Directory(Action::Leave, String::new()));
    social(&mut d, 1, Social::Say(Channel::Guild, "离会后".into()));
    assert!(
        !d.player(2)
            .social
            .messages
            .back()
            .unwrap()
            .contains("离会后")
    );
    d.dispatch(Event {
        actor: 2,
        epoch: 1,
        change: Change::Leave,
    })
    .unwrap();
    frames(&mut d);
    assert_eq!(d.player(1).social.roster.contacts[0].1, "离线");
}

// Same controls as the offline clear, through the real command binding.
// Skip rendering and JSON encoding on intermediate ticks of the long run.
#[test]
fn online_campaign_uses_original_controls_for_all_floors_and_routes() {
    let mut d = setup(1);
    let e = d.player(1).entity;
    d.lines
        .get_mut(&1)
        .unwrap()
        .app
        .world_mut()
        .get_mut::<Progress>(e)
        .unwrap()
        .enhancement = 30;
    for t in Trial::ALL {
        let e = d.player(1).entity;
        send(&mut d, 1, Operation::Challenge(Challenge::Enter(t, true)));
        let r = d.lines.get_mut(&1).unwrap();
        for n in 0..45_000 {
            let player = &r.players[&1];
            let done = player.ledger.clears[t as usize] >= if t == Trial::Wind { 4 } else { 1 };
            let a = if done {
                game_core::Actions {
                    travel: Some(game_core::Travel::ReturnToTown),
                    ..default()
                }
            } else {
                let world = r.app.world();
                let v = world.get::<Visit>(e).unwrap();
                crate::tests::endgame::challenge_action(
                    t,
                    world.get::<Hero>(e).unwrap(),
                    v,
                    world.resource::<Arenas>().get(v.scene),
                    &player.ledger,
                )
            };
            let epoch = player.binding.epoch;
            let input = protocol::Intent::sample(a, epoch, player.binding.accepted + 1);
            r.command(Event {
                actor: 1,
                epoch,
                change: Change::Keys(input),
            })
            .unwrap();
            let w = r.app.world_mut();
            let mut clock = w.resource_mut::<Time<Fixed>>();
            let dt = clock.timestep();
            clock.advance_by(dt);
            w.run_schedule(FixedUpdate);
            r.advance_challenges();
            if done {
                break;
            }
            assert!(n < 44_999, "{t:?} did not finish");
        }
        assert_eq!(d.scene(1), Scene::Town);
        let report = frames(&mut d);
        rejoin(&mut d, &report[0]);
        frames(&mut d);
    }
    let book = &d.player(1).ledger;
    assert_eq!(book.clears, [1, 1, 1, 1, 1, 4]);
    assert_eq!(book.best_floor, 20);
    assert_eq!(book.routes, 7);
}

#[test]
fn stock_escrow_outbid_restart_and_exactly_once_delivery() {
    use crate::inventory::{Item, Stack};
    use game_core::economy::Action::*;
    let mut d = setup(3);
    for id in 1..=3 {
        let entity = d.player(id).entity;
        let mut b = d
            .lines
            .get_mut(&1)
            .unwrap()
            .app
            .world_mut()
            .get_mut::<Bag>(entity)
            .unwrap();
        b.grant(100, &[Stack::new(Item::Sand, 4)]).unwrap();
    }
    let offer = |to: &str| Offer {
        item: "淬锋砂".into(),
        quantity: 2,
        price: 10,
        buyout: 30,
        to: to.into(),
    };
    d.market(1, 1, offer("客2")).unwrap();
    assert_eq!(std::mem::take(&mut d.book.market_wait), [1, 2].into());
    assert!(d.market(1, 1, offer("")).is_err());
    assert!(d.market(3, 1, Buy(1)).is_err());
    d.market(2, 1, Buy(1)).unwrap();
    d.market(1, 2, offer("")).unwrap();
    d.market(2, 2, Bid(2, 11)).unwrap();
    assert!(d.market(1, 3, Cancel(2)).is_err());
    assert!(d.market(3, 1, Bid(2, 11)).is_err());
    d.book.market_wait.clear();
    d.market(3, 1, Bid(2, 12)).unwrap();
    assert_eq!(d.book.market_wait, [1, 2, 3].into());
    d.book = serde_json::from_str(&serde_json::to_string(&d.book).unwrap()).unwrap();
    assert!(d.book.market_wait.is_empty());
    d.book.expire(u64::MAX, None);
    assert_eq!(d.book.market_wait, [1, 3].into());
    d.book.expire(u64::MAX, None);
    for id in 1..=3 {
        while d.market(id, d.book.next(id), Claim).is_ok() {}
        let b = d.lines[&1]
            .app
            .world()
            .get::<Bag>(d.player(id).entity)
            .unwrap();
        assert_eq!(b.gold, [0, 122, 90, 88][id as usize]);
        assert_eq!(b.count(Item::Sand), if id == 1 { 0 } else { 6 });
    }
    assert!(d.book.lots.is_empty() && d.book.pending.is_empty());
}
#[test]
fn online_pilot_stops_on_manual_input_and_disconnect() {
    for school in ["Archer", "Umbrella", "Embroiderer"] {
        pilot_takeover(roster_with(2, school));
    }
}
fn pilot_takeover(mut d: District) {
    d.owners.insert(2, 1);
    social(&mut d, 1, Social::Host(true));
    assert!(d.hosts.is_empty());
    for id in 1..=2 {
        let e = d.player(id).entity;
        let w = d.lines.get_mut(&1).unwrap().app.world_mut();
        let field = crate::scene::Region::Chama;
        w.entity_mut(e).insert((
            Hero::field(field, vec2(0., 5.)),
            Visit {
                scene: Scene::Field(field),
                ..default()
            },
        ));
        w.resource_mut::<Arenas>().get_mut(Scene::Field(field));
        social(&mut d, id, Social::Host(true));
    }
    assert_eq!(d.hosts.len(), 1);
    let mut cmd = crate::authority::tests::keys(1, 1, 1);
    if let Change::Keys(ref mut i) = cmd.change {
        i.sequence = 10;
        i.axis = [1, 0];
    }
    d.step(vec![cmd]).unwrap();
    assert!(d.hosts.is_empty());
    assert!(d.book.reports[&1].contains("手动接管"));
    d.owners.remove(&2);
    social(&mut d, 2, Social::Host(true));
    assert!(d.hosts.contains_key(&2));
    let last = frames(&mut d).into_iter().find(|f| f.actor == 2).unwrap();
    d.step(vec![Event {
        actor: 2,
        epoch: 1,
        change: Change::Leave,
    }])
    .unwrap();
    assert!(d.hosts.is_empty());
    assert!(d.book.reports[&2].contains("连接断开"));
    for _ in 0..15 {
        d.step(vec![]).unwrap();
    }
    assert!(!d.routes.contains_key(&2));
    rejoin(&mut d, &last);
    assert_eq!(d.routes.len(), 2);
    assert!(d.hosts.is_empty());
}

#[test]
fn archer_two_owners_six_witnesses_and_another_line() {
    use crate::authority::tests::keys;
    let mut d = roster(7, true);
    social(&mut d, 7, Social::Line(2));
    d.step(vec![]).unwrap();
    assert_eq!(d.routes[&7], 2);
    d.step(vec![keys(1, 1, 1), keys(3, 1, 1)]).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    let mut source = None;
    for _ in 0..14 {
        for f in d.step(vec![]).unwrap() {
            let social = serde_json::from_str::<Snapshot>(&f.data).unwrap().6;
            if f.actor == 7 {
                assert_eq!(social.line, 2);
                assert!(social.flights.is_empty());
                seen.insert(7);
            } else if !social.flights.is_empty() {
                let owners: Vec<_> = social.flights.iter().map(|a| a.0.0).collect();
                assert_eq!(owners, vec![1, 3]);
                seen.insert(f.actor);
                if f.actor == 1 {
                    source = Some(f);
                }
            }
        }
        if seen.len() == 7 {
            break;
        }
    }
    assert_eq!(seen.len(), 7);
    rejoin(&mut d, &source.unwrap());
    for t in 0..25 {
        let stale = if t == 0 { vec![keys(1, 80, 1)] } else { vec![] };
        for f in d.step(stale).unwrap() {
            let snap = serde_json::from_str::<Snapshot>(&f.data).unwrap();
            assert!(!snap.6.flights.iter().any(|a| a.0.0 == 1));
            if f.actor == 1 {
                assert_eq!(snap.0.school, crate::character::School::Archer);
                assert_eq!(f.epoch, 2);
            }
        }
    }
    assert_eq!(d.player(1).binding.accepted, 0);
}

#[test]
fn hosting_changes_and_renewals_force_only_characters_sharing_the_account() {
    let mut d = setup(3);
    d.owners.extend([(1, 42), (2, 42), (3, 43)]);
    let e = d.player(1).entity;
    let w = d.lines.get_mut(&1).unwrap().app.world_mut();
    let field = crate::scene::Region::Chama;
    w.entity_mut(e).insert((
        Hero::field(field, vec2(0., 5.)),
        Visit {
            scene: Scene::Field(field),
            ..default()
        },
    ));
    w.resource_mut::<Arenas>().get_mut(Scene::Field(field));
    social(&mut d, 1, Social::Host(true));
    assert_eq!(d.step(vec![]).unwrap().len(), 2);
    assert!(d.meter_dirty);
    assert_eq!(d.meter_wait, Some([1, 2].into()));
    // 模拟上一秒已提交，避免依赖测试机时钟边界。
    d.meter_dirty = false;
    d.hosts.get_mut(&1).unwrap().second = 0;
    d.book.usage.clear();
    let frames = d.step(vec![]).unwrap();
    assert!(d.meter_dirty);
    assert_eq!(d.meter_wait, Some([1, 2].into()));
    assert_eq!(frames.iter().map(|f| f.actor).collect::<Vec<_>>(), [1, 2]);
    assert!(d.book.reports[&1].contains("托管中"));
    d.meter_dirty = false;
    social(&mut d, 1, Social::Host(false));
    assert_eq!(d.step(vec![]).unwrap().len(), 3);
    assert!(d.meter_dirty);
    assert_eq!(d.meter_wait, Some([1, 2].into()));
}
