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
fn spelling(i: usize, value: u32) -> Option<String> {
    if integer(i) {
        return Some(value.to_string());
    }
    let n = f32::from_bits(value);
    if !n.is_finite() {
        return None;
    }
    serde_json::to_string(&n).ok()
}
impl Motion {
    pub(super) fn project(mut raw: &str) -> Option<Self> {
        if raw.len() > MAX_FRAME - 16384 || raw.contains('\x01') {
            return None;
        }
        let mut text = String::with_capacity(raw.len());
        let mut rows = Vec::new();
        while raw.contains(KEYS[0]) {
            if rows.len() >= LIMIT {
                return None;
            }
            let mut row = [0; WIDTH];
            for (i, key) in KEYS.iter().enumerate() {
                if i == 9
                    && raw.starts_with("],\"combat\":")
                    && raw.split_once("\"swing\":")?.1.starts_with("null")
                {
                    row[i] = u32::MAX;
                    continue;
                }
                if i == 10 && row[9] == u32::MAX {
                    row[i] = u32::MAX;
                    continue;
                }
                let at = raw.find(key)? + key.len();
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
                if spelling(i, row[i])? != token {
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
    pub(super) fn restore(&self) -> Option<String> {
        let mut pieces = self.text.split('\x01');
        let mut raw = String::from(pieces.next()?);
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
                raw.push_str(&spelling(i, value)?);
                raw.push_str(pieces.next()?);
                if raw.len() > MAX_FRAME - 16384 {
                    return None;
                }
            }
        }
        pieces.next().is_none().then_some(raw)
    }
    fn value(&self, r: usize, c: usize) -> u32 {
        self.rows.get(r).map_or(0, |row| row[c])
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
mod tests {
    use super::*;
    #[test]
    fn exact_motion_with_new_actor_and_swing() {
        let idle = r#"["甲,乙",{"center":[-0.0,0.1,1.0],"previous":[1.0,2.0,3.0],"velocity":[-7.38138e-7,0.0,5.0],"combat":{"swing":null,"cooldown":[11,0],"tick":91,"chain_time":9,"ttl":2},"stride":0.25,"support_y":0.0030001402}]"#;
        let active = idle
            .replace("null", r#"{"t":1,"frame":0}"#)
            .replace("0.25", "0.125");
        let one = format!("[{idle}]");
        let two = format!("[{active},{idle}]");
        use super::super::{Block, Decoder, Encoder};
        use crate::world::{Save, Update};
        let (mut encoder, mut decoder) = (Encoder::motion(), Decoder::default());
        let moved = one.replace("0.25", "0.125");
        let mut previous = None;
        // Tick 4 skipped tick 3: rebased on tick 2's state, not a full block.
        // Tick 6 is another cell (no prior block) with different membership.
        for (tick, raw, mode, cell) in [
            (1, &one, 5, false),
            (2, &moved, 6, false),
            (3, &one, 0, false),
            (4, &moved, 6, false),
            (5, &one, 6, false),
            (6, &two, 6, true),
        ] {
            if cell {
                previous = None;
            }
            let block = std::sync::Arc::new(Block::new(raw.clone(), previous.as_deref()));
            previous = Some(block.clone());
            if mode == 0 {
                continue;
            }
            let packet = encoder.encode(&Update {
                actor: 1,
                epoch: 9,
                tick,
                ack: 0,
                data: format!("[[],{tick}]"),
                saved: Save {
                    school: "Swordsman".into(),
                    profile: String::new(),
                    gold: 0,
                    xp: 0,
                    level: 1,
                },
                durable: String::new(),
                block: Some((1, 2, block)),
            });
            assert_eq!(packet[28], mode);
            let mut bad = packet.clone();
            bad[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
            assert!(decoder.decode(&bad, 9).is_none());
            assert_eq!(
                decoder.decode(&packet, 9),
                Some((tick, format!("[{raw},{tick}]")))
            );
        }
        for (a, b) in [(&one, &two), (&two, &one)] {
            let base = Motion::project(a).unwrap();
            let full = base.full();
            assert_eq!(
                Motion::read_full(&full).unwrap().restore().as_ref(),
                Some(a)
            );
            assert!(Motion::read_full(&full[..12]).is_none());
            let next = Motion::project(b).unwrap();
            let mut patch = next.patch(&base).unwrap();
            assert_eq!(base.apply(&patch).unwrap().restore().as_ref(), Some(b));
            patch.pop();
            assert!(base.apply(&patch).is_none());
        }
        assert!(Motion::project(&one.replace("0.25", "0.2500")).is_none());
        assert!(Motion::project(&one.replace("甲", "\x01")).is_none());
    }
}
