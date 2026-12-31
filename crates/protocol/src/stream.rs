//! Ordered, per-connection binary frames. Personal state uses the last
//! delivered snapshot. A cell shares one compressed set of peer changes.
//! A skipped watch update or cell transfer always gets a complete peer block.
mod motion;
use crate::{
    MAX_FRAME,
    world::{Update, personal_delta, restore_into},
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
    repeated: OnceLock<Vec<u8>>,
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
            repeated: OnceLock::new(),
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
            // 20 Hz personal snapshots can reuse the same 10 Hz crowd block.
            // Keep its no-op SM04 delta out of the shared rebase mutex and LRU.
            if same
                && self.motion
                && let Some(current) = b.projection()
            {
                self.fallback = None;
                (
                    *pos,
                    6,
                    b.repeated
                        .get_or_init(|| compress_to_vec(&current.repeat(), 4))
                        .as_slice(),
                )
            } else if self.motion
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
        let mut out = Vec::with_capacity(30 + (state.len() / 4).max(160) + peers.len());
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
        out.extend_from_slice(&[0; 4]);
        out.push(mode);
        if self.sparse {
            match diff_personal(&self.personal, &state) {
                Some(bytes) if bytes.len() <= 128 => {
                    out.push(1);
                    out.extend_from_slice(&bytes);
                }
                Some(bytes) if bytes.len() < state.len() / 2 => {
                    out.push(2);
                    let packed = compress_to_vec(&bytes, 1);
                    out.extend_from_slice(&packed);
                }
                _ => out.extend_from_slice(personal_delta(&self.personal, &state).as_bytes()),
            }
        } else {
            out.extend_from_slice(personal_delta(&self.personal, &state).as_bytes());
        }
        let body_len = (out.len() - 29) as u32;
        out[24..28].copy_from_slice(&body_len.to_le_bytes());
        self.personal.clear();
        self.personal.push_str(&state);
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
fn actor_header(span: &[u8]) -> Option<(usize, u64)> {
    let (lead, rest) = if let Some(r) = span.strip_prefix(b"[[") {
        (1, r)
    } else {
        (0, span.strip_prefix(b"[")?)
    };
    let digits = rest.strip_suffix(b",")?;
    if !(1..=19).contains(&digits.len())
        || (digits.len() > 1 && digits[0] == b'0')
        || !digits.iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let id = std::str::from_utf8(digits).ok()?.parse::<u64>().ok()?;
    Some((lead, id))
}
struct Dictionary<'a> {
    old: &'a [u8],
    index: Vec<u16>,
}
impl<'a> Dictionary<'a> {
    fn new(old: &'a [u8]) -> Self {
        let mut index = vec![0; 4096];
        let limit = old.len().min(usize::from(u16::MAX) + 7);
        let step = if limit > 16384 { 2 } else { 1 };
        let mut i = 0;
        while i + 8 <= limit && i <= usize::from(u16::MAX) {
            index[slot(&old[i..i + 8])] = i as u16;
            i += step;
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

// 野外同一支箭或怪物的多个数字常在同一帧变化。把相邻改动合成一条已有的
// 字面量指令，减少逐字段变长整数解析。直接引用新帧的字节范围，不复制中间片段。
struct PersonalEdit {
    skip: usize,
    remove: usize,
    start: usize,
    end: usize,
}
impl PersonalEdit {
    fn emit(self, out: &mut Vec<u8>, new: &[u8]) {
        literal(
            out,
            self.skip,
            self.remove,
            &new[self.start..self.end],
            false,
        );
    }
}

fn changes_inner(old: &str, new: &str, fields: bool, allow_tail: bool) -> Option<Vec<u8>> {
    if old.len() > MAX_FRAME || new.len() > MAX_FRAME {
        return None;
    }
    if old == new {
        return Some(vec![]);
    }
    let mut out = Vec::new();
    // Profiles and inventories usually form a long unchanged prefix. Compare
    // whole chunks, then resume on a comma so field alignment is unchanged.
    let equal = old
        .as_bytes()
        .as_chunks::<64>()
        .0
        .iter()
        .zip(new.as_bytes().as_chunks::<64>().0)
        .take_while(|(a, b)| a == b)
        .count()
        * 64;
    let mut skip = old.as_bytes()[..equal]
        .iter()
        .rposition(|&b| b == b',')
        .map_or(0, |i| i + 1);
    let (mut left, mut right) = (&old.as_bytes()[skip..], &new.as_bytes()[skip..]);
    let mut prior = left.split_inclusive(|&b| b == b',');
    let mut current = right.split_inclusive(|&b| b == b',');
    let mut dict = None;
    let mut pending: Option<PersonalEdit> = None;
    while let Some(mut part) = current.next() {
        let Some(mut before) = prior.next() else {
            if !allow_tail {
                return None;
            }
            break;
        };
        if before != part {
            if fields
                && let (Some((lead, id_old)), Some((lead_new, id_new))) =
                    (actor_header(before), actor_header(part))
                && lead == lead_new
                && id_old != id_new
            {
                if id_old < id_new
                    && let Some(ahead) = prior
                        .clone()
                        .take(2048)
                        .position(|span| actor_header(span) == Some((0, id_new)))
                {
                    skip += lead;
                    left = &left[lead..];
                    right = &right[lead..];
                    before = &before[lead..];
                    part = &part[lead..];
                    let removed_len =
                        before.len() + prior.by_ref().take(ahead).map(<[u8]>::len).sum::<usize>();
                    left = &left[removed_len..];
                    before = prior.next().unwrap();
                    literal(&mut out, skip, removed_len, b"", true);
                    skip = 0;
                    if out.len() > MAX_FRAME {
                        return None;
                    }
                } else if id_new < id_old
                    && let Some(ahead) = current
                        .clone()
                        .take(2048)
                        .position(|span| actor_header(span) == Some((0, id_old)))
                {
                    skip += lead;
                    left = &left[lead..];
                    right = &right[lead..];
                    before = &before[lead..];
                    part = &part[lead..];
                    let inserted_len =
                        part.len() + current.by_ref().take(ahead).map(<[u8]>::len).sum::<usize>();
                    let ins = &right[..inserted_len];
                    right = &right[inserted_len..];
                    part = current.next().unwrap();
                    if ins.len() >= 96 {
                        dict.get_or_insert_with(|| Dictionary::new(old.as_bytes()))
                            .emit(&mut out, skip, 0, ins);
                    } else {
                        literal(&mut out, skip, 0, ins, true);
                    }
                    skip = 0;
                    if out.len() > MAX_FRAME {
                        return None;
                    }
                }
            }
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
            if !fields && allow_tail {
                let gap = skip + prefix;
                let end = new.len() - right.len() - suffix;
                if gap <= 8
                    && let Some(edit) = &mut pending
                {
                    edit.remove += gap + remove;
                    edit.end = end;
                } else {
                    let next = PersonalEdit {
                        skip: gap,
                        remove,
                        start: end - insert.len(),
                        end,
                    };
                    if let Some(edit) = pending.replace(next) {
                        edit.emit(&mut out, new.as_bytes());
                    }
                }
            } else if fields && insert.len() >= 96 {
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
    if let Some(edit) = pending {
        edit.emit(&mut out, new.as_bytes());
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

fn relative_into(old: &str, patch: &[u8], out: &mut String) -> Option<()> {
    apply_changes_into(old, patch, false, out)
}
#[cfg(test)]
fn relative(old: &str, patch: &[u8]) -> Option<String> {
    apply_changes(old, patch, false)
}
fn apply_changes_into(
    old: &str,
    mut patch: &[u8],
    fields: bool,
    target: &mut String,
) -> Option<()> {
    let mut out = std::mem::take(target).into_bytes();
    out.clear();
    out.reserve(old.len());
    let mut remaining = old.as_bytes();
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
    *target = String::from_utf8(out).ok()?;
    Some(())
}
fn apply_changes(old: &str, patch: &[u8], fields: bool) -> Option<String> {
    let mut out = String::new();
    apply_changes_into(old, patch, fields, &mut out)?;
    Some(out)
}
fn word(bytes: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?))
}
fn apply_into(old: &str, mut patch: &[u8], out: &mut String) -> Option<()> {
    out.clear();
    out.reserve(old.len());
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
    (out.len() <= MAX_FRAME).then_some(())
}
#[cfg(test)]
fn apply(old: &str, patch: &[u8]) -> Option<String> {
    let mut out = String::new();
    apply_into(old, patch, &mut out)?;
    Some(out)
}
/// 还原 SM02～SM04 的个人增量。压测时共享人群只需由同格的一名观察者完成
/// 整帧解码，其余连接仍逐帧检查个人基线。实际游戏连接应使用完整 Decoder。
pub fn restore_personal_into(previous: &str, body: &[u8], out: &mut String) -> Option<()> {
    if previous.len() > MAX_FRAME || body.len() > MAX_FRAME {
        return None;
    }
    match body {
        [1, bytes @ ..] if !previous.is_empty() => relative_into(previous, bytes, out),
        [2, bytes @ ..] if !previous.is_empty() => relative_into(
            previous,
            &decompress_to_vec_with_limit(bytes, MAX_FRAME).ok()?,
            out,
        ),
        [1 | 2, ..] => None,
        _ => restore_into(previous, std::str::from_utf8(body).ok()?, out),
    }
}
#[derive(Default)]
pub struct Decoder {
    motion: Option<Motion>,
    personal: String,
    peers: String,
    personal_scratch: String,
    peers_scratch: String,
    tick: u64,
    ack: u32,
    peers_rev: u64,
    last_at: usize,
    last_mode: u8,
}
impl Decoder {
    pub fn ack(&self) -> u32 {
        self.ack
    }
    pub fn peers_revision(&self) -> u64 {
        self.peers_rev
    }
    pub fn assemble(&self, omit_peers: bool) -> Option<String> {
        if self.last_mode == 0 {
            return Some(self.personal.clone());
        }
        if self.personal.get(self.last_at..self.last_at + 2) != Some("[]") || self.peers.is_empty()
        {
            return None;
        }
        if omit_peers {
            let mut out = String::with_capacity(self.personal.len() + 2);
            out.push_str(&self.personal[..self.last_at]);
            out.push_str("null");
            out.push_str(&self.personal[self.last_at + 2..]);
            return Some(out);
        }
        if self.personal.len() + self.peers.len() - 2 > MAX_FRAME {
            return None;
        }
        let mut out = String::with_capacity(self.personal.len() + self.peers.len() - 2);
        out.push_str(&self.personal[..self.last_at]);
        out.push_str(&self.peers);
        out.push_str(&self.personal[self.last_at + 2..]);
        Some(out)
    }
    pub fn decode_step(&mut self, packet: &[u8], epoch: u32) -> Option<u64> {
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
        if sparse {
            restore_personal_into(&self.personal, body, &mut self.personal_scratch)?;
        } else {
            if matches!(body, [1 | 2, ..]) {
                return None;
            }
            restore_into(
                &self.personal,
                std::str::from_utf8(body).ok()?,
                &mut self.personal_scratch,
            )?;
        };

        let tail = &packet[end..];
        let inflate = || decompress_to_vec_with_limit(tail, MAX_FRAME).ok();
        // Borrow unchanged peers. Commit both baselines only after all
        // boundaries and decompressed sizes have been validated.
        let mut projected = None;
        let mut repeat = false;
        let wrote_peers = match packet[28] {
            mode @ (5 | 6) if motion => {
                let data = inflate()?;
                if mode == 6 && self.motion.as_ref()?.is_repeat(&data) {
                    repeat = true;
                    false
                } else {
                    let next = if mode == 5 {
                        Motion::read_full(&data)?
                    } else {
                        self.motion.as_ref()?.apply(&data)?
                    };
                    next.restore_into(&mut self.peers_scratch)?;
                    projected = Some(next);
                    true
                }
            }
            0 if tail.is_empty() => {
                self.peers_scratch.clear();
                true
            }
            1 => {
                self.peers_scratch = String::from_utf8(inflate()?).ok()?;
                true
            }
            4 if fields && !self.peers.is_empty() && tail.is_empty() => false,
            4 if fields && !self.peers.is_empty() => {
                apply_changes_into(&self.peers, &inflate()?, true, &mut self.peers_scratch)?;
                true
            }
            3 if sparse && !self.peers.is_empty() && tail.is_empty() => false,
            3 if sparse && !self.peers.is_empty() => {
                relative_into(&self.peers, &inflate()?, &mut self.peers_scratch)?;
                true
            }
            2 if !self.peers.is_empty() && tail.is_empty() => false,
            2 if !self.peers.is_empty() => {
                apply_into(&self.peers, &inflate()?, &mut self.peers_scratch)?;
                true
            }
            _ => return None,
        };
        let peers = if wrote_peers {
            &self.peers_scratch
        } else {
            &self.peers
        };
        if packet[28] != 0
            && (self.personal_scratch.get(at..at + 2) != Some("[]")
                || peers.is_empty()
                || self.personal_scratch.len() + peers.len() - 2 > MAX_FRAME)
        {
            return None;
        }
        let changed_peers = wrote_peers || packet[28] == 0;
        if wrote_peers {
            std::mem::swap(&mut self.peers, &mut self.peers_scratch);
        }
        if !repeat {
            self.motion = projected;
        }
        if changed_peers {
            self.peers_rev = self.peers_rev.wrapping_add(1).max(1);
        }
        self.tick = tick;
        self.ack = ack;
        self.last_at = at;
        self.last_mode = packet[28];
        std::mem::swap(&mut self.personal, &mut self.personal_scratch);
        Some(tick)
    }
    pub fn decode(&mut self, packet: &[u8], epoch: u32) -> Option<(u64, String)> {
        let tick = self.decode_step(packet, epoch)?;
        Some((tick, self.assemble(false)?))
    }
}

#[cfg(test)]
mod tests;
