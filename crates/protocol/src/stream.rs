//! Ordered, per-connection binary frames. Personal state uses the last
//! delivered snapshot. A cell shares one compressed set of peer changes.
//! A skipped watch update or cell transfer always gets a complete peer block.
use crate::{
    MAX_FRAME,
    world::{Update, personal_delta, restore},
};
use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct Block {
    id: u64,
    from: u64,
    raw: Arc<str>,
    previous: Option<Arc<str>>,
    full: OnceLock<Vec<u8>>,
    patch: OnceLock<Option<Vec<u8>>>,
    legacy: OnceLock<String>,
}

impl Block {
    // Retain only the preceding raw bytes, never a chain of blocks. Compression
    // happens on demand on a socket thread, once per distinct audience.
    pub fn new(raw: String, old: Option<&Self>) -> Self {
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            from: old.map_or(0, |o| o.id),
            previous: old.map(|o| o.raw.clone()),
            raw: raw.into(),
            full: OnceLock::new(),
            patch: OnceLock::new(),
            legacy: OnceLock::new(),
        }
    }
    fn full(&self) -> &[u8] {
        self.full
            .get_or_init(|| compress_to_vec(self.raw.as_bytes(), 4))
    }
    fn patch(&self) -> Option<&[u8]> {
        self.patch
            .get_or_init(|| {
                let before = self.previous.as_deref()?;
                let raw = &*self.raw;
                if before == raw {
                    return Some(Vec::new());
                }
                // Comma-terminated spans are lossless even inside quoted UTF-8.
                // Changed membership or shape falls back to a full block.
                let mut prior = before.split_inclusive(',');
                let mut out = Vec::new();
                let mut offset = 0;
                for part in raw.split_inclusive(',') {
                    let before = prior.next()?;
                    if before != part {
                        for x in [offset, before.len(), part.len()] {
                            out.extend_from_slice(&(x as u32).to_le_bytes());
                        }
                        out.extend_from_slice(part.as_bytes());
                    }
                    offset += before.len();
                }
                if prior.next().is_some() {
                    return None;
                }
                let packed = compress_to_vec(&out, 4);
                (out.len() <= MAX_FRAME && packed.len() < self.full().len()).then_some(packed)
            })
            .as_deref()
    }
}

