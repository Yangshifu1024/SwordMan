use super::*;

#[test]
fn rename_changes_only_name_and_invalid_records_are_protected() {
    let folder = std::env::temp_dir().join(format!("swordman-session-{}", std::process::id()));
    let mut s = Session::open(folder.clone());
    assert!(s.enter("  ").is_err());
    s.enter("听澜").unwrap();
    assert!(s.first);
    let mut trained = s.data.clone();
    trained.progress.gain(44000);
    trained.safe = [-46., -26.];
    trained.life = 33;
    s.write(trained.clone()).unwrap();
    let mut s = Session::open(folder.clone());
    s.enter(" 知秋 ").unwrap();
    assert!(!s.first);
    trained.name = "知秋".into();
    assert_eq!(Session::open(folder.clone()).data, trained);
    trained.progress.level = 0;
    let store = s.store.as_ref().unwrap();
    store.commit(LOCAL, s.revision, &trained).unwrap();
    let mut bad = Session::open(folder.clone());
    assert!(bad.enter("新档").is_err());
    assert_eq!(store.load(LOCAL).unwrap().unwrap().data, trained);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn legacy_profiles_do_not_discover_or_defeat_leaders_and_invalid_waits_are_rejected() {
    let mut data: Profile = serde_json::from_str(r#"{"id":1,"region":"Chama"}"#).unwrap();
    assert!(data.leader_waits.is_empty());
    assert_eq!(data.discovery, crate::waypoints::Discovery::default());
    let mut session = Session::default();
    for ticks in [0, 18001, u16::MAX] {
        data.leader_waits.insert(crate::scene::Region::Chama, ticks);
        assert!(session.write(data.clone()).is_err());
        assert_eq!(session.revision(), 0);
    }
    data.leader_waits.insert(crate::scene::Region::Chama, 18000);
    session.write(data).unwrap();
}

#[test]
fn leader_waits_survive_exit_reload_and_paused_world_without_loading_fields() {
    use crate::scene::{Region, Scene};
    let folder = std::env::temp_dir().join(format!("swordman-leader-{}", std::process::id()));
    let mut session = Session::open(folder.clone());
    session.enter("知春").unwrap();
    let mut data = session.snapshot();
    data.leader_waits = Region::ALL.into_iter().rev().zip(1..).collect();
    session.write(data.clone()).unwrap();
    let mut app = crate::tests::simulation();
    app.init_resource::<Panels>();
    install_session(&mut app, Session::open(folder.clone()));
    app.world_mut()
        .spawn((LocalPlayer, Character::swordsman(LOCAL, "", WeaponId(1))));
    app.finish();
    app.cleanup();
    app.update();
    let clock = |app: &App| app.world().resource::<Arenas>().leader_waits();
    assert_eq!(clock(&app), data.leader_waits);
    app.world_mut()
        .resource_mut::<crate::input::InputQueue>()
        .paused = true;
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(clock(&app), data.leader_waits);
    app.world_mut()
        .resource_mut::<crate::input::InputQueue>()
        .paused = false;
    app.world_mut().write_message(AppExit::Success);
    app.update();
    let remaining = clock(&app);
    assert_eq!(remaining.len(), Region::ALL.len() - 1);
    for (&r, &wait) in &remaining {
        assert_eq!(wait + 1, data.leader_waits[&r]);
    }
    let saved = Session::open(folder.clone()).snapshot();
    assert_eq!(saved.leader_waits, remaining);
    assert_eq!(saved.progress, data.progress);
    assert_eq!(saved.bag, data.bag);
    let mut arenas = Arenas::default();
    arenas.restore_leaders(&saved.leader_waits);
    assert_eq!(arenas.leader_waits(), remaining);
    for (&r, &wait) in &remaining {
        let arena = arenas.get_mut(Scene::Field(r));
        let m = arena.mobs.iter().find(|m| m.kind.is_leader()).unwrap();
        assert_eq!((m.hp, m.fallen, m.home.unwrap().wait), (0, 0, wait));
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn leader_death_and_respawn_each_save_before_the_periodic_checkpoint() {
    use crate::scene::{Region, Scene};
    let folder = std::env::temp_dir().join(format!("swordman-respawn-{}", std::process::id()));
    let mut session = Session::open(folder.clone());
    session.enter("知春").unwrap();
    let mut app = App::new();
    // 固定时钟，不触发三秒周期存档。角色的经验、金币和背包全程不变。
    app.init_resource::<Time<Real>>()
        .init_resource::<Panels>()
        .init_resource::<Arenas>();
    install_session(&mut app, session);
    let actor = app
        .world_mut()
        .spawn((LocalPlayer, Character::swordsman(LOCAL, "", WeaponId(1))))
        .id();
    app.update();
    let r = Region::Chama;
    app.world_mut().get_mut::<Visit>(actor).unwrap().scene = Scene::Field(r);
    let initial = app.world().resource::<Session>().revision();
    for (wait, writes) in [(18000, 1), (1, 1), (60, 1), (0, 2), (18000, 3)] {
        let waits = if wait == 0 {
            default()
        } else {
            [(r, wait)].into()
        };
        app.world_mut()
            .resource_mut::<Arenas>()
            .restore_leaders(&waits);
        app.update();
        let saved = Session::open(folder.clone());
        assert_eq!(saved.revision(), initial + writes, "wait={wait}");
        assert_eq!(saved.data.leader_waits.contains_key(&r), wait > 0);
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn removed_inn_is_repaired_once_when_entering_and_progress_survives() {
    let folder = std::env::temp_dir().join(format!("swordman-inn-{}", std::process::id()));
    let old = Profile {
        name: "行舟".into(),
        inn: InnId(900),
        life: 32,
        ..default()
    };
    let store = FileStore::new(folder.clone());
    store.commit(LOCAL, 0, &old).unwrap();
    let mut s = Session::open(folder.clone());
    assert!(s.recovered_inn);
    assert_eq!(store.load(LOCAL).unwrap().unwrap().data, old);
    s.enter("行舟").unwrap();
    let s = Session::open(folder.clone());
    assert!(!s.recovered_inn);
    assert_eq!(
        s.data,
        Profile {
            inn: InnId::RAIN,
            ..old
        }
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn forge_never_publishes_a_trade_that_failed_to_commit() {
    use crate::{
        inventory::{Bag, Item, Stack},
        quests::Npc,
        scene::Arenas,
        settings::{Menu, Settings},
    };
    let folder = std::env::temp_dir().join(format!("swordman-forge-{}", std::process::id()));
    let mut session = Session::open(folder.clone());
    let mut profile = Profile {
        name: "听雨".into(),
        ..default()
    };
    profile
        .bag
        .grant(12000, &[Stack::new(Item::Sand, 36)])
        .unwrap();
    session.write(profile.clone()).unwrap();
    session.name = Some(profile.name.clone());
    let mut app = App::new();
    app.init_resource::<Panels>()
        .init_resource::<Menu>()
        .init_resource::<Settings>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Arenas>()
        .insert_resource(session)
        .add_systems(PreUpdate, crate::panels::input);
    let e = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Character::swordsman(LOCAL, &profile.name, WeaponId(1)),
            Visit::start(),
            Hero::in_town(Npc::Smith.position() + Vec2::X * 1.25),
            profile.bag.clone(),
        ))
        .id();
    let tap = |app: &mut App, key| {
        let mut k = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        k.reset_all();
        k.press(key);
        app.update();
    };
    tap(&mut app, KeyCode::KeyE);
    assert!(app.world().resource::<Panels>().blocks());
    tap(&mut app, KeyCode::Enter);
    // Another session renames the character between the quote and confirmation.
    let mut concurrent = Session::open(folder.clone());
    concurrent.enter("归舟").unwrap();
    tap(&mut app, KeyCode::Enter);
    assert_eq!(app.world().get::<Bag>(e).unwrap(), &profile.bag);
    assert_eq!(app.world().get::<Progress>(e).unwrap(), &profile.progress);
    assert_eq!(Session::open(folder.clone()).data, concurrent.data);
    // Re-open at the latest revision and prove the same input does buy one level.
    app.insert_resource(concurrent)
        .insert_resource(Panels::default());
    app.world_mut().get_mut::<Character>(e).unwrap().name = "归舟".into();
    for key in [KeyCode::KeyE, KeyCode::Enter, KeyCode::Enter] {
        tap(&mut app, key);
    }
    assert_eq!(app.world().get::<Progress>(e).unwrap().enhancement, 1);
    assert_eq!(Session::open(folder.clone()).data.progress.enhancement, 1);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn periodic_save_publishes_after_commit_and_rejects_stale_revision() {
    let path = std::env::temp_dir().join(format!("swordman-periodic-{}", std::process::id()));
    let mut session = Session::open(path.clone());
    session.enter("青墨").unwrap();
    let mut stale = Session::open(path.clone());
    let mut next = session.snapshot();
    next.life -= 1;
    let revision = session.revision();
    // 另一个文件句柄持有同一角色的锁，周期提交应立刻归还游戏线程。
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .open(path.join("character-1.lock"))
        .unwrap();
    lock.lock().unwrap();
    session.save_periodic(next.clone()).unwrap();
    assert!(
        session
            .pending
            .as_ref()
            .is_some_and(|job| !job.is_finished())
    );
    assert_eq!(session.revision(), revision);
    assert_ne!(session.snapshot(), next);
    drop(lock);
    session.finish_checkpoint().unwrap();
    assert_eq!(session.revision(), revision + 1);
    assert_eq!(session.snapshot(), next);
    stale.save_periodic(stale.snapshot()).unwrap();
    assert!(stale.finish_checkpoint().is_err());
    assert_eq!(stale.revision(), revision);
    assert_eq!(Session::open(path.clone()).snapshot(), next);
    std::fs::remove_dir_all(path).unwrap();
}
