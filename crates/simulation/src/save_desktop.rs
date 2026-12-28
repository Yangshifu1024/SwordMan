pub(crate) fn install_tour(app: &mut App) {
    let world = app.world();
    let local = world.resource_entity::<LocalPlayer>().unwrap();
    let actor = world.get::<Character>(local).unwrap();
    let progress = Progress {
        level: crate::progression::MAX_LEVEL,
        ..default()
    };
    let city = crate::scene::City::Qingmo;
    let data = Profile {
        name: actor.name.clone(),
        life: actor.school.stats(&progress).max_life,
        progress,
        city,
        safe: city.arrival().to_array(),
        discovery: crate::waypoints::Discovery::tour(),
        quests: crate::quests::Quests::tour(),
        ..default()
    };
    let mut session = Session::default();
    session.write(data).expect("valid map tour profile");
    session.name = Some(session.data.name.clone());
    app.insert_resource(crate::waypoints::Travel::for_tour());
    install_session(app, session);
}

pub fn install(app: &mut App) {
    let folder = if std::env::args().any(|s| s == "--login-preview") {
        app.init_resource::<crate::demo::Recording>().add_systems(
            PreUpdate,
            preview
                .after(bevy::input::InputSystems)
                .before(crate::settings::MenuInput),
        );
        // The restart smoke test may reopen only its own numeric preview slot.
        if let Some(id) =
            std::env::args().find_map(|a| a.strip_prefix("--resume-test=")?.parse::<u32>().ok())
        {
            PathBuf::from(format!("target/services/{id}"))
        } else {
            PathBuf::from(format!("target/login-preview/{}", std::process::id()))
        }
    } else {
        crate::settings::settings_path()
            .parent()
            .unwrap()
            .to_owned()
    };
    install_session(app, Session::open(folder));
}

pub(crate) fn install_session(app: &mut App, session: Session) {
    app.insert_resource(session)
        .add_systems(
            PreUpdate,
            restore
                .run_if(not(resource_exists::<Login>))
                .before(crate::panels::input),
        )
        .add_systems(Last, checkpoint.run_if(not(resource_exists::<Login>)));
}

type RestorePlayer<'a> = (
    &'a mut Character,
    &'a mut Hero,
    &'a mut Visit,
    &'a mut Progress,
    &'a mut crate::inventory::Bag,
    &'a mut crate::quests::Quests,
    &'a mut crate::auto::Pilot,
);

fn restore(
    mut session: ResMut<Session>,
    mut arenas: ResMut<Arenas>,
    mut panels: ResMut<Panels>,
    travel: Option<ResMut<crate::waypoints::Travel>>,
    actor: Single<RestorePlayer, With<LocalPlayer>>,
) {
    if session.active || session.name.is_none() {
        return;
    }
    let (mut c, mut h, mut v, mut p, mut bag, mut q, mut pilot) = actor.into_inner();
    let data = &session.data;
    arenas.restore_leaders(&data.leader_waits);
    if let Some(mut travel) = travel {
        travel.restore(data);
    }
    *c = Character {
        id: data.id,
        name: data.name.clone(),
        school: data.school,
        weapon: data.weapon,
        inn: data.inn,
    };
    *p = data.progress.clone();
    *bag = data.bag.clone();
    *q = data.quests.clone();
    *pilot = data.auto.into();
    *v = Visit::in_city(data.city);
    h.reset_to(Hero::in_city(v.scene, data.safe.into()));
    h.combat.life = data.life;
    if session.recovered_inn {
        panels.notify("原客栈登记已失效，已重新登记听雨客栈".into());
    } else if session.first {
        panels.notify(format!(
            "掌柜    {}少侠，里面请！\n没听见钟，我还当是天亮早了。",
            c.name
        ));
    }
    session.active = true;
}

type CheckpointPlayer<'a> = (
    &'a Character,
    &'a Hero,
    &'a Visit,
    &'a Progress,
    &'a crate::inventory::Bag,
    &'a crate::quests::Quests,
    &'a mut crate::auto::Pilot,
);

impl Session {
    // 普通周期保存至多有一笔在途。仅成功后才更新会话修订号与基线。
    fn save_periodic(&mut self, next: Profile) -> Result<(), String> {
        let Some(store) = self.store.clone() else {
            return self.write(next);
        };
        if self.pending.is_some() || next.id != self.data.id || next.school != self.data.school {
            return Err("角色或存档已变更，请重新确认".into());
        }
        next.validate()?;
        let revision = self.revision;
        self.pending = Some(
            std::thread::Builder::new()
                .name("checkpoint".into())
                .spawn(move || {
                    let committed = store.commit(next.id, revision, &next)?;
                    Ok((committed, next))
                })
                .map_err(|e| format!("无法启动存档线程（{e}）"))?,
        );
        Ok(())
    }
}

