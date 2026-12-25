//! Bound compression independently of socket and simulation workers. Each
//! socket lends its state to one job and awaits it before reading another frame.
use crate::{ErrorCode, Message, Reply, Request, metrics};
use protocol::{stream::Encoder, world::Update};
use std::{sync::Arc, time::Instant};
use tokio::sync::{mpsc, oneshot};

pub enum Codec {
    Plain,
    Compact,
    Delta(String),
    Binary(Encoder),
}
impl Codec {
    pub fn new(mode: Request) -> Self {
        match mode {
            Request::EnterStream => Self::Binary(Encoder::default()),
            Request::EnterMotion => Self::Binary(Encoder::motion()),
            Request::EnterFields => Self::Binary(Encoder::fields()),
            Request::EnterSparse => Self::Binary(Encoder::sparse()),
            Request::EnterDelta => Self::Delta(String::new()),
            Request::EnterCompact => Self::Compact,
            _ => Self::Plain,
        }
    }
    fn frame(&mut self, f: &Update) -> Result<Message, ErrorCode> {
        if let Self::Binary(encoder) = self {
            let bytes = encoder.encode(f);
            if let Some(reason) = encoder.fallback() {
                metrics::fallback(reason);
            }
            if bytes.len() > protocol::MAX_FRAME {
                return Err(ErrorCode::Unavailable);
            }
            return Ok(Message::Binary(bytes.into()));
        }
        let raw = f.legacy();
        let data = match self {
            Self::Delta(previous) => {
                let patch = protocol::world::delta(previous, &raw);
                *previous = raw;
                patch
            }
            Self::Compact => protocol::world::compact(&raw),
            _ => raw,
        };
        let reply = Reply::Frame {
            epoch: f.epoch,
            tick: f.tick,
            ack: f.ack,
            data,
        };
        serde_json::to_string(&reply)
            .map(|s| Message::Text(s.into()))
            .map_err(|_| ErrorCode::Unavailable)
    }
}
struct Job {
    queued: Instant,
    codec: Codec,
    frame: Arc<Update>,
    tx: oneshot::Sender<Result<(Codec, Message), ErrorCode>>,
}
pub struct Pool([mpsc::Sender<Job>; 2]);
impl Pool {
    pub fn new() -> Self {
        Self(std::array::from_fn(|i| {
            let (tx, mut rx) = mpsc::channel::<Job>(128);
            std::thread::Builder::new()
                .name(format!("encode-{i}"))
                .spawn(move || {
                    while let Some(mut job) = rx.blocking_recv() {
                        if job.tx.is_closed() {
                            continue;
                        }
                        let start = Instant::now();
                        metrics::elapsed("编码排队", job.queued);
                        let message = job.codec.frame(&job.frame);
                        metrics::compression(start);
                        let _ = job.tx.send(message.map(|m| (job.codec, m)));
                    }
                })
                .expect("start frame worker");
            tx
        }))
    }
    pub async fn encode(
        &self,
        codec: Codec,
        frame: Arc<Update>,
    ) -> Result<(Codec, Message), ErrorCode> {
        let (tx, rx) = oneshot::channel();
        let worker = &self.0[frame.actor as usize % self.0.len()];
        worker
            .send(Job {
                queued: Instant::now(),
                codec,
                frame,
                tx,
            })
            .await
            .map_err(|_| ErrorCode::Unavailable)?;
        rx.await.map_err(|_| ErrorCode::Unavailable)?
    }
}
