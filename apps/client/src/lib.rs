//! One disposable session per socket. No access to the offline profile.
use game_core::{LIMIT_MM, TICK_HZ};
use protocol::{Intent, MAX_BYTES, Reply, Request, VERSION};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Default)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Link {
    actor: String,
    instance: String,
    epoch: u32,
    sequence: u32,
    pub ack: u32,
    pub tick: u32,
    pub x: i32,
    pub z: i32,
    pub pong: u32,
}

fn encode(request: Request) -> String {
    serde_json::to_string(&request).expect("v1 requests contain only JSON primitives")
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl Link {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn hello(&self) -> String {
        encode(Request::Hello { version: VERSION })
    }

    pub fn join(&self, ticket: String) -> String {
        encode(Request::Join {
            version: VERSION,
            ticket,
        })
    }

    pub fn ping(&self, nonce: u32) -> String {
        encode(Request::Ping { nonce })
    }

    pub fn actor(&self) -> String {
        self.actor.clone()
    }

    pub fn limit(&self) -> i32 {
        LIMIT_MM
    }

    pub fn movement(&mut self, x: i8, z: i8) -> Result<String, String> {
        if self.epoch == 0 || !(-1..=1).contains(&x) || !(-1..=1).contains(&z) {
            return Err("无效的移动请求".into());
        }
        self.sequence = self.sequence.checked_add(1).ok_or("需要重新连接")?;
        Ok(encode(Request::Intent(Intent {
            version: VERSION,
            epoch: self.epoch,
            sequence: self.sequence,
            axis: [x, z],
            pressed: 0,
            held: 0,
            jump: false,
            medicine: false,
            travel: None,
        })))
    }

    /// Discard delayed snapshots, including acknowledgements from a prior socket.
    pub fn receive(&mut self, text: &str) -> Result<(), String> {
        if text.len() > MAX_BYTES {
            return Err("消息过长".into());
        }
        let reply = serde_json::from_str::<Reply>(text).map_err(|_| "消息格式错误")?;
        match reply {
            Reply::Welcome {
                version,
                epoch,
                actor,
                instance,
                tick_hz,
            } if self.epoch == 0
                && version == VERSION
                && tick_hz == TICK_HZ
                && epoch > 0
                && actor.parse::<u64>().is_ok_and(|a| a > 0)
                && !instance.is_empty() =>
            {
                self.epoch = epoch;
                self.actor = actor;
                self.instance = instance;
            }
            Reply::Snapshot {
                epoch,
                tick,
                ack,
                actors,
                instance,
            } if self.epoch != 0 => {
                if epoch != self.epoch
                    || instance != self.instance
                    || tick <= self.tick
                    || ack < self.ack
                {
                    return Ok(());
                }
                let pose = actors
                    .iter()
                    .find(|p| p.actor == self.actor)
                    .ok_or("缺少角色")?;
                let [x, _, z] = pose.millimetres;
                if ack > self.sequence || [x, z].iter().any(|v| !(-LIMIT_MM..=LIMIT_MM).contains(v))
                {
                    return Err("快照越界".into());
                }
                self.ack = ack;
                self.tick = tick;
                self.x = x;
                self.z = z;
            }
            Reply::Pong { nonce } if self.epoch != 0 => self.pong = nonce,
            Reply::Error {
                code: protocol::ErrorCode::Expired,
            } => return Err("连接已失效或角色已被接管，请重新选择角色。".into()),
            Reply::Error {
                code: protocol::ErrorCode::Unavailable,
            } => return Err("角色服务暂不可用，请稍后重试。".into()),
            Reply::Error { code } => return Err(format!("服务器拒绝请求（{code:?}）")),
            _ => return Err("会话或协议版本不匹配".into()),
        }
        Ok(())
    }
}

#[test]
fn old_frames_cannot_rewind_a_session() {
    let mut link = Link::new();
    assert!(link.movement(1, 0).is_err());
    link.receive(
        r#"{"kind":"Welcome","version":1,"epoch":8,"actor":"12","instance":"a","tick_hz":60}"#,
    )
    .unwrap();
    link.movement(1, 0).unwrap();
    for (epoch, tick, ack, instance) in [
        (8, 3, 1, "a"),
        (8, 2, 1, "a"),
        (7, 6, 1, "a"),
        (8, 6, 0, "a"),
        (8, 6, 1, "b"),
    ] {
        let snapshot = Reply::Snapshot {
            epoch,
            tick,
            ack,
            instance: instance.into(),
            actors: vec![protocol::Pose {
                actor: "12".into(),
                millimetres: [tick as i32, 0, 0],
                life: 100,
                action: 1,
                started: 1,
                facing_mrad: 0,
            }],
        };
        link.receive(&serde_json::to_string(&snapshot).unwrap())
            .unwrap();
    }
    assert_eq!((link.tick, link.ack, link.x), (3, 1, 3));
}
