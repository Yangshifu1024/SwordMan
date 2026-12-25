//! A local account owns the stable ID. Never use a display name as a path.
use crate::{
    character::{Character, CharacterId, InnId, LocalPlayer, WeaponId},
    movement::Hero,
    progression::Progress,
    scene::Arenas,
    storage::{FileStore, Store},
    town::{SPAWN, Visit},
};
use bevy::prelude::*;

#[cfg(not(headless))]
use crate::{login::Login, panels::Panels};
#[cfg(not(headless))]
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use game_core::validate_name;
use std::path::PathBuf;

const LOCAL: CharacterId = CharacterId(1);
mod profile;
pub use profile::Profile;
#[derive(Resource, Default)]
pub struct Session {
    // Tours have the same validated transactions but no backing file.
    store: Option<Box<dyn Store + Send + Sync>>,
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
            store: Some(Box::new(FileStore::new(folder))),
            ..default()
        };
        s.reload();
        s
    }
    pub fn select_slot(&mut self, id: CharacterId) {
        if self.active || !matches!(id.0, 1 | 2) || self.data.id == id {
            return;
        }
        self.data = Profile::fresh(id, default());
        self.first = false;
        self.reload();
    }
    pub fn select_school(&mut self, school: crate::character::School) {
        if self.active || self.error.is_some() || self.revision != 0 {
            return;
        }
        self.data = Profile::fresh(self.data.id, school);
    }
    pub fn slot(&self) -> (u64, crate::character::School) {
        (self.data.id.0, self.data.school)
    }
    pub fn reload(&mut self) {
        let Some(store) = &self.store else { return };
        self.error = None;
        self.recovered_inn = false;
        self.name = None;
        self.revision = 0;
        self.data = Profile::fresh(self.data.id, default());
        match store.load(self.data.id) {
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
        store.load(self.data.id).unwrap().unwrap().data
    }

    pub fn chapter(&self) -> &'static str {
        self.data.city.title()
    }
    pub fn location_label(&self) -> &'static str {
        crate::town::nearest_in(self.data.city.scene(), self.data.safe.into()).name
    }
    pub fn ledger(&self) -> &crate::endgame::Ledger {
        &self.data.endgame
    }
    pub fn snapshot(&self) -> Profile {
        self.data.clone()
    }
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
    pub fn write(&mut self, next: Profile) -> Result<(), String> {
        if next.id != self.data.id || (self.revision != 0 && self.data.school != next.school) {
            return Err("角色栏或门派不符".into());
        }
        next.validate()?;
        self.revision = match &self.store {
            Some(store) => store.commit(self.data.id, self.revision, &next)?,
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

#[cfg(not(headless))]
include!("save_desktop.rs");

#[test]
fn archer_local_slots_versions_and_legacy_bytes_stay_separate() {
    use crate::character::School;
    let path = std::env::temp_dir().join(format!(
        "archer-slots-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut s = Session::open(path.clone());
    s.enter("剑").unwrap();
    let original = std::fs::read(path.join("character-1.json")).unwrap();
    s.select_slot(CharacterId(2));
    s.select_school(School::Archer);
    assert!(!path.join("character-2.json").exists());
    s.enter("弓").unwrap();
    let mut a = s.snapshot();
    assert_eq!(a.life, 80);
    a.life = 21;
    s.write(a).unwrap();
    s.select_slot(CharacterId(1));
    assert_eq!(s.name.as_deref(), Some("剑"));
    assert_eq!(s.revision(), 1);
    s.select_slot(CharacterId(2));
    assert_eq!(s.data.life, 21);
    assert_eq!(s.revision(), 2);
    assert!(matches!(
        s.data.weapon,
        crate::character::Weapon::Moonchaser(WeaponId(2))
    ));
    let data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path.join("character-2.json")).unwrap()).unwrap();
    assert_eq!(data["version"], 3);
    assert_eq!(
        std::fs::read(path.join("character-1.json")).unwrap(),
        original
    );
    std::fs::remove_dir_all(path).unwrap();
}
