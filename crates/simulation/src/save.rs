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

pub const LOCAL_SLOTS: u8 = 6;
const LOCAL: CharacterId = CharacterId(1);
mod profile;
pub use profile::Profile;
#[derive(Resource, Default)]
pub struct Session {
    // Tours have the same validated transactions but no backing file.
    store: Option<std::sync::Arc<dyn Store + Send + Sync>>,
    pending: Option<std::thread::JoinHandle<Result<(u64, Profile), String>>>,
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
            store: Some(std::sync::Arc::new(FileStore::new(folder))),
            ..default()
        };
        s.reload();
        s
    }
    pub fn select_slot(&mut self, id: CharacterId) {
        if self.active || !(1..=u64::from(LOCAL_SLOTS)).contains(&id.0) || self.data.id == id {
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
    fn read_slot(&self, id: CharacterId) -> Result<Option<(Profile, u64, bool)>, String> {
        let Some(store) = &self.store else {
            return Ok(None);
        };
        let Some(mut r) = store.load(id)? else {
            return Ok(None);
        };
        let recovered = r.missing_inn || r.data.inn.destination().is_none();
        if recovered {
            r.data.inn = InnId::RAIN;
        }
        r.data.validate()?;
        Ok(Some((r.data, r.revision, recovered)))
    }

    pub fn preview_slot(&self, id: CharacterId) -> Result<Option<Profile>, String> {
        if id == self.data.id {
            if let Some(error) = &self.error {
                return Err(error.clone());
            }
            return Ok((self.revision != 0).then(|| self.snapshot()));
        }
        Ok(self.read_slot(id)?.map(|r| r.0))
    }

    pub fn delete_selected(&mut self) -> Result<(), String> {
        if self.active || self.error.is_some() || self.revision == 0 {
            return Err("当前角色无法删除".into());
        }
        let store = self.store.as_ref().ok_or("临时角色无法删除")?;
        let result = store.delete(self.data.id, self.revision);
        self.first = false;
        self.reload();
        result
    }

    pub fn reload(&mut self) {
        // 重新读取以磁盘为准，先让上一笔写入结束。
        let _ = self.finish_checkpoint();
        if self.store.is_none() {
            return;
        }
        self.error = None;
        self.recovered_inn = false;
        self.name = None;
        self.revision = 0;
        self.data = Profile::fresh(self.data.id, default());
        match self.read_slot(self.data.id) {
            Ok(Some((data, revision, recovered))) => {
                self.recovered_inn = recovered;
                self.revision = revision;
                self.data = data;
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
    pub(crate) fn finish_checkpoint(&mut self) -> Result<(), String> {
        if let Some(job) = self.pending.take() {
            let (revision, profile) = job.join().map_err(|_| "存档线程已退出")??;
            self.revision = revision;
            self.data = profile;
        }
        Ok(())
    }
    pub fn write(&mut self, next: Profile) -> Result<(), String> {
        self.finish_checkpoint()?;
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

#[cfg(all(test, not(headless)))]
mod desktop_tests;

#[cfg(test)]
mod tests;
