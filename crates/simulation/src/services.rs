//! Dialogue owns menu state and frozen terms. Confirmed orders and headless
//! requests use the same validation, settlement and persistence path.
#[cfg(not(headless))]
use crate::settings::Settings;
use crate::{
    inventory::{CAPACITY, Item, Product},
    quests::{Npc, Quest},
    save::Profile,
    scene::Region,
};
#[cfg(not(headless))]
use bevy::prelude::{ButtonInput, KeyCode};

mod coach;
#[cfg(not(headless))]
mod quote;
#[cfg(not(headless))]
mod story;
mod transaction;
#[cfg(not(headless))]
use quote::Quote;
#[cfg(not(headless))]
pub(crate) use quote::{Controls, Icon, Line, Offer, Screen, Tone};
pub(crate) use transaction::{Customer, Order, snapshot};

const FARE: u64 = 12;

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Effect {
    None,
    Close,
    Mark(Region),
    Skills,
    Ferry,
    SouthGate,
    CoachRide,
    Save(String),
}

#[cfg(not(headless))]
include!("services_dialogue.rs");

#[cfg(all(test, not(headless)))]
mod tests;
