//! 共用有界帧。长度不含头，数值用大端序。玩家与管理服务各自限定接收类型。
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, Read, Write};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub mod tls;
pub const VERSION: u16 = 1;
pub const HEADER: usize = 16;
pub const ACCOUNT: u16 = 1;
pub const GAME: u16 = 2;
pub const SNAPSHOT: u16 = 3;
pub const RESULT: u16 = 4;
pub const EVENT: u16 = 5;
pub const ADMIN: u16 = 100;
pub const HEALTH: u16 = 101;
pub const MAX_ADMIN: usize = 64 * 1024;

#[derive(Debug, PartialEq)]
pub struct Frame {
    pub kind: u16,
    pub id: u64,
    pub body: Vec<u8>,
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "协议帧无效或版本不兼容")
}

// Postcard 不提供 deserialize_any。逐项读写带类型的值，深度、节点数和分配均受限。
// 旧模拟快照由独立类型承载，不经过此转换。
#[derive(Serialize, Deserialize)]
enum Part<'a> {
    Null,
    Bool(bool),
    Uint(u64),
    Int(i64),
    Real(f64),
    Text(&'a str),
    Array(u32),
    Object(u32),
}
fn append(out: &mut Vec<u8>, part: Part<'_>) -> io::Result<()> {
    *out = postcard::to_extend(&part, std::mem::take(out)).map_err(|_| invalid())?;
    Ok(())
}
fn encode(out: &mut Vec<u8>, value: &Value, depth: u8) -> io::Result<()> {
    if depth > 32 {
        return Err(invalid());
    }
    match value {
        Value::Null => append(out, Part::Null),
        Value::Bool(v) => append(out, Part::Bool(*v)),
        Value::Number(v) => append(
            out,
            if let Some(n) = v.as_u64() {
                Part::Uint(n)
            } else if let Some(n) = v.as_i64() {
                Part::Int(n)
            } else {
                Part::Real(v.as_f64().ok_or_else(invalid)?)
            },
        ),
        Value::String(v) => append(out, Part::Text(v)),
        Value::Array(v) => {
            append(out, Part::Array(v.len() as u32))?;
            for item in v {
                encode(out, item, depth + 1)?
            }
            Ok(())
        }
        Value::Object(v) => {
            append(out, Part::Object(v.len() as u32))?;
            for (k, item) in v {
                append(out, Part::Text(k))?;
                encode(out, item, depth + 1)?
            }
            Ok(())
        }
    }
}
fn part<'a>(bytes: &mut &'a [u8]) -> io::Result<Part<'a>> {
    let (v, rest) = postcard::take_from_bytes(bytes).map_err(|_| invalid())?;
    *bytes = rest;
    Ok(v)
}
fn decode(bytes: &mut &[u8], depth: u8, remaining: &mut usize) -> io::Result<Value> {
    if depth > 32 || *remaining == 0 {
        return Err(invalid());
    }
    *remaining -= 1;
    Ok(match part(bytes)? {
        Part::Null => Value::Null,
        Part::Bool(b) => b.into(),
        Part::Int(n) => n.into(),
        Part::Uint(n) => n.into(),
        Part::Real(n) if n.is_finite() => n.into(),
        Part::Real(_) => return Err(invalid()),
        Part::Text(s) => s.into(),
        Part::Array(n) => {
            let mut a = Vec::new();
            for _ in 0..n {
                a.push(decode(bytes, depth + 1, remaining)?)
            }
            Value::Array(a)
        }
        Part::Object(n) => {
            let mut a = serde_json::Map::new();
            for _ in 0..n {
                let Part::Text(k) = part(bytes)? else {
                    return Err(invalid());
                };
                if a.insert(k.into(), decode(bytes, depth + 1, remaining)?)
                    .is_some()
                {
                    return Err(invalid());
                }
            }
            Value::Object(a)
        }
    })
}

impl Frame {
    pub fn new(kind: u16, id: u64, value: &impl Serialize) -> io::Result<Self> {
        let mut body = Vec::new();
        encode(&mut body, &serde_json::to_value(value)?, 0)?;
        if body.len() > protocol::MAX_FRAME {
            return Err(invalid());
        }
        Ok(Self { kind, id, body })
    }
    pub fn value(&self) -> io::Result<Value> {
        let mut rest = &self.body[..];
        let v = decode(&mut rest, 0, &mut 100_000)?;
        if !rest.is_empty() {
            return Err(invalid());
        }
        Ok(v)
    }
    pub fn parse<T: serde::de::DeserializeOwned>(&self) -> io::Result<T> {
        Ok(serde_json::from_value(self.value()?)?)
    }
    pub fn bytes(&self) -> io::Result<Vec<u8>> {
        if self.body.is_empty() || self.body.len() > protocol::MAX_FRAME {
            return Err(invalid());
        }
        let mut v = Vec::with_capacity(HEADER + self.body.len());
        v.extend((self.body.len() as u32).to_be_bytes());
        v.extend(VERSION.to_be_bytes());
        v.extend(self.kind.to_be_bytes());
        v.extend(self.id.to_be_bytes());
        v.extend(&self.body);
        Ok(v)
    }
    pub fn write(&self, mut stream: impl Write) -> io::Result<()> {
        stream.write_all(&self.bytes()?)?;
        stream.flush()
    }
    pub async fn send(&self, mut stream: impl AsyncWrite + Unpin) -> io::Result<()> {
        stream.write_all(&self.bytes()?).await?;
        stream.flush().await
    }
    fn header(buf: &[u8], max: usize) -> io::Result<(usize, u16, u64)> {
        let n = u32::from_be_bytes(buf[..4].try_into().unwrap()) as usize;
        if n == 0 || n > max.min(protocol::MAX_FRAME) || buf[4..6] != VERSION.to_be_bytes() {
            return Err(invalid());
        }
        Ok((
            n,
            u16::from_be_bytes(buf[6..8].try_into().unwrap()),
            u64::from_be_bytes(buf[8..16].try_into().unwrap()),
        ))
    }
    pub async fn read(mut stream: impl AsyncRead + Unpin, max: usize) -> io::Result<Self> {
        let mut buf = [0; HEADER];
        stream.read_exact(&mut buf).await?;
        let (len, kind, id) = Self::header(&buf, max)?;
        let mut body = vec![0; len];
        stream.read_exact(&mut body).await?;
        Ok(Self { kind, id, body })
    }
}
/// 阻塞客户端读取超时后保留拆包进度。一次读取不超过一帧。
#[derive(Default)]
pub struct Reader {
    buf: Vec<u8>,
}
impl Reader {
    pub fn read(&mut self, mut stream: impl Read) -> io::Result<Frame> {
        let mut chunk = [0; 16384];
        loop {
            let needed = if self.buf.len() < HEADER {
                HEADER - self.buf.len()
            } else {
                let (n, kind, id) = Frame::header(&self.buf, protocol::MAX_FRAME)?;
                if self.buf.len() == HEADER + n {
                    let body = self.buf[HEADER..].to_vec();
                    self.buf.clear();
                    return Ok(Frame { kind, id, body });
                }
                HEADER + n - self.buf.len()
            };
            let n = stream.read(&mut chunk[..needed.min(16384)])?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }
}
#[cfg(test)]
mod tests;
