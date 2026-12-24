//! Private process boundary. Never deserialize these types from a player socket.
//! Only the authenticated server supplies character identities and saved data.
use super::Intent;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Save {
    pub profile: String,
    pub level: i32,
    pub xp: i64,
    pub gold: i64,
}
#[derive(Serialize, Deserialize, Debug)]
pub enum Change {
    Join { name: String, saved: Save },
    Keys(Intent),
    Operation { sequence: u32, data: String },
    Leave,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Command {
    pub actor: u64,
    pub epoch: u32,
    pub change: Change,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Update {
    pub actor: u64,
    pub epoch: u32,
    pub tick: u64,
    pub ack: u32,
    pub saved: Save,
    pub data: String,
}
