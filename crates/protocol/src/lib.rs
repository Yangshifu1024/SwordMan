//! Versioned transport types shared by the headless server and clients.
use game_core::{Actions, CharacterId, PlayerCommand, SlotInput, Travel};
use serde::{Deserialize, Serialize};

pub const VERSION: u16 = 1;
pub const MAX_BYTES: usize = 4096;

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Request {
    Hello { version: u16 },
    Join { version: u16, ticket: String },
    Intent(Intent),
    Ping { nonce: u32 },
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub enum ErrorCode {
    Expired,
    Unavailable,
    ExpectedHello,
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
    pub jump: bool,
    pub medicine: bool,
    pub travel: Option<Travel>,
}

/// Owned by the authenticated transport, replaced on takeover.
pub struct Binding {
    pub actor: CharacterId,
    pub epoch: u32,
    pub accepted: u32,
}
impl Binding {
    pub fn accept(&mut self, i: Intent) -> Option<PlayerCommand> {
        if i.version != VERSION
            || i.epoch != self.epoch
            || i.sequence <= self.accepted
            || i.axis.iter().any(|x| !(-1..=1).contains(x))
            || (i.held | i.pressed) > 7
            || i.travel == Some(Travel::Restart)
        {
            return None;
        }
        self.accepted = i.sequence;
        Some(PlayerCommand {
            actor: self.actor,
            sequence: (u64::from(i.epoch) << 32) | u64::from(i.sequence),
            actions: Actions {
                direction: [i.axis[0] as f32, i.axis[1] as f32].into(),
                jump: i.jump,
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
        instance: String,
        tick_hz: u32,
    },
    Pong {
        nonce: u32,
    },
    Error {
        code: ErrorCode,
    },
    Snapshot {
        epoch: u32,
        tick: u32,
        ack: u32,
        instance: String,
        actors: Vec<Pose>,
    },
    Receipt {
        request: String,
        revision: String,
        committed: bool,
    },
    Expired,
}
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub actor: String,
    pub millimetres: [i32; 3],
    pub life: i32,
    pub action: u16,
    pub started: u32,
    pub facing_mrad: i16,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_web_wire_rejects_stale_and_untrusted_fields() {
        let json = r#"{"version":1,"epoch":3,"sequence":1,"axis":[-1,0],"pressed":4,"held":1,"jump":true,"medicine":false}"#;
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
        let r = Reply::Snapshot {
            epoch: 3,
            tick: 22,
            ack: 1,
            instance: "7".into(),
            actors: vec![],
        };
        assert_eq!(
            serde_json::from_slice::<Reply>(&serde_json::to_vec(&r).unwrap()).unwrap(),
            r
        );
    }
}
