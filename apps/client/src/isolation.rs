//! Offline isolation fixture for the future account service.
use crate::{character::InnId, inventory::Bag, progression::Progress, quests::Quests};
use bevy::prelude::*;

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

mod tests;
