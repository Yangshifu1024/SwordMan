//! Ordered, per-connection binary frames. Personal state uses the last
//! delivered snapshot. A cell shares one compressed set of peer changes.
//! A skipped watch update or cell transfer always gets a complete peer block.
mod motion;
use crate::{
    MAX_FRAME,
    world::{Update, personal_delta, restore},
};
use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit};
use motion::Motion;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct Block {
    id: u64,
    from: u64,
    raw: Arc<str>,
    previous: Option<Arc<str>>,
    full: OnceLock<Vec<u8>>,
    patch: OnceLock<Option<Vec<u8>>>,
    motion: Arc<OnceLock<Option<Motion>>>,
    prior_motion: Option<Arc<OnceLock<Option<Motion>>>>,
    motion_full: OnceLock<Vec<u8>>,
    motion_delta: OnceLock<Option<Vec<u8>>>,
    /// Motion patches from older blocks (skipped frames, other cells),
    /// keyed by the block the receiving connection last decoded.
    rebased: Mutex<Vec<(u64, Rebased)>>,
    fields: OnceLock<Option<Vec<u8>>>,
    sparse: OnceLock<Option<Vec<u8>>>,
    legacy: OnceLock<String>,
}

/// The decoded motion state a connection holds, by block id.
type Projection = Arc<OnceLock<Option<Motion>>>;
/// A cached motion patch, or `None` when a full block is smaller.
type Rebased = Option<Arc<Vec<u8>>>;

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
            motion: Arc::default(),
            prior_motion: old.map(|b| b.motion.clone()),
            motion_full: OnceLock::new(),
            motion_delta: OnceLock::new(),
            rebased: Mutex::default(),
            fields: OnceLock::new(),
            sparse: OnceLock::new(),
            legacy: OnceLock::new(),
        }
    }
    fn projection(&self) -> Option<&Motion> {
        self.motion
            .get_or_init(|| Motion::project(&self.raw))
            .as_ref()
    }
    // Only the projected values survive one frame. No prior Block is kept.
    fn motion(&self, consecutive: bool) -> Option<(u8, &[u8])> {
        let current = self.projection()?;
        if consecutive
            && let Some(delta) = self.motion_delta.get_or_init(|| {
                let previous = self.prior_motion.as_ref()?.get()?.as_ref()?;
                self.worthwhile(current.patch(previous)?)
            })
        {
            return Some((6, delta));
        }
        Some((
            5,
            self.motion_full
                .get_or_init(|| compress_to_vec(&current.full(), 4)),
        ))
    }
    fn worthwhile(&self, patch: Vec<u8>) -> Option<Vec<u8>> {
        let packed = compress_to_vec(&patch, 4);
        (patch.len() < self.raw.len() / 2 || packed.len() < self.full().len()).then_some(packed)
    }
    /// A motion patch from the state of block `from`, for a connection that
    /// skipped frames or changed cells. The decoder applies mode 6 to the
    /// state it last decoded, so any earlier block works as a base.
    fn rebase(&self, from: u64, old: &Motion) -> Rebased {
        let current = self.projection()?;
        let mut cache = self.rebased.lock().ok()?;
        if let Some((_, hit)) = cache.iter().find(|(id, _)| *id == from) {
            return hit.clone();
        }
        let patch = current
            .patch(old)
            .and_then(|p| self.worthwhile(p))
            .map(Arc::new);
        if cache.len() >= 8 {
            cache.remove(0);
        }
        cache.push((from, patch.clone()));
        patch
    }
    fn full(&self) -> &[u8] {
        self.full
            .get_or_init(|| compress_to_vec(self.raw.as_bytes(), 4))
    }
    fn sparse(&self, fields: bool) -> Option<&[u8]> {
        let cache = if fields { &self.fields } else { &self.sparse };
        cache
            .get_or_init(|| {
                let changes = changes(self.previous.as_deref()?, &self.raw, fields)?;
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
    motion: bool,
    fields: bool,
    sparse: bool,
    last: u64,
    personal: String,
    fallback: Option<Fallback>,
    /// Block id and motion state of the last frame sent with a projection.
    prior: Option<(u64, Projection)>,
}
/// Why the most recent frame carried a complete shared block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// The connection had no previous shared block.
    Baseline,
    /// The cell had no block in the preceding snapshot.
    Cell,
    /// The connection skipped a snapshot or moved to another audience.
    Skipped,
    /// Consecutive, but membership or shape prevented a delta.
    Shape,
}
impl Fallback {
    pub const ALL: [Self; 4] = [Self::Baseline, Self::Cell, Self::Skipped, Self::Shape];
    pub fn label(self) -> &'static str {
        match self {
            Self::Baseline => "完整块·无基线",
            Self::Cell => "完整块·新格",
            Self::Skipped => "完整块·跳帧或换格",
            Self::Shape => "完整块·成员或结构变化",
        }
    }
}
impl Encoder {
    /// Reason the last encoded frame fell back to a complete shared block.
    pub fn fallback(&self) -> Option<Fallback> {
        self.fallback
    }
    pub fn motion() -> Self {
        Self {
            motion: true,
            ..Self::fields()
        }
    }
    pub fn fields() -> Self {
        Self {
            fields: true,
            ..Self::sparse()
        }
    }
    pub fn sparse() -> Self {
        Self {
            sparse: true,
            ..Default::default()
        }
    }
    pub fn encode(&mut self, f: &Update) -> Vec<u8> {
        let mut state = std::borrow::Cow::Borrowed(f.data.as_str());
        let rebased;
        let (at, mode, peers) = if let Some((pos, len, b)) = &f.block {
            if f.data.get(*pos..pos + len) != Some("[]") {
                state.to_mut().replace_range(*pos..pos + len, "[]");
            }
            let consecutive = b.from == self.last;
            // A forced frame between cadence steps can repeat the held block.
            let same = b.id == self.last;
            let reason = if self.last == 0 {
                Fallback::Baseline
            } else if b.from == 0 {
                Fallback::Cell
            } else if !consecutive {
                Fallback::Skipped
            } else {
                Fallback::Shape
            };
            self.last = b.id;
            // The motion state the decoder holds after this frame.
            let prior = self.prior.take();
            if self.motion && b.projection().is_some() {
                self.prior = Some((b.id, b.motion.clone()));
            }
            if self.motion
                && !consecutive
                && let Some((from, cell)) = &prior
                && let Some(Some(old)) = cell.get()
                && let Some(patch) = b.rebase(*from, old)
            {
                self.fallback = None;
                rebased = patch;
                (*pos, 6, rebased.as_slice())
            } else if self.motion
                && let Some((mode, data)) = b.motion(consecutive)
            {
                self.fallback = (mode == 5).then_some(reason);
                (*pos, mode, data)
            } else {
                // An empty patch leaves the decoder's peers unchanged.
                let patch = if same && !self.motion {
                    Some(&[][..])
                } else if !consecutive || self.motion {
                    None
                } else if self.sparse {
                    b.sparse(self.fields)
                } else {
                    b.patch()
                };
                if patch.is_some() {
                    self.fallback = None;
                }
                match patch {
                    Some(p) => (
                        *pos,
                        if self.fields {
                            4
                        } else if self.sparse {
                            3
                        } else {
                            2
                        },
                        p,
                    ),
                    None => {
                        self.fallback = Some(reason);
                        (*pos, 1, b.full())
                    }
                }
            }
        } else {
            self.fallback = None;
            self.last = 0;
            self.prior = None;
            (0, 0, &[][..])
        };
        let body = if self.sparse {
            match diff_personal(&self.personal, &state) {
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
        out.extend_from_slice(if self.motion {
            b"SM04"
        } else if self.fields {
            b"SM03"
        } else if self.sparse {
            b"SM02"
        } else {
            b"SM01"
        });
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
#[cfg(test)]
fn diff(old: &str, new: &str) -> Option<Vec<u8>> {
    changes_inner(old, new, false, false)
}

fn diff_personal(old: &str, new: &str) -> Option<Vec<u8>> {
    if old.is_empty() {
        return None;
    }
    changes_inner(old, new, false, true)
}

// SM03 peers: skip bytes, then a tag. 0..126 remove that many
// bytes, 127 escapes to a larger length, 128 copies a baseline range,
// 129..255 add (tag - 192) to a decimal counter. Only canonical
// digits are eligible: fractional parts and padded identifiers stay exact.
fn counter(bytes: &[u8]) -> Option<(usize, i64)> {
    let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    if !(1..=9).contains(&digits) || (digits > 1 && bytes[0] == b'0') {
        return None;
    }
    Some((
        digits,
        std::str::from_utf8(&bytes[..digits]).ok()?.parse().ok()?,
    ))
}
fn increment(a: &[u8], b: &[u8], prefix: usize) -> Option<(usize, usize, i8)> {
    let start = a[..prefix]
        .iter()
        .rposition(|c| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    let (m, x) = counter(&a[start..])?;
    let (n, y) = counter(&b[start..])?;
    let rest = &a[start + m..];
    if !(-63..=63).contains(&(y - x)) || rest.is_empty() || rest != &b[start + n..] || x == y {
        return None;
    }
    Some((start, rest.len(), i8::try_from(y - x).ok()?))
}

fn length(out: &mut Vec<u8>, n: usize) {
    if n < 255 {
        out.push(n as u8)
    } else {
        out.push(255);
        out.extend_from_slice(&(n as u32).to_le_bytes());
    }
}

// Long insertions (a new swing, path or player) share chunks with
// existing actors. Build a small, bounded copy dictionary only on demand.
// Hash collisions only cost a match. Every byte is compared before copying.
fn slot(bytes: &[u8]) -> usize {
    let window = u64::from_le_bytes(bytes[..8].try_into().unwrap());
    (window.wrapping_mul(0x9e3779b97f4a7c15) >> 52) as usize
}
struct Dictionary<'a> {
    old: &'a [u8],
    index: Vec<u16>,
}
impl<'a> Dictionary<'a> {
    fn new(old: &'a [u8]) -> Self {
        let mut index = vec![0; 4096];
        for (i, w) in old[..old.len().min(16384)].windows(8).enumerate() {
            index[slot(w)] = i as u16;
        }
        Self { old, index }
    }
    fn emit(&self, out: &mut Vec<u8>, mut skip: usize, mut remove: usize, mut bytes: &[u8]) {
        let mut i = 0;
        while i + 16 <= bytes.len() {
            let at = self.index[slot(&bytes[i..])] as usize;
            let size = bytes[i..]
                .iter()
                .zip(&self.old[at..])
                .take_while(|(a, b)| a == b)
                .count();
            if size < 16 {
                i += 1;
                continue;
            }
            if i != 0 {
                literal(out, skip, remove, &bytes[..i], true);
                skip = 0;
                remove = 0;
            }
            length(out, skip);
            out.push(128);
            length(out, remove);
            length(out, size);
            out.extend_from_slice(&(at as u16).to_le_bytes());
            bytes = &bytes[i + size..];
            skip = 0;
            remove = 0;
            i = 0;
        }
        if !bytes.is_empty() {
            literal(out, skip, remove, bytes, true)
        }
    }
}
fn literal(out: &mut Vec<u8>, skip: usize, remove: usize, bytes: &[u8], fields: bool) {
    length(out, skip);
    if fields && remove >= 127 {
        out.push(127);
    }
    length(out, remove);
    length(out, bytes.len());
    out.extend_from_slice(bytes);
}

fn changes(old: &str, new: &str, fields: bool) -> Option<Vec<u8>> {
    changes_inner(old, new, fields, fields)
}

fn changes_inner(old: &str, new: &str, fields: bool, allow_tail: bool) -> Option<Vec<u8>> {
    if old.len() > MAX_FRAME || new.len() > MAX_FRAME {
        return None;
    }
    if old == new {
        return Some(vec![]);
    }
    let mut out = Vec::new();
    let mut prior = old.as_bytes().split_inclusive(|&b| b == b',');
    let mut current = new.as_bytes().split_inclusive(|&b| b == b',');
    let (mut left, mut right) = (old.as_bytes(), new.as_bytes());
    let mut dict = None;
    let mut skip = 0;
    while let Some(mut part) = current.next() {
        let Some(mut before) = prior.next() else {
            if !allow_tail {
                return None;
            }
            break;
        };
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
        if let Some((start, tail, delta)) =
            fields.then(|| increment(before, part, prefix)).flatten()
        {
            length(&mut out, skip + start);
            out.push((delta as i16 + 192) as u8);
            skip = tail;
        } else {
            let remove = before.len() - prefix - suffix;
            if fields && insert.len() >= 96 {
                dict.get_or_insert_with(|| Dictionary::new(old.as_bytes()))
                    .emit(&mut out, skip + prefix, remove, insert);
            } else {
                literal(&mut out, skip + prefix, remove, insert, fields);
            }
            skip = suffix;
        }
        if out.len() > MAX_FRAME {
            return None;
        }
    }
    if !left.is_empty() || !right.is_empty() {
        if !allow_tail {
            return None;
        }
        if fields && right.len() >= 96 {
            dict.get_or_insert_with(|| Dictionary::new(old.as_bytes()))
                .emit(&mut out, skip, left.len(), right);
        } else {
            literal(&mut out, skip, left.len(), right, fields);
        }
    }
    (out.len() <= MAX_FRAME).then_some(out)
}

fn relative(old: &str, patch: &[u8]) -> Option<String> {
    apply_changes(old, patch, false)
}
fn apply_changes(old: &str, mut patch: &[u8], fields: bool) -> Option<String> {
    let mut remaining = old.as_bytes();
    let mut out = Vec::with_capacity(old.len());
    while !patch.is_empty() {
        fn number(input: &mut &[u8]) -> Option<usize> {
            let mut patch = *input;
            let (&n, rest) = patch.split_first()?;
            patch = rest;
            if n < 255 {
                *input = patch;
                return Some(n as usize);
            }
            let n = word(patch, 0)?;
            patch = patch.get(4..)?;
            *input = patch;
            Some(n as usize)
        }
        let skip = number(&mut patch)?;
        let (keep, rest) = remaining.split_at_checked(skip)?;
        let mut small = None;
        if fields {
            let (&tag, next) = patch.split_first()?;
            patch = next;
            if tag == 128 {
                let remove = number(&mut patch)?;
                let size = number(&mut patch)?;
                let (offset, next) = patch.split_at_checked(2)?;
                patch = next;
                let at = u16::from_le_bytes(offset.try_into().ok()?) as usize;
                remaining = rest.get(remove..)?;
                let bytes = old.as_bytes().get(at..)?.get(..size)?;
                if out.len() + keep.len() + size > MAX_FRAME {
                    return None;
                }
                out.extend_from_slice(keep);
                out.extend_from_slice(bytes);
                continue;
            }
            if tag > 128 {
                let (count, old) = counter(rest)?;
                let value = old + i64::from(tag) - 192;
                if value < 0 {
                    return None;
                }
                remaining = &rest[count..];
                out.extend_from_slice(keep);
                out.extend_from_slice(value.to_string().as_bytes());
                if out.len() > MAX_FRAME {
                    return None;
                }
                continue;
            }
            if tag < 127 {
                small = Some(tag as usize);
            }
        }
        let remove = match small {
            Some(n) => n,
            None => number(&mut patch)?,
        };
        let size = number(&mut patch)?;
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
    motion: Option<Motion>,
    personal: String,
    peers: String,
    tick: u64,
    ack: u32,
}
impl Decoder {
    pub fn ack(&self) -> u32 {
        self.ack
    }
    pub fn decode(&mut self, packet: &[u8], epoch: u32) -> Option<(u64, String)> {
        let motion = packet.starts_with(b"SM04");
        let fields = motion || packet.starts_with(b"SM03");
        let sparse = fields || packet.starts_with(b"SM02");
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
        let ack = word(packet, 16)?;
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
        let mut projected = None;
        let changed = match packet[28] {
            mode @ (5 | 6) if motion => {
                let data = inflate()?;
                let next = if mode == 5 {
                    Motion::read_full(&data)?
                } else {
                    self.motion.as_ref()?.apply(&data)?
                };
                let raw = next.restore()?;
                projected = Some(next);
                Some(raw)
            }
            0 if tail.is_empty() => Some(String::new()),
            1 => Some(String::from_utf8(inflate()?).ok()?),
            4 if fields && !self.peers.is_empty() && tail.is_empty() => None,
            4 if fields && !self.peers.is_empty() => {
                Some(apply_changes(&self.peers, &inflate()?, true)?)
            }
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
        self.motion = projected;
        self.tick = tick;
        self.ack = ack;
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
        for mut encoder in [
            Encoder::default(),
            Encoder::sparse(),
            Encoder::fields(),
            Encoder::motion(),
        ] {
            check(&mut encoder);
        }
    }
    #[test]
    fn fields_restore_decimal_boundaries_dictionary_and_membership() {
        for (a, b) in [
            (0, 63),
            (99, 100),
            (100, 36),
            (100, 37),
            (100, 164),
            (10, 9),
            (77, 0),
        ] {
            let before = format!(r#"["甲,乙",{{"tick":{a},"x":0.000123,"t":"0004"}}]"#);
            let after = format!(r#"["丙,乙",{{"tick":{b},"x":0.001234,"t":"004"}}]"#);
            let patch = changes(&before, &after, true).unwrap();
            assert_eq!(apply_changes(&before, &patch, true).unwrap(), after);
        }
        let actor = serde_json::json!(["甲,乙",{"path": (0..120).collect::<Vec<_>>()}]).to_string();
        let one = format!("[{actor}]");
        let two = format!("[{actor},{actor}]");
        for (a, b) in [(&one, &two), (&two, &one)] {
            let patch = changes(a, b, true).unwrap();
            assert!(patch.len() < 100);
            assert_eq!(apply_changes(a, &patch, true).as_ref(), Some(b));
        }
        for bad in [
            &[0, 128, 0, 1, 0][..],
            &[0, 128, 0, 9, 255, 255],
            &[0, 129],
            &[0, 127],
            &[0, 255, 0, 1],
        ] {
            assert!(apply_changes("1", bad, true).is_none());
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
    #[test]
    fn personal_diff_handles_trailing_combat_array_changes() {
        let base = format!(
            r#"[{{"bag":"{}"}},{{"life":100}},[{{"id":1,"hp":20}}]]"#,
            "item".repeat(120)
        );
        let more = format!(
            r#"[{{"bag":"{}"}},{{"life":92}},[{{"id":1,"hp":10}},{{"id":2,"hp":20}}]]"#,
            "item".repeat(120)
        );
        for (old, new) in [(&base, &more), (&more, &base)] {
            let patch = diff_personal(old, new).unwrap();
            assert!(
                patch.len() < old.len() / 4,
                "patch too large: {}",
                patch.len()
            );
            assert_eq!(relative(old, &patch).as_ref(), Some(new));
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
            let expected_ack = tick as u32 * 3;
            let frame = Update {
                durable: String::new(),
                actor: 1,
                epoch: 7,
                tick,
                ack: expected_ack,
                saved: Save {
                    school: "Swordsman".into(),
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
                if !encoder.motion && (tick == 2 || tick == 5) {
                    if encoder.fields {
                        4
                    } else if encoder.sparse {
                        3
                    } else {
                        2
                    }
                } else {
                    1
                }
            );
            let prev_ack = decoder.ack();
            if encoder.sparse && tick == 2 {
                let mut corrupt = packet.clone();
                corrupt[29] = 2; // Raw relative bytes are not DEFLATE.
                assert!(decoder.decode(&corrupt, 7).is_none());
                assert_eq!(decoder.ack(), prev_ack);
                let mut corrupt = packet.clone();
                corrupt[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
                assert!(decoder.decode(&corrupt, 7).is_none());
                assert_eq!(decoder.ack(), prev_ack);
            }
            assert!(decoder.decode(&packet, 8).is_none());
            assert!(decoder.decode(&packet[..28], 7).is_none());
            assert_eq!(decoder.ack(), prev_ack);
            assert_eq!(
                decoder.decode(&packet, 7),
                Some((tick, format!(r#"["我",{raw},{tick}]"#)))
            );
            assert_eq!(decoder.ack(), expected_ack);
            assert!(decoder.decode(&packet, 7).is_none());
            assert_eq!(decoder.ack(), expected_ack);
        }
        // A forced frame between cadence steps repeats the held block.
        let block = prev.unwrap();
        let data = r#"["我","x",6]"#.to_string();
        let frame = Update {
            durable: String::new(),
            actor: 1,
            epoch: 7,
            tick: 6,
            ack: 19,
            saved: Save {
                school: "Swordsman".into(),
                profile: String::new(),
                level: 1,
                xp: 0,
                gold: 0,
            },
            block: Some((data.find("\"x\"").unwrap(), 3, block.clone())),
            data,
        };
        let packet = encoder.encode(&frame);
        if !encoder.motion {
            assert!(packet.len() < 64, "{}", packet.len());
        }
        let raw = &block.raw;
        assert_eq!(
            decoder.decode(&packet, 7),
            Some((6, format!(r#"["我",{raw},6]"#)))
        );
        assert_eq!(decoder.ack(), 19);
        assert!(apply("甲", &[1; 12]).is_none());
    }
}
