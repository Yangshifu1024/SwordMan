//! Versioned transport types shared by the headless server and clients.
use game_core::{Actions, CharacterId, PlayerCommand, SlotInput, Travel};
use serde::{Deserialize, Serialize};

pub mod stream;
pub mod world;
pub const MAX_FRAME: usize = 2 * 1024 * 1024;
pub const VERSION: u16 = 2;
pub const MAX_BYTES: usize = 4096;

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Request {
    Join {
        version: u16,
        ticket: String,
    },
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

#[derive(Serialize, Deserialize, Debug, PartialEq)]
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

/// JSON over WSS. An axis is a signed digital key, slots are three-bit masks.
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
            axis: actions.direction.to_array().map(|v| v.round() as i8),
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
mod tests {
    use super::*;
    #[test]
    fn desktop_web_wire_rejects_stale_and_untrusted_fields() {
        let json = r#"{"version":2,"epoch":3,"sequence":1,"axis":[-1,0],"pressed":4,"held":1,"jump":true,"medicine":false}"#;
        let mut b = Binding {
            actor: CharacterId(57),
            epoch: 3,
            accepted: 0,
        };
        for s in [
            json.replace("[-1", "[-2"),
            json.replace(":3,", ":2,"),
            json.replace(":4,", ":8,"),
        ] {
            assert!(b.accept(serde_json::from_str(&s).unwrap()).is_none());
        }
        for key in ["actor", "gold", "damage", "position"] {
            assert!(
                serde_json::from_str::<Intent>(&format!(r#"{{"{key}":1,{}"#, &json[1..])).is_err()
            );
        }
        let cmd = b.accept(serde_json::from_str(json).unwrap()).unwrap();
        assert_eq!(cmd.actor, CharacterId(57));
        assert!(cmd.actions.slots[2].pressed && cmd.actions.slots[0].held);
        assert!(b.accept(serde_json::from_str(json).unwrap()).is_none());
        let r = Reply::Welcome {
            version: VERSION,
            epoch: 3,
            actor: "57".into(),
        };
        assert_eq!(
            serde_json::from_slice::<Reply>(&serde_json::to_vec(&r).unwrap()).unwrap(),
            r
        );
    }
}