fn checkpoint(
    mut session: ResMut<Session>,
    mut panels: ResMut<Panels>,
    actor: Single<CheckpointPlayer, With<LocalPlayer>>,
    (time, mut last): (Res<Time<Real>>, Local<f64>),
    mut queue: Option<ResMut<crate::input::InputQueue>>,
    mut halt: Option<ResMut<crate::auto::Halt>>,
    (travel, arenas, mut exit): (
        Option<Res<crate::waypoints::Travel>>,
        Res<Arenas>,
        MessageReader<AppExit>,
    ),
) {
    if !session.active {
        return;
    }
    let (c, h, v, p, bag, q, mut pilot) = actor.into_inner();
    let now = time.elapsed_secs_f64();
    let exiting = !exit.is_empty();
    let due = now - *last >= 3. || exiting;
    if let Some(job) = &session.pending {
        if !exiting && !job.is_finished() {
            return;
        }
        if let Err(err) = session.finish_checkpoint() {
            if session.error.as_deref() != Some(err.as_str()) {
                panels.notify_alert(err.clone());
            }
            session.error = Some(err);
            if let (Some(q), Some(h)) = (queue.as_deref_mut(), halt.as_deref_mut()) {
                pilot.save_failed(q, h);
            }
            *last = now;
            return;
        }
    }
    let city_changed = !matches!(
        v.scene,
        crate::scene::Scene::Court(_) | crate::scene::Scene::Trial(..)
    ) && v.scene.home() != session.data.city;
    let changed = c.inn != session.data.inn
        || travel
            .as_ref()
            .is_some_and(|t| t.discovery != session.data.discovery)
        || p != &session.data.progress
        || q != &session.data.quests
        || bag.gold != session.data.bag.gold
        || bag.slots != session.data.bag.slots
        // 灰色首领可能没有收益。阵亡和重生都要立即保存，倒计时递减和占点顺延则不用。
        || matches!(v.scene, crate::scene::Scene::Field(r)
            if session.data.leader_waits.contains_key(&r) != (arenas.leader_wait(r) > 0));
    if !due && !city_changed && (session.error.is_some() || !changed) {
        return;
    }
    *last = now;
    let mut next = session.data.clone();
    next.leader_waits = arenas.leader_waits();
    if let Some(t) = travel {
        next.discovery = t.discovery.clone();
    }
    next.auto = pilot.history();
    next.inn = c.inn;
    next.progress = p.clone();
    next.bag = bag.clone();
    next.quests = q.clone();
    next.region = if let crate::scene::Scene::Field(r) = v.scene {
        Some(r)
    } else {
        None
    };
    if v.in_town() && h.grounded && h.support_y.abs() < 0.15 {
        next.safe = v.position(h).to_array();
        next.city = v.scene.home();
    } else if let crate::scene::Scene::Trial(..) = v.scene
        && let Some(run) = &arenas.get(v.scene).trial
    {
        next.city = v.home();
        next.safe = run.home.to_array();
    } else if city_changed {
        next.city = v.scene.home();
        next.safe = SPAWN.to_array();
    }
    if !matches!(
        v.scene,
        crate::scene::Scene::Court(_) | crate::scene::Scene::Trial(..)
    ) && h.combat.life > 0
    {
        next.life = h.combat.life
    }
    next.life = next.life.min(next.school.stats(p).max_life);
    if next == session.data && session.error.is_none() {
        return;
    }
    let result = if exiting || city_changed || changed || session.error.is_some() {
        session.write(next)
    } else {
        session.save_periodic(next)
    };
    if let Err(err) = result {
        if session.error.as_deref() != Some(err.as_str()) {
            panels.notify_alert(err.clone());
        }
        session.error = Some(err);
        if let (Some(q), Some(h)) = (queue.as_deref_mut(), halt.as_deref_mut()) {
            pilot.save_failed(q, h);
        }
    } else {
        session.error = None;
    }
    exit.clear();
}

