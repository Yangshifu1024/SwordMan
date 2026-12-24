//! Private process boundary. Never deserialize these types from a player socket.
//! Only the authenticated server supplies character identities and saved data.
use super::Intent;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Save {
    pub profile: String,
    pub level: i32,
    pub xp: i64,
    pub gold: i64,
}
#[derive(Serialize, Deserialize, Debug)]
pub enum Change {
    Join { name: String, saved: Save },
    Keys(Intent),
    Operation { sequence: u32, data: String },
    Leave,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Command {
    pub actor: u64,
    pub epoch: u32,
    pub change: Change,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Update {
    pub actor: u64,
    pub epoch: u32,
    pub tick: u64,
    pub ack: u32,
    pub saved: Save,
    pub data: String,
}

/// Compact clients opt in at entry. Keep each picture independently decodable
/// because the host and both rendering bridges can replace unread snapshots.
pub fn compact(data: &str) -> String {
    use base64::Engine;
    let bytes = miniz_oxide::deflate::compress_to_vec(data.as_bytes(), 1);
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    if encoded.len() + 1 < data.len() {
        format!("~{encoded}")
    } else {
        data.to_owned()
    }
}
pub fn expand(data: String) -> Option<String> {
    use base64::Engine;
    let Some(payload) = data.strip_prefix('~') else {
        return Some(data);
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .ok()?;
    let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes, super::MAX_FRAME).ok()?;
    String::from_utf8(raw).ok()
}
#[test]
fn pictures_are_independent_and_bounded() {
    let data = "江湖".repeat(2048);
    let encoded = compact(&data);
    assert!(encoded.len() < data.len() / 2);
    assert_eq!(expand(encoded), Some(data));
    assert_eq!(expand("[]".into()).as_deref(), Some("[]"));
    assert!(expand("~?".into()).is_none());
    assert!(expand(compact(&"x".repeat(super::MAX_FRAME + 1))).is_none());
}
