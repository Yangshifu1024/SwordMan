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
    Disconnect,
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
    pub durable: std::sync::Arc<str>,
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
fn expand_payload(payload: &str) -> Option<String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .ok()?;
    let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes, super::MAX_FRAME).ok()?;
    String::from_utf8(raw).ok()
}
pub fn expand(data: String) -> Option<String> {
    let Some(payload) = data.strip_prefix('~') else {
        return Some(data);
    };
    expand_payload(payload)
}

#[derive(Serialize, Deserialize, Default)]
pub struct Settlement {
    pub timings: Vec<(u16, [u64; 6])>,
    /// 本步目录写入影响的角色。无法完整列举时，全区等待提交。
    #[serde(skip)]
    pub directory_wait: Option<std::collections::BTreeSet<u64>>,
    /// 托管状态或额度变更时，包含启停角色及受影响账号的全部在线角色。
    #[serde(skip)]
    pub meter_wait: Option<std::collections::BTreeSet<u64>>,
    /// 仅供本进程决定发帧时机，不改变必写钱包或账本内容。
    #[serde(skip)]
    pub market_wait: std::collections::BTreeSet<u64>,
    /// 本步读取交易行的角色，包括操作失败后自动刷新的请求者。
    #[serde(skip)]
    pub market_readers: std::collections::BTreeSet<u64>,
    pub ledger: Option<String>,
    pub journal: Vec<String>,
    /// 交易发生时的角色和连接代次。合并后不能用重连的新钱包替代原参与者。
    pub required: std::collections::BTreeSet<(u64, u32)>,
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
pub(crate) fn restore_into(previous: &str, data: &str, out: &mut String) -> Option<()> {
    let Some(patch) = data.strip_prefix('+') else {
        let Some(payload) = data.strip_prefix('~') else {
            out.clear();
            out.push_str(data);
            return Some(());
        };
        *out = expand_payload(payload)?;
        return Some(());
    };
    let (prefix, rest) = patch.split_once(':')?;
    let (suffix, encoded) = rest.split_once(':')?;
    let start = prefix.parse::<usize>().ok()?;
    let end = previous.len().checked_sub(suffix.parse::<usize>().ok()?)?;
    let owned;
    let mid = if let Some(payload) = encoded.strip_prefix('~') {
        owned = expand_payload(payload)?;
        owned.as_str()
    } else {
        encoded
    };
    let mid = mid.strip_prefix('=')?;
    if start > end || start + mid.len() + previous.len() - end > super::MAX_FRAME {
        return None;
    }
    let head = previous.get(..start)?;
    let tail = previous.get(end..)?;
    out.clear();
    out.reserve(head.len() + mid.len() + tail.len());
    out.push_str(head);
    out.push_str(mid);
    out.push_str(tail);
    Some(())
}
pub fn restore(previous: &str, data: String) -> Option<String> {
    let mut out = String::new();
    restore_into(previous, &data, &mut out)?;
    Some(out)
}

#[cfg(test)]
mod tests;
