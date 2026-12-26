//! Internal simulation commands. Never deserialize these types from a player socket.
//! Only the authenticated server supplies character identities and saved data.
use super::Intent;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Save {
    pub school: String,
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
    Revoke,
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
    #[serde(skip)]
    pub durable: String,
    #[serde(skip)]
    pub block: Option<(usize, usize, std::sync::Arc<crate::stream::Block>)>,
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

#[derive(Serialize, Deserialize, Default)]
pub struct Settlement {
    pub timings: Vec<(u16, [u64; 6])>,
    pub ledger: Option<String>,
    pub journal: Vec<String>,
    pub required: Vec<u64>,
    pub hosted: Vec<u64>,
    pub pending: bool,
}

/// WebSocket messages are ordered. Compute the patch against the last picture
/// actually sent to this socket, never an intermediate watch-channel value.
pub fn delta(previous: &str, current: &str) -> String {
    difference(previous, current, false)
}

/// Shared crowd bytes are outside this patch. Even a long field update
/// (monsters, journal, etc.) contains compressible JSON here.
pub(crate) fn personal_delta(previous: &str, current: &str) -> String {
    difference(previous, current, true)
}
fn difference(previous: &str, current: &str, personal: bool) -> String {
    if previous.is_empty() {
        return compact(current);
    }
    let mut start = previous
        .bytes()
        .zip(current.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !current.is_char_boundary(start) {
        start -= 1
    }
    let mut end = previous[start..]
        .bytes()
        .rev()
        .zip(current[start..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !current.is_char_boundary(current.len() - end) {
        end -= 1
    }
    if start + end < 64 {
        return compact(current);
    }
    let diff = &current[start..current.len() - end];
    // Large changes typically include a shared, already compressed crowd.
    // Avoid recompressing that block for every recipient on the async runtime.
    let body = if diff.len() < 256 || (!personal && diff.len() >= 4096) {
        format!("={diff}")
    } else {
        compact(&format!("={diff}"))
    };
    format!("+{start}:{end}:{body}")
}
pub fn restore(previous: &str, data: String) -> Option<String> {
    let Some(patch) = data.strip_prefix('+') else {
        return expand(data);
    };
    let (prefix, rest) = patch.split_once(':')?;
    let (suffix, encoded) = rest.split_once(':')?;
    let start = prefix.parse::<usize>().ok()?;
    let end = previous.len().checked_sub(suffix.parse::<usize>().ok()?)?;
    let mid = expand(encoded.to_string())?;
    let mid = mid.strip_prefix('=')?;
    if start > end || start + mid.len() + previous.len() - end > super::MAX_FRAME {
        return None;
    }
    Some(format!(
        "{}{}{}",
        previous.get(..start)?,
        mid,
        previous.get(end..)?
    ))
}
#[test]
fn ordered_patches_are_utf8_safe() {
    let old = "青墨镇".repeat(130);
    for next in [
        old.clone(),
        old.replacen("青", "静", 1),
        old.replacen("墨", "~:江湖", 80),
        old[..120].to_owned(),
    ] {
        let packet = delta(&old, &next);
        assert!(packet.starts_with('+'));
        assert_eq!(restore(&old, packet), Some(next));
    }
    assert_eq!(restore(&old, "+1:0:=x".into()), None);
    assert_eq!(restore(&old, "+0:999999:=x".into()), None);
}

#[test]
fn long_field_changes_are_compressed_only_for_separated_streams() {
    let header = "战斗".repeat(20);
    let before = format!("{header}A{}", "旧值".repeat(1200));
    let after = format!("{header}B{}", "新值".repeat(1200));
    let wire = personal_delta(&before, &after);
    assert!(wire.len() < delta(&before, &after).len());
    assert_eq!(restore(&before, wire).unwrap(), after);
}