fn preview(
    (mut frame, mut quitting): (Local<u32>, Local<bool>),
    (boot, login): (Option<Res<crate::loading::Loading>>, Option<Res<Login>>),
    mut keys: ResMut<ButtonInput<KeyCode>>,
    session: Res<Session>,
    mut cmd: Commands,
    pending: Query<(), With<Screenshot>>,
    mut window: Single<&mut Window>,
) {
    use KeyCode::*;
    if boot.is_some() {
        return;
    }
    *frame += 1;
    window.focused = true;
    keys.reset_all();
    assert!(
        !*quitting,
        "the keyboard exit confirmation did not end the app"
    );
    match *frame {
        5 | 9 | 30 | 52 | 66 => {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/login-{}.png", *frame)));
        }
        6 | 55 | 57 => keys.press(Escape),
        11 if std::env::args().any(|s| s == "--quit-at-login") => {
            if !pending.is_empty() {
                *frame -= 1;
                return;
            }
            assert!(login.is_some() && !session.active && session.revision == 0);
            keys.press(NumpadEnter);
            *quitting = true;
        }
        11 => keys.press(Escape),
        13 if session.name.is_none() => keys.press(Tab),
        16 if session.name.is_some() => {
            assert_eq!(session.data.progress.enhancement, 15);
            keys.press(Enter);
        }
        21 if session.active => {}
        16 | 21 | 63 => keys.press(Enter),
        42 => keys.press(KeyC),
        59 => keys.press(ArrowUp),
        n if n > 72 && pending.is_empty() => {
            assert!(login.is_none() && session.active && session.revision > 0);
            keys.press(Enter);
            *quitting = true;
        }
        _ => {}
    }
}

