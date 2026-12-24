//! A local account owns the stable ID. Never use a display name as a path.
use crate::{
    character::{Character, CharacterId, InnId, LocalPlayer, School, Weapon, WeaponId},
    login::{Login, validate_name},
    movement::Hero,
    panels::Panels,
    progression::Progress,
    scene::{Arenas, LeaderWaits},
    storage::{FileStore, Store},
    town::{SPAWN, Visit},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const LOCAL: CharacterId = CharacterId(1);
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub(crate) discovery: crate::waypoints::Discovery,
    /// Remaining fixed simulation steps, never a wall-clock deadline.
    #[serde(skip_serializing_if = "LeaderWaits::is_empty")]
    pub(crate) leader_waits: LeaderWaits,
    pub(crate) auto: crate::auto::History,
    pub id: CharacterId,
    pub name: String,
    pub school: School,
    pub weapon: Weapon,
    pub inn: InnId,
    pub progress: Progress,
    pub life: i32,
    pub bag: crate::inventory::Bag,
    pub quests: crate::quests::Quests,
    pub region: Option<crate::scene::Region>,
    pub city: crate::scene::City,
    /// Last safe, grounded town coordinates, independent of the bound inn.
    pub safe: [f32; 2],
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            discovery: default(),
            leader_waits: default(),
            auto: default(),
            id: LOCAL,
            name: String::new(),
            school: School::Swordsman,
            weapon: School::Swordsman.starter(WeaponId(1)),
            inn: InnId::RAIN,
            progress: default(),
            bag: default(),
            quests: default(),
            region: None,
            city: default(),
            life: crate::combat::LIFE,
            safe: SPAWN.to_array(),
        }
    }
}
impl Profile {
    fn validate(&self) -> Result<(), String> {
        self.progress.validate()?;
        self.bag.validate()?;
        self.quests.validate()?;
        let (_, max_seconds) = crate::inventory::EnemyRank::Leader
            .encounter()
            .respawn_seconds
            .expect("field leaders respawn naturally");
        if self
            .leader_waits
            .values()
            .any(|&ticks| !(1..=max_seconds * 60).contains(&ticks))
        {
            return Err("野外首领重生时间无效".into());
        }
        if !self.name.is_empty() && validate_name(&self.name)? != self.name {
            return Err("名号含多余空格".into());
        }
        if !self.discovery.valid()
            || !self.auto.valid()
            || self.id != LOCAL
            || self.inn.destination().is_none()
            || self.region.is_some_and(|r| r.city() != self.city.scene())
            || self.progress.level < self.city.coach_level().max(self.inn.city().coach_level())
            || !self.school.accepts(self.weapon)
            || !(1..=self.school.stats(&self.progress).max_life).contains(&self.life)
            || !self.safe.iter().all(|v| v.abs() <= 86.)
        {
            return Err("角色位置、装备或气血无效".into());
        }
        Ok(())
    }
}

#[derive(Resource, Default)]
pub struct Session {
    // Tours have the same validated transactions but no backing file.
    store: Option<FileStore>,
    revision: u64,
    data: Profile,
    pub name: Option<String>,
    pub error: Option<String>,
    first: bool,
    recovered_inn: bool,
    active: bool,
}
impl Session {
    pub(crate) fn open(folder: PathBuf) -> Self {
        let mut s = Self {
            store: Some(FileStore::new(folder)),
            ..default()
        };
        s.reload();
        s
    }
    pub fn reload(&mut self) {
        let Some(store) = &self.store else { return };
        self.error = None;
        self.recovered_inn = false;
        self.name = None;
        self.revision = 0;
        self.data = default();
        match store.load(LOCAL) {
            Ok(Some(mut r)) => {
                if r.missing_inn || r.data.inn.destination().is_none() {
                    self.recovered_inn = true;
                    r.data.inn = InnId::RAIN;
                }
                if let Err(err) = r.data.validate() {
                    self.error = Some(err);
                    return;
                }
                self.revision = r.revision;
                self.data = r.data;
                self.name = (!self.data.name.is_empty()).then(|| self.data.name.clone());
            }
            Ok(None) => {}
            Err(err) => self.error = Some(err),
        }
    }
    fn read_preview_save(&self) -> Profile {
        let store = self.store.as_ref().expect("file-backed service preview");
        store.load(LOCAL).unwrap().unwrap().data
    }

    pub fn chapter(&self) -> &'static str {
        self.data.city.title()
    }
    pub fn location_label(&self) -> &'static str {
        crate::town::nearest_in(self.data.city.scene(), self.data.safe.into()).name
    }
    pub fn snapshot(&self) -> Profile {
        self.data.clone()
    }
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
    pub fn write(&mut self, next: Profile) -> Result<(), String> {
        next.validate()?;
        self.revision = match &self.store {
            Some(store) => store.commit(LOCAL, self.revision, &next)?,
            None => self
                .revision
                .checked_add(1)
                .ok_or("角色存档修订号已达上限")?,
        };
        self.data = next;
        Ok(())
    }
    pub fn enter(&mut self, name: &str) -> Result<(), String> {
        if let Some(ref e) = self.error {
            return Err(e.clone());
        }
        let name = validate_name(name)?;
        if self.data.name != name || self.recovered_inn {
            let first = self.revision == 0;
            self.write(Profile {
                name: name.clone(),
                ..self.data.clone()
            })?;
            self.first = first;
        }
        self.name = Some(name);
        Ok(())
    }
}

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
    let due = now - *last >= 3. || !exit.is_empty();
    let city_changed =
        !matches!(v.scene, crate::scene::Scene::Court(_)) && v.scene.home() != session.data.city;
    if !due
        && !city_changed
        && (session.error.is_some()
            || (c.inn == session.data.inn
                && travel
                    .as_ref()
                    .is_none_or(|t| t.discovery == session.data.discovery)
                && p == &session.data.progress
                && q == &session.data.quests
                && bag.gold == session.data.bag.gold
                && bag.slots == session.data.bag.slots))
    {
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
    } else if city_changed {
        next.city = v.scene.home();
        next.safe = SPAWN.to_array();
    }
    if !matches!(v.scene, crate::scene::Scene::Court(_)) && h.combat.life > 0 {
        next.life = h.combat.life
    }
    next.life = next.life.min(next.school.stats(p).max_life);
    if next == session.data {
        return;
    }
    if let Err(err) = session.write(next) {
        panels.notify(err.clone());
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
        22 | 32 | 41 | 68 | 91 | 136 | 154 => Some(Escape),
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

#[cfg(not(target_arch = "wasm32"))]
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
        if r.expanded() {
            let arena = arenas.get_mut(Scene::Field(r));
            let m = arena.mobs.iter().find(|m| m.kind.is_leader()).unwrap();
            assert_eq!((m.hp, m.fallen, m.home.unwrap().wait), (0, 0, wait));
        }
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
