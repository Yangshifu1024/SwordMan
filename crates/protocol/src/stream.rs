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
    sparse: OnceLock<Option<Vec<u8>>>,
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
            sparse: OnceLock::new(),
            legacy: OnceLock::new(),
        }
    }
    fn full(&self) -> &[u8] {
        self.full
            .get_or_init(|| compress_to_vec(self.raw.as_bytes(), 4))
    }
    fn sparse(&self) -> Option<&[u8]> {
        self.sparse
            .get_or_init(|| {
                let changes = diff(self.previous.as_deref()?, &self.raw)?;
                if changes.is_empty() {
                    return Some(changes);
                }
                let packed = compress_to_vec(&changes, 4);
                (changes.len() < self.raw.len() / 2 || packed.len() < self.full().len())
                    .then_some(packed)
            })
            .as_deref()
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
    sparse: bool,
    last: u64,
    personal: String,
}
impl Encoder {
    pub fn sparse() -> Self {
        Self {
            sparse: true,
            ..Default::default()
        }
    }
    pub fn encode(&mut self, f: &Update) -> Vec<u8> {
        let mut state = std::borrow::Cow::Borrowed(f.data.as_str());
        let (at, mode, peers) = if let Some((pos, len, b)) = &f.block {
            if f.data.get(*pos..pos + len) != Some("[]") {
                state.to_mut().replace_range(*pos..pos + len, "[]");
            }
            let patch = if b.from != self.last {
                None
            } else if self.sparse {
                b.sparse()
            } else {
                b.patch()
            };
            self.last = b.id;
            match patch {
                Some(p) => (*pos, if self.sparse { 3 } else { 2 }, p),
                None => (*pos, 1, b.full()),
            }
        } else {
            self.last = 0;
            (0, 0, &[][..])
        };
        let body = if self.sparse {
            match diff(&self.personal, &state) {
                Some(mut bytes) if bytes.len() <= 128 => {
                    bytes.insert(0, 1);
                    bytes
                }
                Some(bytes) if bytes.len() < state.len() / 2 => {
                    let mut packed = compress_to_vec(&bytes, 1);
                    packed.insert(0, 2);
                    packed
                }
                _ => personal_delta(&self.personal, &state).into_bytes(),
            }
        } else {
            personal_delta(&self.personal, &state).into_bytes()
        };
        self.personal.clear();
        self.personal.push_str(&state);
        let mut out = Vec::with_capacity(29 + body.len() + peers.len());
        out.extend_from_slice(if self.sparse { b"SM02" } else { b"SM01" });
        out.extend_from_slice(&f.epoch.to_le_bytes());
        out.extend_from_slice(&f.tick.to_le_bytes());
        out.extend_from_slice(&f.ack.to_le_bytes());
        out.extend_from_slice(&(at as u32).to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.push(mode);
        out.extend_from_slice(&body);
        out.extend_from_slice(peers);
        out
    }
}
// Optional objects such as an active swing change the number of commas.
// Look for a nearby common field to keep the rest of a crowded scene aligned.
// This is only a byte matching heuristic. Quotes in names cannot change the
// reconstructed data, since even a false match emits the exact replacement.
fn key(span: &[u8]) -> Option<&[u8]> {
    let text = span.strip_prefix(b"\"")?;
    let end = text.iter().take(48).position(|&c| c == b'"')?;
    (text.get(end + 1) == Some(&b':')).then_some(&text[..end])
}

fn extend_to<'a>(
    field: Option<&[u8]>,
    source: &'a [u8],
    first: &'a [u8],
    rest: &mut (impl Iterator<Item = &'a [u8]> + Clone),
) -> Option<&'a [u8]> {
    let field = field?;
    // A swing includes an entire sampled dash path. When it appears or
    // disappears the next field (air_count) lies beyond a short lookahead.
    let budget = if field == b"air_count" { 256 } else { 24 };
    let ahead = rest
        .clone()
        .take(budget)
        .position(|span| key(span) == Some(field))?;
    let size = first.len() + rest.take(ahead + 1).map(<[u8]>::len).sum::<usize>();
    source.get(..size)
}

