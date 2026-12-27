// Stable numeric fields of each hero are transposed into columns. This is
// strictly a wire transform: the original spelling of every token must match.
// Unrecognised records use the complete raw block instead.
use super::{MAX_FRAME, apply_changes, changes, word};
const KEYS: [&str; 17] = [
    r#"{"center":["#,
    ",",
    ",",
    r#"],"previous":["#,
    ",",
    ",",
    r#"],"velocity":["#,
    ",",
    ",",
    r#""t":"#,
    r#""frame":"#,
    r#""cooldown":["#,
    r#""tick":"#,
    r#""chain_time":"#,
    r#""ttl":"#,
    r#""stride":"#,
    r#""support_y":"#,
];
const WIDTH: usize = KEYS.len();
const LIMIT: usize = 100;
type Row = [u32; WIDTH];
#[derive(Debug, Default)]
pub(super) struct Motion {
    text: String,
    rows: Vec<Row>,
}
fn integer(i: usize) -> bool {
    (9..=14).contains(&i)
}
struct StackBuf {
    bytes: [u8; 32],
    len: usize,
}
impl StackBuf {
    fn new() -> Self {
        Self {
            bytes: [0; 32],
            len: 0,
        }
    }
    fn clear(&mut self) {
        self.len = 0;
    }
    fn write_u32(&mut self, mut value: u32) -> &str {
        if value == 0 {
            self.bytes[0] = b'0';
            self.len = 1;
            return "0";
        }
        let mut i = self.bytes.len();
        while value > 0 {
            i -= 1;
            self.bytes[i] = b'0' + (value % 10) as u8;
            value /= 10;
        }
        let len = self.bytes.len() - i;
        self.bytes.copy_within(i.., 0);
        self.len = len;
        // SAFETY: only ASCII decimal digits were written.
        std::str::from_utf8(&self.bytes[..len]).unwrap()
    }
}
impl std::io::Write for StackBuf {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let rest = &mut self.bytes[self.len..];
        if buf.len() > rest.len() {
            return Err(std::io::Error::from(std::io::ErrorKind::WriteZero));
        }
        rest[..buf.len()].copy_from_slice(buf);
        self.len += buf.len();
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn write_spelling(i: usize, value: u32, buf: &mut StackBuf) -> Option<&str> {
    if integer(i) {
        return Some(buf.write_u32(value));
    }
    buf.clear();
    let n = f32::from_bits(value);
    if !n.is_finite() {
        return None;
    }
    serde_json::to_writer(&mut *buf, &n).ok()?;
    std::str::from_utf8(&buf.bytes[..buf.len]).ok()
}
impl Motion {
    pub(super) fn project(mut raw: &str) -> Option<Self> {
        if raw.len() > MAX_FRAME - 16384 || raw.contains('\x01') {
            return None;
        }
        let mut text = String::with_capacity(raw.len());
        let mut rows = Vec::new();
        let mut scratch = StackBuf::new();
        while let Some(first_at) = raw.find(KEYS[0]) {
            if rows.len() >= LIMIT {
                return None;
            }
            let mut row = [0; WIDTH];
            for (i, key) in KEYS.iter().enumerate() {
                if i == 9 && raw.starts_with("],\"combat\":") {
                    let bound = raw.find(KEYS[0]).unwrap_or(raw.len());
                    if raw[..bound].split_once("\"swing\":")?.1.starts_with("null") {
                        row[i] = u32::MAX;
                        continue;
                    }
                }
                if i == 10 && row[9] == u32::MAX {
                    row[i] = u32::MAX;
                    continue;
                }
                let at = if i == 0 {
                    first_at + key.len()
                } else {
                    raw.find(key)? + key.len()
                };
                text.push_str(&raw[..at]);
                text.push('\x01');
                raw = &raw[at..];
                let size = raw.find([',', ']', '}'])?;
                if size > 24 {
                    return None;
                }
                let token = &raw[..size];
                row[i] = if integer(i) {
                    token.parse().ok()?
                } else {
                    token.parse::<f32>().ok()?.to_bits()
                };
                if (9..=10).contains(&i) && row[i] == u32::MAX {
                    return None;
                }
                if write_spelling(i, row[i], &mut scratch)? != token {
                    return None;
                }
                raw = &raw[size..];
            }
            // Previous position relative to current, in wrapping bit space.
            for c in 3..6 {
                row[c] = row[c].wrapping_sub(row[c - 3]);
            }
            rows.push(row);
        }
        text.push_str(raw);
        (!rows.is_empty()).then_some(Self { text, rows })
    }
    pub(super) fn restore_into(&self, raw: &mut String) -> Option<()> {
        let mut pieces = self.text.split('\x01');
        raw.clear();
        raw.reserve(self.text.len() + self.rows.len() * 112);
        let mut scratch = StackBuf::new();
        raw.push_str(pieces.next()?);
        for row in &self.rows {
            for (i, &value) in row.iter().enumerate() {
                if (9..=10).contains(&i) && value == u32::MAX {
                    continue;
                }
                let value = if (3..6).contains(&i) {
                    value.wrapping_add(row[i - 3])
                } else {
                    value
                };
                raw.push_str(write_spelling(i, value, &mut scratch)?);
                raw.push_str(pieces.next()?);
                if raw.len() > MAX_FRAME - 16384 {
                    return None;
                }
            }
        }
        pieces.next().is_none().then_some(())
    }
    #[cfg(test)]
    pub(super) fn restore(&self) -> Option<String> {
        let mut raw = String::new();
        self.restore_into(&mut raw)?;
        Some(raw)
    }
    fn value(&self, r: usize, c: usize) -> u32 {
        self.rows.get(r).map_or(0, |row| row[c])
    }
    // A zero-length text patch and one zero varint per column and row.
    pub(super) fn repeat(&self) -> Vec<u8> {
        let mut bytes = vec![0; 5 + self.rows.len() * WIDTH];
        bytes[0] = self.rows.len() as u8;
        bytes
    }
    pub(super) fn is_repeat(&self, bytes: &[u8]) -> bool {
        bytes.len() == 5 + self.rows.len() * WIDTH
            && usize::from(bytes[0]) == self.rows.len()
            && bytes[1..].iter().all(|&v| v == 0)
    }
    pub(super) fn patch(&self, old: &Self) -> Option<Vec<u8>> {
        let text = changes(&old.text, &self.text, true)?;
        let mut out = Vec::with_capacity(text.len() + 5 + self.rows.len() * WIDTH);
        out.push(self.rows.len() as u8);
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(&text);
        for c in 0..WIDTH {
            for (r, row) in self.rows.iter().enumerate() {
                let delta = row[c].wrapping_sub(old.value(r, c)) as i32;
                let mut n = ((delta << 1) ^ (delta >> 31)) as u32;
                while n >= 128 {
                    out.push(n as u8 | 128);
                    n >>= 7;
                }
                out.push(n as u8);
            }
        }
        (out.len() <= MAX_FRAME).then_some(out)
    }
    pub(super) fn apply(&self, patch: &[u8]) -> Option<Self> {
        let count = *patch.first()? as usize;
        if !(1..=LIMIT).contains(&count) {
            return None;
        }
        let (diff, mut data) = patch.get(5..)?.split_at_checked(word(patch, 1)? as usize)?;
        let text = apply_changes(&self.text, diff, true)?;
        let mut rows = vec![[0; WIDTH]; count];
        for c in 0..WIDTH {
            for (r, row) in rows.iter_mut().enumerate() {
                let mut n = 0u32;
                for shift in (0..=28).step_by(7) {
                    let (&byte, rest) = data.split_first()?;
                    data = rest;
                    if shift == 28 && byte > 15 {
                        return None;
                    }
                    n |= u32::from(byte & 127) << shift;
                    if byte < 128 {
                        break;
                    }
                }
                let delta = (n >> 1) ^ (0u32.wrapping_sub(n & 1));
                row[c] = self.value(r, c).wrapping_add(delta);
            }
        }
        data.is_empty().then_some(Self { text, rows })
    }
}

impl Motion {
    // The projection leaves headroom for 100 rows of uncompressed u32s.
    pub(super) fn full(&self) -> Vec<u8> {
        let mut out = vec![self.rows.len() as u8];
        for row in &self.rows {
            for n in row {
                out.extend_from_slice(&n.to_le_bytes());
            }
        }
        out.extend_from_slice(self.text.as_bytes());
        out
    }
    pub(super) fn read_full(bytes: &[u8]) -> Option<Self> {
        let (&count, mut data) = bytes.split_first()?;
        if !(1..=LIMIT).contains(&(count as usize)) {
            return None;
        }
        let mut rows = vec![[0; WIDTH]; count as usize];
        for row in &mut rows {
            for n in row {
                *n = word(data, 0)?;
                data = data.get(4..)?;
            }
        }
        Some(Self {
            text: std::str::from_utf8(data).ok()?.to_owned(),
            rows,
        })
    }
}

#[cfg(test)]
mod tests;
