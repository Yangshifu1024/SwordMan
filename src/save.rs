//! A local account owns the stable ID. Never use a display name as a path.
use crate::{
    character::{Character, CharacterId, InnId, LocalPlayer, School, Weapon, WeaponId},
    login::{Login, validate_name},
    movement::Hero,
    panels::Panels,
    progression::Progress,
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
    /// Last safe, grounded town coordinates, independent of the bound inn.
    pub safe: [f32; 2],
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            id: LOCAL,
            name: String::new(),
            school: School::Swordsman,
            weapon: Weapon::Daybreak(WeaponId(1)),
            inn: InnId::RAIN,
            progress: default(),
            bag: default(),
            quests: default(),
            region: None,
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
        if !self.name.is_empty() && validate_name(&self.name)? != self.name {
            return Err("名号含多余空格".into());
        }
        if self.id != LOCAL
            || self.inn.destination().is_none()
            || self.weapon == Weapon::Daybreak(WeaponId(0))
            || !(1..=self.progress.stats().max_life).contains(&self.life)
            || !self.safe.iter().all(|v| v.abs() <= 86.)
        {
            return Err("角色位置、装备或气血无效".into());
        }
        Ok(())
    }
}

#[derive(Resource)]
pub struct Session {
    store: FileStore,
    revision: u64,
    data: Profile,
    pub name: Option<String>,
    pub error: Option<String>,
    first: bool,
    active: bool,
}
impl Session {
    fn open(folder: PathBuf) -> Self {
        let mut s = Self {
            store: FileStore::new(folder),
            revision: 0,
            data: default(),
            name: None,
            error: None,
            first: false,
            active: false,
        };
        s.reload();
        s
    }
    pub fn reload(&mut self) {
        self.error = None;
        self.name = None;
        self.revision = 0;
        self.data = default();
        match self.store.load(LOCAL) {
            Ok(Some(mut r)) => {
                if r.data.inn.destination().is_none() {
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
    pub fn location_label(&self) -> &'static str {
        crate::town::nearest(self.data.safe.into()).name
    }
    fn write(&mut self, next: Profile) -> Result<(), String> {
        next.validate()?;
        self.revision = self.store.commit(LOCAL, self.revision, &next)?;
        self.data = next;
        Ok(())
    }
    pub fn enter(&mut self, name: &str) -> Result<(), String> {
        if let Some(ref e) = self.error {
            return Err(e.clone());
        }
        let name = validate_name(name)?;
        if self.data.name != name {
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

pub fn install(app: &mut App) {
    let folder = if std::env::args().any(|s| s == "--login-preview") {
        app.init_resource::<crate::demo::Recording>()
            .add_systems(PreUpdate, preview.after(bevy::input::InputSystems));
        PathBuf::from(format!("target/login-preview/{}", std::process::id()))
    } else {
        crate::settings::settings_path()
            .parent()
            .unwrap()
            .to_owned()
    };
    app.insert_resource(Session::open(folder))
        .add_systems(
            PreUpdate,
            restore
                .run_if(not(resource_exists::<Login>))
                .before(crate::panels::input),
        )
        .add_systems(Last, checkpoint.run_if(not(resource_exists::<Login>)));
}

fn restore(
    mut session: ResMut<Session>,
    mut panels: ResMut<Panels>,
    actor: Single<
        (
            &mut Character,
            &mut Hero,
            &mut Visit,
            &mut Progress,
            &mut crate::inventory::Bag,
            &mut crate::quests::Quests,
        ),
        With<LocalPlayer>,
    >,
) {
    if session.active || session.name.is_none() {
        return;
    }
    let (mut c, mut h, mut v, mut p, mut bag, mut q) = actor.into_inner();
    let data = &session.data;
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
    *v = Visit::start();
    h.reset_to(Hero::in_town(data.safe.into()));
    h.combat.life = data.life;
    if session.first {
        panels.notify(format!(
            "掌柜    {}少侠，里面请！\n没听见钟，我还当是天亮早了。",
            c.name
        ));
    }
    session.active = true;
}

fn checkpoint(
    mut session: ResMut<Session>,
    mut panels: ResMut<Panels>,
    actor: Single<
        (
            &Character,
            &Hero,
            &Visit,
            &Progress,
            &crate::inventory::Bag,
            &crate::quests::Quests,
        ),
        With<LocalPlayer>,
    >,
    time: Res<Time<Real>>,
    mut last: Local<f64>,
    mut exit: MessageReader<AppExit>,
) {
    if !session.active {
        return;
    }
    let (c, h, v, p, bag, q) = actor.into_inner();
    let now = time.elapsed_secs_f64();
    let due = now - *last >= 3. || !exit.is_empty();
    if !due
        && (session.error.is_some()
            || (c.inn == session.data.inn
                && p == &session.data.progress
                && q == &session.data.quests
                && bag.gold == session.data.bag.gold
                && bag.slots == session.data.bag.slots))
    {
        return;
    }
    *last = now;
    let mut next = session.data.clone();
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
        next.safe = Visit::local(h).to_array();
    }
    if !matches!(v.scene, crate::scene::Scene::Court(_)) && h.combat.life > 0 {
        next.life = h.combat.life
    }
    next.life = next.life.min(p.stats().max_life);
    if next == session.data {
        return;
    }
    if let Err(err) = session.write(next) {
        panels.notify(err.clone());
        session.error = Some(err)
    } else {
        session.error = None;
    }
    exit.clear();
}

fn preview(
    mut frame: Local<u32>,
    boot: Option<Res<crate::loading::Loading>>,
    login: Option<Res<Login>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    session: Res<Session>,
    mut cmd: Commands,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    if boot.is_some() {
        return;
    }
    *frame += 1;
    keys.reset_all();
    match *frame {
        5 | 30 | 52 => {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/login-{}.png", *frame)));
        }
        9 => keys.press(KeyCode::Tab),
        12 | 17 => keys.press(KeyCode::Enter),
        42 => keys.press(KeyCode::KeyC),
        n if n > 65 && pending.is_empty() => {
            assert!(login.is_none() && session.active && session.revision > 0);
            exit.write(AppExit::Success);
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
    s.store.commit(LOCAL, s.revision, &trained).unwrap();
    let mut bad = Session::open(folder.clone());
    assert!(bad.enter("新档").is_err());
    assert_eq!(s.store.load(LOCAL).unwrap().unwrap().data, trained);
    std::fs::remove_dir_all(folder).unwrap();
}