// Relative byte offsets make repeating records compress alike even when
// earlier fields grow. A span can split UTF-8. Validate only the final bytes.
fn diff(old: &str, new: &str) -> Option<Vec<u8>> {
    if old == new {
        return Some(vec![]);
    }
    let mut out = Vec::new();
    let mut prior = old.as_bytes().split_inclusive(|&b| b == b',');
    let mut current = new.as_bytes().split_inclusive(|&b| b == b',');
    let (mut left, mut right) = (old.as_bytes(), new.as_bytes());
    let mut skip = 0;
    while let Some(mut part) = current.next() {
        let mut before = prior.next()?;
        if before != part {
            let (a, b) = (key(before), key(part));
            if a != b {
                if let Some(span) = extend_to(a, right, part, &mut current) {
                    part = span;
                } else if let Some(span) = extend_to(b, left, before, &mut prior) {
                    before = span;
                }
            }
        }
        left = &left[before.len()..];
        right = &right[part.len()..];
        if before == part {
            skip += part.len();
            continue;
        }
        let prefix = before.iter().zip(part).take_while(|(a, b)| a == b).count();
        let suffix = before[prefix..]
            .iter()
            .rev()
            .zip(part[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let insert = &part[prefix..part.len() - suffix];
        for n in [skip + prefix, before.len() - prefix - suffix, insert.len()] {
            if n < 255 {
                out.push(n as u8);
            } else {
                out.push(255);
                out.extend_from_slice(&u32::try_from(n).ok()?.to_le_bytes());
            }
        }
        out.extend_from_slice(insert);
        if out.len() > MAX_FRAME {
            return None;
        }
        skip = suffix;
    }
    prior.next().is_none().then_some(out)
}

fn relative(old: &str, mut patch: &[u8]) -> Option<String> {
    let mut remaining = old.as_bytes();
    let mut out = Vec::with_capacity(old.len());
    while !patch.is_empty() {
        let mut number = || {
            let (&n, rest) = patch.split_first()?;
            patch = rest;
            if n < 255 {
                return Some(n as usize);
            }
            let n = word(patch, 0)?;
            patch = patch.get(4..)?;
            Some(n as usize)
        };
        let (skip, remove, size) = (number()?, number()?, number()?);
        let (keep, rest) = remaining.split_at_checked(skip)?;
        remaining = rest.get(remove..)?;
        let (insert, rest) = patch.split_at_checked(size)?;
        patch = rest;
        if out.len() + keep.len() + insert.len() > MAX_FRAME {
            return None;
        }
        out.extend_from_slice(keep);
        out.extend_from_slice(insert);
    }
    if out.len() + remaining.len() > MAX_FRAME {
        return None;
    }
    out.extend_from_slice(remaining);
    String::from_utf8(out).ok()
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
        let sparse = packet.starts_with(b"SM02");
        if packet.len() > MAX_FRAME
            || (!sparse && !packet.starts_with(b"SM01"))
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
        let body = packet.get(29..end)?;
        let state = match body {
            [1, bytes @ ..] if sparse && !self.personal.is_empty() => {
                relative(&self.personal, bytes)?
            }
            [2, bytes @ ..] if sparse && !self.personal.is_empty() => relative(
                &self.personal,
                &decompress_to_vec_with_limit(bytes, MAX_FRAME).ok()?,
            )?,
            [1 | 2, ..] => return None,
            _ => restore(&self.personal, std::str::from_utf8(body).ok()?.into())?,
        };

        let tail = &packet[end..];
        let inflate = || decompress_to_vec_with_limit(tail, MAX_FRAME).ok();
        // Borrow unchanged peers. Commit both baselines only after all
        // boundaries and decompressed sizes have been validated.
        let changed = match packet[28] {
            0 if tail.is_empty() => Some(String::new()),
            1 => Some(String::from_utf8(inflate()?).ok()?),
            3 if sparse && !self.peers.is_empty() && tail.is_empty() => None,
            3 if sparse && !self.peers.is_empty() => Some(relative(&self.peers, &inflate()?)?),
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
        for mut encoder in [Encoder::default(), Encoder::sparse()] {
            check(&mut encoder);
        }
    }
    #[test]
    fn relative_unicode_and_bounds() {
        let old = format!("{},甲,东西,99,10", "a".repeat(300));
        let next = old
            .replace("甲", "申")
            .replace("99", "9")
            .replace("10", "100");
        assert_eq!(relative(&old, &diff(&old, &next).unwrap()).unwrap(), next);
        assert!(diff(&old, "a").is_none());
        let idle = r#"["甲,乙",{"swing":null,"life":40,"end":1}]"#;
        let active = r#"["甲,丙",{"swing":{"id":2,"hits":[1,2]},"life":39,"end":1}]"#;
        for (a, b) in [(idle, active), (active, idle)] {
            assert_eq!(relative(a, &diff(a, b).unwrap()).unwrap(), b);
        }
        for malformed in [&[255, 1][..], &[1, 0, 1], &[1, 0, 1, 255], &[0, 20, 0]] {
            assert!(relative("甲", malformed).is_none());
        }
    }
    #[test]
    fn swing_path_can_appear_and_disappear_without_a_full_block() {
        let idle = r#"{"swing":null,"air_count":0,"stop":0}"#;
        let path = vec![[1.0, 2.0, 3.0]; 36];
        let active =
            serde_json::json!({"swing":{"path":path,"kind":"Light"},"air_count":0,"stop":0});
        let active = format!(r#"{{"swing":{},"air_count":0,"stop":0}}"#, active["swing"]);
        for (old, new) in [(idle, active.as_str()), (active.as_str(), idle)] {
            assert_eq!(relative(old, &diff(old, new).unwrap()).unwrap(), new);
        }
    }
    fn check(encoder: &mut Encoder) {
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
            assert_eq!(
                packet[28],
                if tick == 2 || tick == 5 {
                    if encoder.sparse { 3 } else { 2 }
                } else {
                    1
                }
            );
            if encoder.sparse && tick == 2 {
                let mut corrupt = packet.clone();
                corrupt[29] = 2; // Raw relative bytes are not DEFLATE.
                assert!(decoder.decode(&corrupt, 7).is_none());
                let mut corrupt = packet.clone();
                corrupt[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
                assert!(decoder.decode(&corrupt, 7).is_none());
            }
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
