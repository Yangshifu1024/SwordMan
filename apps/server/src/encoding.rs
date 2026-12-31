//! Bound compression independently of socket and simulation workers. Each
//! socket lends its state to one job and awaits it before reading another frame.
use crate::{ErrorCode, Message, Reply, Request, metrics};
use protocol::{stream::Encoder, world::Update};
use std::{
    sync::{Arc, Mutex, mpsc as std_mpsc},
    time::Instant,
};
use tokio::sync::oneshot;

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
            return Ok(Message {
                kind: transport::SNAPSHOT,
                id: 0,
                body: bytes,
            });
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
        Message::new(transport::GAME, 0, &reply).map_err(|_| ErrorCode::Unavailable)
    }
}
struct Job {
    queued: Instant,
    codec: Codec,
    frame: Arc<Update>,
    tx: oneshot::Sender<Result<(Codec, Message), ErrorCode>>,
}
/// Workers take jobs from one shared queue, so a large frame delays only its
/// own connection. Each socket has at most one job in flight, which bounds the
/// queue by the number of connections.
pub struct Pool(std_mpsc::Sender<Job>);
impl Pool {
    pub fn new() -> Self {
        let threads = std::env::var("SWORDMAN_ENCODE_THREADS")
            .ok()
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or_else(|| {
                std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).max(2))
            });
        let (tx, rx) = std_mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for i in 0..threads {
            let rx = rx.clone();
            std::thread::Builder::new()
                .name(format!("encode-{i}"))
                .spawn(move || {
                    loop {
                        let job = rx.lock().map(|rx| rx.recv());
                        let Ok(Ok(mut job)) = job else { return };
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
        }
        Self(tx)
    }
    pub async fn encode(
        &self,
        codec: Codec,
        frame: Arc<Update>,
    ) -> Result<(Codec, Message), ErrorCode> {
        let (tx, rx) = oneshot::channel();
        self.0
            .send(Job {
                queued: Instant::now(),
                codec,
                frame,
                tx,
            })
            .map_err(|_| ErrorCode::Unavailable)?;
        rx.await.map_err(|_| ErrorCode::Unavailable)?
    }
}
