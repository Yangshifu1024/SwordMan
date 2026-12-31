//! Versioned transport types shared by the headless server and clients.
use game_core::{Actions, CharacterId, PlayerCommand, SlotInput, Travel};
use serde::{Deserialize, Serialize};

pub mod stream;
pub mod world;
pub const MAX_FRAME: usize = 2 * 1024 * 1024;
pub const VERSION: u16 = 2;
/// Join v4 新增绣娘，v3 支持伞客。Intent 和 Welcome 沿用 v2。
pub const JOIN_VERSION: u16 = 4;
pub const MAX_BYTES: usize = 4096;

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Request {
    Join {
        version: u16,
        ticket: String,
    },
    /// 用户主动离开。网络中断则保留短时重连现场。
    Leave,
    Enter,
    EnterCompact,
    EnterDelta,
    EnterStream,
    EnterSparse,
    EnterFields,
    EnterMotion,
    Intent(Intent),
    Operation {
        epoch: u32,
        sequence: u32,
        data: String,
    },
    Ping {
        nonce: u32,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Expired,
    Unavailable,
    ExpectedJoin,
    Version,
    Malformed,
    InvalidIntent,
    Unsupported,
    RateLimit,
    Timeout,
}

/// An axis is a signed digital key, slots are three-bit masks.
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub version: u16,
    pub epoch: u32,
    pub sequence: u32,
    pub axis: [i8; 2],
    pub pressed: u8,
    pub held: u8,
    #[serde(default)]
    pub released: u8,
    #[serde(default)]
    pub cancel: bool,
    pub jump: bool,
    pub medicine: bool,
    pub travel: Option<Travel>,
}

impl Intent {
    /// Encode the same keyboard, HUD or assisted action sample on either platform.
    pub fn sample(actions: Actions, epoch: u32, sequence: u32) -> Self {
        let bits = |pressed| {
            actions.slots.iter().enumerate().fold(0, |mask, (n, s)| {
                mask | (u8::from(if pressed { s.pressed } else { s.held }) << n)
            })
        };
        Self {
            version: VERSION,
            epoch,
            sequence,
            axis: actions.direction.to_array().map(|v| {
                if v.abs() >= 0.3827 {
                    v.signum() as i8
                } else {
                    0
                }
            }),
            held: bits(false),
            released: actions.released,
            cancel: actions.cancel,
            pressed: bits(true),
            jump: actions.jump,
            medicine: actions.medicine,
            travel: actions.travel,
        }
    }
    pub fn valid_for(&self, epoch: u32, accepted: u32) -> bool {
        self.version == VERSION
            && self.epoch == epoch
            && self.sequence > accepted
            && self.axis.iter().all(|v| (-1..=1).contains(v))
            && (self.held | self.pressed | self.released) <= 7
    }
}

/// Owned by the authenticated transport, replaced on takeover.
pub struct Binding {
    pub actor: CharacterId,
    pub epoch: u32,
    pub accepted: u32,
}
impl Binding {
    pub fn accept(&mut self, i: Intent) -> Option<PlayerCommand> {
        if !i.valid_for(self.epoch, self.accepted) {
            return None;
        }
        self.accepted = i.sequence;
        Some(PlayerCommand {
            actor: self.actor,
            sequence: (u64::from(i.epoch) << 32) | u64::from(i.sequence),
            actions: Actions {
                direction: [i.axis[0] as f32, i.axis[1] as f32].into(),
                jump: i.jump,
                released: i.released,
                cancel: i.cancel,
                medicine: i.medicine,
                travel: i.travel,
                slots: std::array::from_fn(|n| SlotInput {
                    pressed: i.pressed & (1 << n) != 0,
                    held: i.held & (1 << n) != 0,
                }),
            },
        })
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Reply {
    Welcome {
        version: u16,
        epoch: u32,
        actor: String,
    },
    Frame {
        epoch: u32,
        tick: u64,
        ack: u32,
        data: String,
    },
    Pong {
        nonce: u32,
    },
    Error {
        code: ErrorCode,
    },
    Receipt {
        request: String,
        revision: String,
        committed: bool,
    },
    Expired,
}

#[cfg(test)]
mod tests;
