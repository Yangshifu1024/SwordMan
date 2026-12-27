//! The format version describes the JSON schema. The revision counts successful
//! commits for one character. Revision zero means the file must not exist.
use crate::{character::CharacterId, save::Profile};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, read},
    io::Write,
    path::Path,
};
use std::{io, path::PathBuf};

pub trait Store {
    fn load(&self, id: CharacterId) -> Result<Option<Record>, String>;
    fn commit(&self, id: CharacterId, expected: u64, data: &Profile) -> Result<u64, String>;
    fn delete(&self, id: CharacterId, expected: u64) -> Result<(), String>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub missing_inn: bool,
    pub revision: u64,
    pub data: Profile,
}

const VERSION: u32 = 2;

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    version: u32,
    revision: u64,
    data: T,
}

#[derive(Clone, Debug)]
pub struct FileStore {
    folder: PathBuf,
}

impl FileStore {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, id: CharacterId) -> PathBuf {
        self.folder.join(format!("character-{}.json", id.0))
    }
}

fn write_error(error: io::Error) -> String {
    format!("角色存档写入失败，请重试（{error}）")
}

impl Store for FileStore {
    fn load(&self, id: CharacterId) -> Result<Option<Record>, String> {
        let bytes = match read(self.path(id).as_path()) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("角色存档读取失败（{e}）")),
        };
        let mut file: Envelope<serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|_| "角色存档格式损坏")?;
        if file.version > VERSION
            && !(file.version == 5 && file.data["school"] == "Embroiderer")
            && !(file.version == 4 && file.data["school"] == "Umbrella")
            && !(file.version == 3 && file.data["school"] == "Archer")
        {
            return Err("角色存档版本较新，请更新游戏".into());
        }
        // The v0 profile may omit the name and school. Only Profile supplies
        // those defaults. Never infer identity or rewrite a file during load.
        if file.revision == 0 || file.data.get("id").is_none() {
            return Err("角色存档缺少有效的版本或身份".into());
        }
        if file.version < 5 && file.data["school"] == "Embroiderer"
            || file.version < 4 && file.data["school"] == "Umbrella"
            || file.version < 3 && file.data["school"] == "Archer"
        {
            return Err("存档版本与职业不符".into());
        }
        let missing_inn = file.data.get("inn").is_none();
        crate::inventory::migrate_bag(&mut file.data);
        let mut data: Profile = serde_json::from_value(file.data)
            .map_err(|_| "无法读取角色资料，请检查存档或更新游戏")?;
        if data.id != id || data.school != data.progress.school || !data.school.accepts(data.weapon)
        {
            return Err("角色身份与存档不符".into());
        }
        data.quests.migrate_cargo(&mut data.bag);
        Ok(Some(Record {
            missing_inn,
            revision: file.revision,
            data,
        }))
    }

    fn commit(&self, id: CharacterId, expected: u64, data: &Profile) -> Result<u64, String> {
        if data.id != id || data.school != data.progress.school || !data.school.accepts(data.weapon)
        {
            return Err("不能覆盖其他角色的存档".into());
        }
        let path = self.path(id);
        // Lock a stable sibling, since rename replaces the save file itself.
        // Keep this handle open through the revision check and replacement.
        let _lock = lock(&path).map_err(write_error)?;
        let current = self.load(id)?.map_or(0, |record| record.revision);
        if current != expected {
            return Err("角色存档已变更，请重新读取".into());
        }
        // 栏位重用时继续递增，防止仍在运行的旧角色覆盖新档。
        let last = if current == 0 {
            match fs::read_to_string(path.with_extension("revision")) {
                Ok(value) => value.parse().map_err(|_| "角色栏修订号损坏")?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
                Err(e) => return Err(write_error(e)),
            }
        } else {
            current
        };
        let revision = last.checked_add(1).ok_or("角色存档修订号已达上限")?;
        let bytes = serde_json::to_vec_pretty(&Envelope {
            version: if data.school == crate::character::School::Embroiderer {
                5
            } else if data.school == crate::character::School::Umbrella {
                4
            } else if data.school == crate::character::School::Archer {
                3
            } else {
                VERSION
            },
            revision,
            data,
        })
        .map_err(|_| "无法编码角色资料")?;
        replace(&path, &bytes).map_err(write_error)?;
        Ok(revision)
    }

    fn delete(&self, id: CharacterId, expected: u64) -> Result<(), String> {
        let path = self.path(id);
        let _lock = lock(&path).map_err(write_error)?;
        if expected == 0 || self.load(id)?.is_none_or(|r| r.revision != expected) {
            return Err("存档已变更，请重新确认角色".into());
        }
        replace(
            &path.with_extension("revision"),
            expected.to_string().as_bytes(),
        )
        .map_err(write_error)?;
        fs::remove_file(path).map_err(|e| format!("删除角色失败（{e}）"))
    }
}

fn lock(path: &Path) -> io::Result<File> {
    fs::create_dir_all(path.parent().unwrap())?;
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    // Under the per-character lock, any previous temporary file is stale.
    if let Err(e) = fs::remove_file(&tmp)
        && e.kind() != io::ErrorKind::NotFound
    {
        return Err(e);
    }
    let mut file = File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

// These tests exercise temporary files, file locking and atomic replacement.

#[cfg(test)]
mod tests;
