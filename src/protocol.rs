//! M18 wire boundary. No socket, token or online persistence in the offline client.
#![cfg_attr(not(test), allow(dead_code))]
use crate::{
    character::{CharacterId, InnId},
    input::{Actions, PlayerCommand, SlotInput, Travel},
    inventory::Bag,
    progression::Progress,
    quests::Quests,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Assigned by the account service. Never a FileStore key or an input field.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct OnlineKey {
    pub shard: u32,
    pub account: u64,
    pub slot: u16,
}

#[derive(Default)]
pub struct OnlineCharacter {
    pub name: String,
    pub progress: Progress,
    pub endgame: crate::endgame::Ledger,
    pub bag: Bag,
    pub quests: Quests,
    pub discovery: crate::waypoints::Discovery,
    pub inn: Option<InnId>,
}

impl OnlineKey {
    pub fn create(self, name: &str) -> Result<(Self, OnlineCharacter), String> {
        Ok((
            self,
            OnlineCharacter {
                name: crate::login::validate_name(name)?,
                inn: Some(InnId::RAIN),
                ..default()
            },
        ))
    }
}

pub const VERSION: u16 = 1;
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
                direction: vec2(i.axis[0] as f32, i.axis[1] as f32),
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
#[serde(tag = "kind")]
pub enum Reply {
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

    #[test]
    fn same_name_and_slot_do_not_import_local_or_other_shard() {
        let mut local = crate::save::Session::default();
        local.enter("知秋").unwrap();
        let mut old = local.snapshot();
        old.progress.level = 200;
        old.bag.gold += 200;
        old.endgame.clears[0] = 3;
        local.write(old.clone()).unwrap();
        let k = OnlineKey {
            shard: 1,
            account: 1,
            slot: 1,
        };
        let (_, mut a) = k.create(&old.name).unwrap();
        let (other, b) = OnlineKey { shard: 2, ..k }.create(&old.name).unwrap();
        assert_ne!(k, other);
        assert_eq!(a.name, old.name);
        assert_eq!(a.inn, Some(InnId::RAIN));
        assert_eq!(a.progress.level, 1);
        assert!(a.endgame.empty());
        assert_eq!(a.quests, b.quests);
        assert_eq!(a.discovery, b.discovery);
        a.progress.gain(5000);
        a.bag.gold += 1;
        assert_eq!(b.progress.level, 1);
        assert_ne!(a.bag.gold, b.bag.gold);
        assert_eq!(local.snapshot(), old);
    }
}