impl Update {
    pub fn legacy(&self) -> String {
        use base64::Engine;
        let mut data = self.data.clone();
        if let Some((at, len, block)) = &self.block {
            let encoded = block.legacy.get_or_init(|| {
                format!(
                    "\"{}\"",
                    base64::engine::general_purpose::STANDARD.encode(block.full())
                )
            });
            data.replace_range(*at..at + len, encoded);
        }
        data
    }
}
#[derive(Default)]
pub struct Encoder {
    last: u64,
    personal: String,
}
impl Encoder {
    pub fn encode(&mut self, f: &Update) -> Vec<u8> {
        let mut state = f.data.clone();
        let (at, mode, peers) = if let Some((pos, len, b)) = &f.block {
            state.replace_range(*pos..pos + len, "[]");
            let patch = if b.from == self.last { b.patch() } else { None };
            self.last = b.id;
            match patch {
                Some(p) => (*pos, 2, p),
                None => (*pos, 1, b.full()),
            }
        } else {
            self.last = 0;
            (0, 0, &[][..])
        };
        let body = personal_delta(&self.personal, &state);
        self.personal = state;
        let mut out = Vec::with_capacity(29 + body.len() + peers.len());
        out.extend_from_slice(b"SM01");
        out.extend_from_slice(&f.epoch.to_le_bytes());
        out.extend_from_slice(&f.tick.to_le_bytes());
        out.extend_from_slice(&f.ack.to_le_bytes());
        out.extend_from_slice(&(at as u32).to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.push(mode);
        out.extend_from_slice(body.as_bytes());
        out.extend_from_slice(peers);
        out
    }
}
fn word(bytes: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?))
}
fn apply(old: &str, mut patch: &[u8]) -> Option<String> {
    let mut out = String::new();
    let mut cursor = 0;
    while !patch.is_empty() {
        let at = word(patch, 0)? as usize;
        let removed = word(patch, 4)? as usize;
        let inserted = word(patch, 8)? as usize;
        out.push_str(old.get(cursor..at)?);
        out.push_str(std::str::from_utf8(patch.get(12..12 + inserted)?).ok()?);
        if out.len() > MAX_FRAME {
            return None;
        }
        cursor = at + removed;
        patch = patch.get(12 + inserted..)?;
    }
    out.push_str(old.get(cursor..)?);
    (out.len() <= MAX_FRAME).then_some(out)
}
#[derive(Default)]
pub struct Decoder {
    personal: String,
    peers: String,
    tick: u64,
}
impl Decoder {
    pub fn decode(&mut self, packet: &[u8], epoch: u32) -> Option<(u64, String)> {
        if packet.len() > MAX_FRAME
            || !packet.starts_with(b"SM01")
            || epoch == 0
            || word(packet, 4)? != epoch
        {
            return None;
        }
        let tick = u64::from_le_bytes(packet.get(8..16)?.try_into().ok()?);
        if tick <= self.tick {
            return None;
        }
        let at = word(packet, 20)? as usize;
        let end = 29 + word(packet, 24)? as usize;
        let body = std::str::from_utf8(packet.get(29..end)?).ok()?;
        let state = restore(&self.personal, body.into())?;

        let tail = &packet[end..];
        let inflate = || decompress_to_vec_with_limit(tail, MAX_FRAME).ok();
        // Borrow unchanged peers. Commit both baselines only after all
        // boundaries and decompressed sizes have been validated.
        let changed = match packet[28] {
            0 if tail.is_empty() => Some(String::new()),
            1 => Some(String::from_utf8(inflate()?).ok()?),
            2 if !self.peers.is_empty() && tail.is_empty() => None,
            2 if !self.peers.is_empty() => Some(apply(&self.peers, &inflate()?)?),
            _ => return None,
        };
        let peers = changed.as_ref().unwrap_or(&self.peers);
        let picture = if packet[28] == 0 {
            state.clone()
        } else {
            if state.get(at..at + 2) != Some("[]")
                || peers.is_empty()
                || state.len() + peers.len() - 2 > MAX_FRAME
            {
                return None;
            }
            let mut out = String::with_capacity(state.len() + peers.len() - 2);
            out.push_str(&state[..at]);
            out.push_str(peers);
            out.push_str(&state[at + 2..]);
            out
        };
        if let Some(new) = changed {
            self.peers = new;
        }
        self.tick = tick;
        self.personal = state;
        Some((tick, picture))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Save;
    use std::sync::Arc;
    #[test]
    fn skipped_frames_rebase_and_bad_packets_do_not_advance() {
        let mut encoder = Encoder::default();
        let mut decoder = Decoder::default();
        let mut prev = None;
        for tick in 1..=5 {
            let mut peers = (0..100).map(|i| format!("甲,{i}")).collect::<Vec<_>>();
            peers[3] = format!("乙,{}", tick.min(4));
            let raw = serde_json::to_string(&peers).unwrap();
            let block = Arc::new(Block::new(raw.clone(), prev.as_deref()));
            prev = Some(block.clone());
            if tick == 3 {
                continue;
            }
            let data = format!(r#"["我","x",{tick}]"#);
            let frame = Update {
                durable: String::new(),
                actor: 1,
                epoch: 7,
                tick,
                ack: 0,
                saved: Save {
                    profile: String::new(),
                    level: 1,
                    xp: 0,
                    gold: 0,
                },
                block: Some((data.find("\"x\"").unwrap(), 3, block)),
                data,
            };
            let packet = encoder.encode(&frame);
            assert_eq!(packet[28], if tick == 2 || tick == 5 { 2 } else { 1 });
            assert!(decoder.decode(&packet, 8).is_none());
            assert!(decoder.decode(&packet[..28], 7).is_none());
            assert_eq!(
                decoder.decode(&packet, 7),
                Some((tick, format!(r#"["我",{raw},{tick}]"#)))
            );
            assert!(decoder.decode(&packet, 7).is_none());
        }
        assert!(apply("甲", &[1; 12]).is_none());
    }
}
