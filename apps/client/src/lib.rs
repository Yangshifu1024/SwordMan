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
    pending_binary: bool,
    last_error: Option<protocol::ErrorCode>,
}

fn encode(request: Request) -> String {
    serde_json::to_string(&request).expect("v2 requests contain only JSON primitives")
}

impl Link {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn error_code(&self) -> Option<protocol::ErrorCode> {
        self.last_error
    }

    pub fn join(&self, ticket: String) -> String {
        encode(Request::Join {
            version: protocol::JOIN_VERSION,
            ticket,
        })
    }

    pub fn ping(&self, nonce: u32) -> String {
        encode(Request::Ping { nonce })
    }

    pub fn take_frame(&mut self) -> String {
        if self.pending_binary {
            self.pending_binary = false;
            return self.stream.assemble(false).unwrap_or_default();
        }
        std::mem::take(&mut self.picture)
    }
    pub fn take_frame_with_baseline(&mut self, applied_peers_rev: u64) -> (String, u64) {
        if self.pending_binary {
            self.pending_binary = false;
            let rev = self.stream.peers_revision();
            let omit = applied_peers_rev != 0 && rev == applied_peers_rev;
            let frame = self.stream.assemble(omit).unwrap_or_default();
            return (frame, rev);
        }
        (std::mem::take(&mut self.picture), 0)
    }
    pub fn actor(&self) -> String {
        self.actor.clone()
    }

    pub fn binary_step(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.tick = self
            .stream
            .decode_step(bytes, self.epoch)
            .ok_or("场景同步异常，请重新进入")?;
        self.ack = self.stream.ack();
        self.pending_binary = true;
        Ok(())
    }
    pub fn binary(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.binary_step(bytes)?;
        self.pending_binary = false;
        self.picture = self
            .stream
            .assemble(false)
            .ok_or("场景同步异常，请重新进入")?;
        Ok(())
    }
    pub fn receive(&mut self, text: &str) -> Result<(), String> {
        self.last_error = None;
        if text.len() > MAX_FRAME {
            return Err("消息过长".into());
        }
        let reply = serde_json::from_str::<Reply>(text).map_err(|_| "消息格式错误")?;
        self.reply(reply)
    }
    pub fn reply(&mut self, reply: Reply) -> Result<(), String> {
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
                    self.pending_binary = false;
                }
            }
            Reply::Pong { nonce } if self.epoch != 0 => self.pong = nonce,
            Reply::Error {
                code: code @ protocol::ErrorCode::Expired,
            } => {
                self.last_error = Some(code);
                return Err("连接已失效或角色已被接管，请重新选择角色。".into());
            }
            Reply::Error {
                code: code @ protocol::ErrorCode::Unavailable,
            } => {
                self.last_error = Some(code);
                return Err("角色服务暂不可用，请稍后重试。".into());
            }
            Reply::Error {
                code: code @ protocol::ErrorCode::Version,
            } => {
                self.last_error = Some(code);
                return Err("客户端与江湖版本不匹配，请返回启动器更新游戏后重试。".into());
            }
            Reply::Error { code } => {
                self.last_error = Some(code);
                return Err(format!("服务器拒绝请求（{code:?}）"));
            }
            _ => return Err("会话或协议版本不匹配".into()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod lib_tests;
