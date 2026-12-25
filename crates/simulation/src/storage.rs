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
        let file: Envelope<serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|_| "角色存档格式损坏")?;
        if file.version > VERSION && !(file.version == 3 && file.data["school"] == "Archer") {
            return Err("角色存档版本较新，请更新游戏".into());
        }
        // The v0 profile may omit the name and school. Only Profile supplies
        // those defaults. Never infer identity or rewrite a file during load.
        if file.revision == 0 || file.data.get("id").is_none() {
            return Err("角色存档缺少有效的版本或身份".into());
        }
        if file.version < 3 && file.data["school"] == "Archer" {
            return Err("存档版本与职业不符".into());
        }
        let missing_inn = file.data.get("inn").is_none();
        let data: Profile = serde_json::from_value(file.data)
            .map_err(|_| "无法读取角色资料，请检查存档或更新游戏")?;
        if data.id != id || data.school != data.progress.school || !data.school.accepts(data.weapon)
        {
            return Err("角色身份与存档不符".into());
        }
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
        let revision = current.checked_add(1).ok_or("角色存档修订号已达上限")?;
        let bytes = serde_json::to_vec_pretty(&Envelope {
            version: if data.school == crate::character::School::Archer {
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
mod tests {
    use super::*;
    use serde_json::json;

    fn with_store(label: &str, test: impl FnOnce(&FileStore)) {
        let folder = std::env::temp_dir().join(format!("swordman-{label}-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        test(&FileStore::new(folder.clone()));
        fs::remove_dir_all(folder).unwrap();
    }

    fn profile(id: u64, name: &str) -> Profile {
        Profile {
            id: CharacterId(id),
            name: name.to_owned(),
            ..Profile::default()
        }
    }

    #[test]
    fn identical_names_and_renames_do_not_change_ownership() {
        with_store("profiles", |store| {
            let mut first = profile(1, "听澜");
            let second = profile(2, "听澜");
            for data in [&first, &second] {
                assert_eq!(store.load(data.id).unwrap(), None);
                assert_eq!(store.commit(data.id, 0, data).unwrap(), 1);
            }
            first.name = "沈听澜".into();
            assert!(store.commit(second.id, 1, &first).is_err());
            assert!(store.commit(first.id, 0, &first).is_err());
            assert_eq!(store.commit(first.id, 1, &first).unwrap(), 2);
            let reopened = FileStore::new(store.folder.clone());
            assert_eq!(reopened.load(first.id).unwrap().unwrap().data, first);
            assert_eq!(reopened.load(second.id).unwrap().unwrap().data, second);
        });
    }

    #[test]
    fn competing_writers_cannot_both_commit_the_same_revision() {
        with_store("conflict", |store| {
            let id = CharacterId(1);
            store.commit(id, 0, &profile(1, "隼")).unwrap();
            let writes = std::thread::scope(|scope| {
                let threads = ["听澜", "知秋"]
                    .map(|name| scope.spawn(move || store.commit(id, 1, &profile(1, name))));
                threads.map(|thread| thread.join().unwrap())
            });
            assert!(matches!(writes, [Ok(2), Err(_)] | [Err(_), Ok(2)]));
            assert_eq!(store.load(id).unwrap().unwrap().revision, 2);
        });
    }

    #[test]
    fn three_chapter_save_keeps_inventory_and_northern_quest_when_opening_tianque() {
        use crate::{quests::Quest, save::Session, scene::City};
        with_store("three-chapters", |store| {
            let id = CharacterId(1);
            let path = store.path(id);
            let original = json!({
                "version": 2, "revision": 17,
                "data": {
                    "id": 1, "name": "知秋", "city": "Beiming",
                    "progress": {"level":150,"xp":77,"prestige":0,"prestige_xp":0,
                        "qigong":vec![0;16],"enhancement":81},
                    "bag":{"gold":380,"slots":[{"item":"RevivePill","count":79}],
                        "filter":{"blocked_items":["RareGear"]}},
                    "quests":{"active":{"EmptyBags":0},"selections":{"Beiming":"EmptyBags"}}
                }
            })
            .to_string();
            fs::write(&path, &original).unwrap();
            let mut session = Session::open(store.folder.clone());
            assert_eq!(session.error, None);
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            let mut data = session.snapshot();
            assert_eq!(
                data.quests.refresh_at(City::Tianque, 150),
                Some(Quest::Receipt)
            );
            session.write(data.clone()).unwrap();
            let upgraded = Session::open(store.folder.clone());
            assert_eq!(upgraded.revision(), 18);
            assert_eq!(upgraded.snapshot(), data);
            let saved = serde_json::to_value(upgraded.snapshot()).unwrap();
            assert_eq!(
                saved["quests"]["active"],
                json!({"EmptyBags":0,"Receipt":0})
            );
            assert_eq!(saved["quests"]["selections"]["Beiming"], "EmptyBags");
            assert_eq!(saved["bag"]["slots"][0]["count"], 79);
            assert_eq!(saved["bag"]["filter"]["blocked_items"], json!(["RareGear"]));
            assert_eq!(saved["progress"]["xp"], 77);
        });
    }

    #[test]
    fn loading_legacy_data_is_repeatable_and_does_not_write_until_commit() {
        with_store("legacy", |store| {
            let id = CharacterId(7);
            let path = store.path(id);
            let original = json!({"version": 0, "revision": 8, "data": {"id": id}}).to_string();
            fs::write(&path, &original).unwrap();
            let mut migrated = store.load(id).unwrap().unwrap();
            assert_eq!(store.load(id).unwrap().unwrap(), migrated);
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            assert_eq!(migrated.revision, 8);
            migrated.data.name = "听澜".into();
            assert_eq!(store.commit(id, 8, &migrated.data).unwrap(), 9);
            assert_eq!(store.load(id).unwrap().unwrap().data, migrated.data);
            let file: Envelope<Profile> = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            assert_eq!(file.version, VERSION);
        });
    }

    #[test]
    fn bad_files_cannot_be_overwritten_even_by_a_new_character() {
        with_store("corrupt", |store| {
            let data = profile(1, "隼");
            let id = data.id;
            let path = store.path(id);
            for original in [
                "{".to_owned(),
                json!({"version": 1, "revision": 1, "data": {}}).to_string(),
                json!({"version": 1, "revision": 0, "data": data}).to_string(),
                json!({"version": 1, "revision": 1, "data": profile(2, "隼")}).to_string(),
                json!({"version": VERSION + 1, "revision": 1, "data": data}).to_string(),
            ] {
                fs::write(&path, &original).unwrap();
                assert!(store.load(id).is_err());
                assert!(store.commit(id, 0, &data).is_err());
                assert!(store.commit(id, 1, &data).is_err());
                assert_eq!(fs::read_to_string(&path).unwrap(), original);
            }
        });
    }

    #[test]
    fn failed_write_preserves_the_previous_save_and_allows_retry() {
        with_store("retry", |store| {
            let original = profile(1, "隼");
            let id = original.id;
            let update = profile(1, "听澜");
            store.commit(id, 0, &original).unwrap();
            // Block the staging path even when the tests run as a privileged user.
            let tmp = store.path(id).with_extension("tmp");
            fs::create_dir(&tmp).unwrap();
            assert!(store.commit(id, 1, &update).is_err());
            assert_eq!(store.load(id).unwrap().unwrap().data, original);
            fs::remove_dir(&tmp).unwrap();
            fs::write(&tmp, b"{").unwrap();
            assert_eq!(store.commit(id, 1, &update).unwrap(), 2);
            assert!(!tmp.exists());
            assert_eq!(store.load(id).unwrap().unwrap().data, update);
        });
    }
}