/// Exercise the live panel, transaction and reload path in an isolated directory.
pub fn service_preview(app: &mut App) {
    let folder = PathBuf::from(format!("target/services/{}", std::process::id()));
    let mut session = Session::open(folder);
    session.enter("沈听澜").unwrap();
    session.first = false;
    let mut p = session.snapshot();
    use crate::inventory::{Item, Stack};
    p.progress.level = 50;
    p.progress.enhancement = 14;
    p.safe = if std::env::args().any(|s| s == "--city-preview") {
        crate::town::chixia::ARRIVAL
    } else {
        crate::quests::Npc::Smith.position() + Vec2::X * 1.25
    }
    .to_array();
    p.bag
        .grant(
            12000,
            &[Stack::new(Item::Sand, 36), Stack::new(Item::Jinchuang, 2)],
        )
        .unwrap();
    if std::env::args().any(|arg| arg == "--sale-preview") {
        p.safe = (crate::quests::Npc::Trader.position() + Vec2::Y * 1.3).to_array();
        p.bag
            .grant(
                0,
                &[
                    Stack::new(Item::Cake, 8),
                    Stack::new(Item::Jinchuang, 50),
                    Stack::new(Item::SmallPill, 18),
                    Stack::new(Item::LargePill, 4),
                    Stack::new(Item::Sand, 972),
                ],
            )
            .unwrap();
        p.bag.locked.insert(Item::LargePill);
    }
    if std::env::args().any(|arg| arg == "--city-restored") {
        use crate::{
            quests::Quest,
            scene::{City::Chixia, Region},
            wild::Kind,
        };
        p.progress.level = 100;
        p.quests.refresh_at(Chixia, p.progress.level);
        for q in Quest::at(Chixia) {
            let d = q.details();
            for _ in 0..d.target {
                match q {
                    Quest::Cart => p.quests.kill(Region::Canyon, Kind::CliffBlade),
                    Quest::WaterMap => p.quests.kill(Region::Canyon, Kind::CliffDart),
                    Quest::Oasis => p.quests.kill(Region::Dunes, Kind::Blowgun),
                    Quest::Sluice => p.quests.kill(Region::Sun, Kind::BronzeGuard),
                    Quest::Sun => p.quests.kill(Region::Sun, Kind::SunLord),
                    _ => {}
                }
            }
            p.quests
                .deliver_at(Chixia, q, d.npc, &mut p.progress, &mut p.bag)
                .unwrap();
        }
    }
    p.bag.unlocked.extend([
        crate::inventory::Product::FishSeal,
        crate::inventory::Product::PineSeal,
    ]);
    session.write(p).unwrap();
    app.insert_resource(session)
        .init_resource::<crate::demo::Recording>()
        .add_systems(
            PreUpdate,
            (
                restore.before(crate::panels::input),
                service_keys
                    .after(restore)
                    .after(bevy::input::InputSystems)
                    .before(crate::panels::input)
                    .run_if(not(resource_exists::<crate::loading::Loading>)),
            ),
        )
        .add_systems(Last, checkpoint);
}
fn service_keys(
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut cmd: Commands,
    local: Single<(&mut Hero, &Progress, &crate::inventory::Bag), With<LocalPlayer>>,
    session: Res<Session>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    use crate::{inventory::Item, quests::Npc};
    use KeyCode::*;
    let (mut h, p, b) = local.into_inner();
    *frame += 1;
    let n = *frame;
    keys.reset_all();
    if std::env::args().any(|s| s == "--sale-preview") {
        let key = match n {
            6 => Some(KeyE),
            8 | 10 | 12 | 16 => Some(ArrowDown),
            14 | 34 => Some(Enter),
            18 | 24 => Some(Digit1),
            20 | 22 => Some(ArrowUp),
            26 => Some(Digit2),
            _ => None,
        };
        if let Some(k) = key {
            keys.press(k);
        }
        if n == 30 {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/sale.png"));
        }
        if n > 40 && pending.is_empty() {
            assert_eq!(
                (b.gold, b.count(Item::Jinchuang), b.count(Item::Sand)),
                (12124, 51, 996)
            );
            assert_eq!(session.read_preview_save().bag, *b);
            exit.write(AppExit::Success);
        }
        return;
    }
    if std::env::args().any(|s| s == "--city-preview") {
        use crate::scene::Scene;
        let key = match n {
            6 | 60 | 115 => Some(KeyE),
            117 if session
                .data
                .quests
                .ready_at(crate::scene::City::Chixia, Npc::Clerk)
                .is_some() =>
            {
                Some(ArrowDown)
            }
            11 | 17 | 65 | 70 | 120 | 125 => Some(Enter),
            31 | 39 => Some(KeyM),
            79 => Some(Escape),
            _ => None,
        };
        if let Some(k) = key {
            keys.press(k);
        }
        if n == 41 {
            assert_eq!(session.data.city, crate::scene::City::Chixia);
            assert_eq!(session.data.inn, InnId::RAIN);
        }
        if let Some(pos) = match n {
            42 => Some(vec2(0., 49.)),
            51 => Some(Npc::Inn.position() + Vec2::Y * 1.3),
            82 => Some(Npc::Herbalist.position() + Vec2::Y * 1.3),
            90 => Some(vec2(0., -46.)),
            99 => Some(vec2(28., 0.)),
            107 => Some(crate::town::chixia::ARRIVAL),
            _ => None,
        } {
            let mut h2 = Hero::in_city(Scene::Chixia, pos);
            h2.combat.life = p.stats().max_life;
            h.reset_to(h2);
        }
        if matches!(
            n,
            4 | 9 | 14 | 24 | 35 | 48 | 57 | 63 | 68 | 75 | 87 | 96 | 104 | 118 | 122 | 131
        ) {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/city-{n}.png")));
        }
        if n > 136 && pending.is_empty() {
            let data = session.read_preview_save();
            assert_eq!(data.city, crate::scene::City::Qingmo);
            assert_eq!(data.inn, InnId::SUN);
            assert_eq!(data.progress, *p);
            exit.write(AppExit::Success);
        }
        return;
    }
    if n == 44 {
        h.reset_to(Hero::in_town(Npc::Herbalist.position() + Vec2::Y * 1.3));
    }
    if n == 74 {
        h.reset_to(Hero::in_town(Npc::Inn.position() + Vec2::Y * 1.3));
    }
    let key = match n {
        6 | 49 | 81 => Some(KeyE),
        11 | 16 | 28 | 54 | 59 | 105 => Some(Enter),
        22 | 32 | 41 | 68 | 91 | 136 | 154 | 156 => Some(Escape),
        25 => Some(KeyG),
        35 => Some(KeyT),
        99 => Some(KeyC),
        110 | 112 => Some(ArrowUp),
        114 | 119 => Some(ArrowRight),
        124 | 130 => Some(KeyP),
        141 => Some(KeyB),
        148 => Some(Tab),
        158 | 165 => Some(KeyM),
        _ => None,
    };
    if let Some(k) = key {
        keys.press(k);
    }
    if matches!(
        n,
        4 | 9
            | 14
            | 19
            | 30
            | 38
            | 56
            | 62
            | 86
            | 96
            | 102
            | 108
            | 117
            | 122
            | 127
            | 133
            | 145
            | 151
            | 162
    ) {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/service-{n}.png")));
    }
    if n > 170 && pending.is_empty() {
        let saved = session.read_preview_save();
        assert_eq!(
            (p.enhancement, p.qigong[0], b.count(Item::Jinchuang)),
            (15, 1, 3)
        );
        assert_eq!(saved.progress, *p);
        assert_eq!(saved.bag, *b);
        exit.write(AppExit::Success);
    }
}
