//! One disposable session per socket. No access to the offline profile.
use protocol::{MAX_FRAME, Reply, Request, VERSION};

#[derive(Default)]
pub struct Link {
    actor: String,
    pub epoch: u32,
    pub pong: u32,
    pub tick: u64,
    pub ack: u32,
    picture: String,
    baseline: String,
    stream: protocol::stream::Decoder,
}

fn encode(request: Request) -> String {
    serde_json::to_string(&request).expect("v2 requests contain only JSON primitives")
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
        self.ack = self.stream.ack();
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
                epoch,
                tick,
                ack,
                data,
            } if epoch == self.epoch && epoch > 0 => {
                if tick > self.tick {
                    self.tick = tick;
                    self.ack = ack;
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
            Reply::Error {
                code: protocol::ErrorCode::Version,
            } => return Err("客户端与江湖版本不匹配，请更新游戏后重试。".into()),
            Reply::Error { code } => return Err(format!("服务器拒绝请求（{code:?}）")),
            _ => return Err("会话或协议版本不匹配".into()),
        }
        Ok(())
    }
}

#[test]
fn only_one_character_can_bind_to_a_connection() {
    let mut link = Link::new();
    let welcome = r#"{"kind":"Welcome","version":2,"epoch":8,"actor":"12"}"#;
    assert!(link.receive(r#"{"kind":"Pong","nonce":1}"#).is_err());
    link.receive(welcome).unwrap();
    assert_eq!(link.actor(), "12");
    assert!(link.receive(welcome).is_err());
    link.receive(r#"{"kind":"Pong","nonce":2}"#).unwrap();
    assert_eq!(link.pong, 2);
}

#[test]
fn json_and_binary_frames_propagate_tick_and_ack_and_ignore_stale_ticks() {
    let mut link = Link::new();
    link.receive(r#"{"kind":"Welcome","version":2,"epoch":4,"actor":"9"}"#)
        .unwrap();
    let frame = |tick: u64, ack: u32, data: &str| {
        serde_json::to_string(&Reply::Frame {
            epoch: 4,
            tick,
            ack,
            data: data.into(),
        })
        .unwrap()
    };
    link.receive(&frame(10, 5, r#"{"x":1}"#)).unwrap();
    assert_eq!((link.tick, link.ack), (10, 5));
    // Stale tick leaves tick and ack untouched.
    link.receive(&frame(10, 99, r#"{"x":2}"#)).unwrap();
    assert_eq!((link.tick, link.ack), (10, 5));
    link.receive(&frame(9, 88, r#"{"x":3}"#)).unwrap();
    assert_eq!((link.tick, link.ack), (10, 5));

    let mut enc = protocol::stream::Encoder::motion();
    let packet = enc.encode(&protocol::world::Update {
        actor: 9,
        epoch: 4,
        tick: 12,
        ack: 17,
        saved: protocol::world::Save {
            school: "Swordsman".into(),
            profile: String::new(),
            level: 1,
            xp: 0,
            gold: 0,
        },
        durable: String::new(),
        block: None,
        data: r#"{"x":4}"#.into(),
    });
    link.binary(&packet).unwrap();
    assert_eq!((link.tick, link.ack), (12, 17));
    assert_eq!(link.take_frame(), r#"{"x":4}"#);
    assert!(link.binary(&packet).is_err());
    assert_eq!((link.tick, link.ack), (12, 17));
}
