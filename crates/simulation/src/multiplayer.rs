//! Online presentation uses the local game's ECS components and HUD.
use crate::{
    inventory::{Filter, Item},
    services::Order,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
pub(crate) enum Operation {
    Challenge(Challenge),
    Social(Social),
    Order(Order),
    Waypoint(crate::scene::Scene),
    Options {
        filter: Filter,
        locked: BTreeSet<Item>,
        quick: Item,
        auto: u8,
        sort: bool,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Challenge {
    Enter(crate::endgame::Trial, bool),
    Cycle(bool),
    Claim,
}

#[cfg(not(headless))]
include!("multiplayer_client.rs");
#[derive(Serialize, Deserialize, Clone)]
pub(crate) enum Social {
    Market(u64, game_core::economy::Action),
    Browse(usize),
    Host(bool),
    Raid,
    Directory(game_core::community::Action, String),
    Propose(crate::endgame::Trial),
    Ready(u64, bool),
    Line(u16),
    Invite(String),
    Accept,
    Reject,
    Leave,
    Lead(String),
    Disband,
    Block(String),
    Warp(u64),
    Say(Channel, String),
}
pub(crate) const WARP_RADIUS: f32 = 4.;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Teammate {
    pub id: u64,
    pub line: u16,
    pub scene: crate::scene::Scene,
    pub pos: [f32; 2],
    pub level: u16,
    pub life: i32,
    pub max_life: i32,
}
#[cfg(not(headless))]
pub(crate) fn cardinal(delta: bevy::prelude::Vec2) -> &'static str {
    let angle = (-delta.y).atan2(delta.x);
    let sector = (angle / std::f32::consts::FRAC_PI_4).round() as i32;
    match sector.rem_euclid(8) {
        0 => "东",
        1 => "东北",
        2 => "北",
        3 => "西北",
        4 => "西",
        5 => "西南",
        6 => "南",
        _ => "东南",
    }
}
#[derive(Serialize, Deserialize, Clone, Default)]
pub(crate) enum Channel {
    #[default]
    Nearby,
    World,
    Guild,
    Team,
    Direct(String),
}
fn is_zero(n: &u64) -> bool {
    *n == 0
}
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Community {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flights: Vec<crate::archery::Flight>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub salvos: Vec<crate::archery::Salvo>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ack_tick: u64,
    #[serde(default)]
    pub serial: u64,
    #[serde(default)]
    pub nonce: u64,
    #[serde(default)]
    pub market: String,
    #[serde(default)]
    pub hosting: bool,
    #[serde(default)]
    pub remaining: u64,
    #[serde(default)]
    pub report: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<crate::endgame::Run>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<(u64, crate::endgame::Trial, bool)>,
    pub line: u16,
    pub name: String,
    #[serde(default, skip_serializing_if = "game_core::community::Roster::empty")]
    pub roster: game_core::community::Roster,
    pub party: Vec<(u64, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Teammate>,
    pub invite: Option<(u64, String)>,
    pub messages: std::collections::VecDeque<String>,
    #[cfg(any(test, headless))]
    #[serde(skip)]
    pub next_change: u64,
    #[cfg(any(test, headless))]
    #[serde(skip)]
    pub next_chat: u64,
    #[cfg(any(test, headless))]
    #[serde(skip)]
    pub expires: u64,
}
impl Community {
    #[cfg(any(test, headless))]
    pub fn note(&mut self, s: &str) {
        self.serial = self.serial.saturating_add(1);
        if self.messages.len() >= 12 {
            self.messages.pop_front();
        }
        self.messages.push_back(s.into());
    }
}
#[cfg(not(headless))]
include!("multiplayer_history.rs");

#[cfg(all(test, not(headless)))]
mod prediction_tests;

#[cfg(all(test, not(headless)))]
mod tests;
#[cfg(all(test, not(headless)))]
pub(crate) use tests::peer_count;
