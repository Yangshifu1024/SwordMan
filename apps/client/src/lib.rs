//! One disposable session per socket. No access to the offline profile.
use protocol::{MAX_FRAME, Reply, Request, VERSION};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Default)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Link {
    actor: String,
    pub epoch: u32,
    pub pong: u32,
    pub tick: u64,
    picture: String,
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

    pub fn join(&self, ticket: String) -> String {
        encode(Request::Join {
            version: VERSION,
            ticket,
        })
    }

    pub fn ping(&self, nonce: u32) -> String {
        encode(Request::Ping { nonce })
    }

    pub fn take_frame(&mut self) -> String {
        std::mem::take(&mut self.picture)
    }
    pub fn actor(&self) -> String {
        self.actor.clone()
    }

    pub fn receive(&mut self, text: &str) -> Result<(), String> {
        if text.len() > MAX_FRAME {
            return Err("消息过长".into());
        }
        let reply = serde_json::from_str::<Reply>(text).map_err(|_| "消息格式错误")?;
        match reply {
            Reply::Welcome {
                version,
                epoch,
                actor,
            } if self.epoch == 0
                && version == VERSION
                && epoch > 0
                && actor.parse::<u64>().is_ok_and(|a| a > 0) =>
            {
                self.epoch = epoch;
                self.actor = actor;
            }
            Reply::Frame {
                epoch, tick, data, ..
            } if epoch == self.epoch && epoch > 0 => {
                if tick > self.tick {
                    self.tick = tick;
                    self.picture = protocol::world::expand(data).ok_or("无效的场景数据")?;
                }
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
fn only_one_character_can_bind_to_a_connection() {
    let mut link = Link::new();
    let welcome = r#"{"kind":"Welcome","version":1,"epoch":8,"actor":"12"}"#;
    assert!(link.receive(r#"{"kind":"Pong","nonce":1}"#).is_err());
    link.receive(welcome).unwrap();
    assert_eq!(link.actor(), "12");
    assert!(link.receive(welcome).is_err());
    link.receive(r#"{"kind":"Pong","nonce":2}"#).unwrap();
    assert_eq!(link.pong, 2);
}
