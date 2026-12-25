//! One disposable session per socket. No access to the offline profile.
use protocol::{MAX_FRAME, Reply, Request, VERSION};

#[derive(Default)]
pub struct Link {
    actor: String,
    pub epoch: u32,
    pub pong: u32,
    pub tick: u64,
    picture: String,
    baseline: String,
    stream: protocol::stream::Decoder,
}

fn encode(request: Request) -> String {
    serde_json::to_string(&request).expect("v1 requests contain only JSON primitives")
}

impl Link {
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

    pub fn binary(&mut self, bytes: &[u8]) -> Result<(), String> {
        (self.tick, self.picture) = self
            .stream
            .decode(bytes, self.epoch)
            .ok_or("场景同步异常，请重新进入")?;
        Ok(())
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
                    self.picture =
                        protocol::world::restore(&self.baseline, data).ok_or("无效的场景数据")?;
                    self.baseline.clone_from(&self.picture);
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
