//! Only playable cities have a coach stop. A future chapter shown on the
//! world map must not become reachable merely by meeting its level.
use crate::{character::CharacterId, save::Profile, scene::City};
use bevy::prelude::Vec2;

impl City {
    pub(crate) const ALL: [Self; 4] = [Self::Qingmo, Self::Chixia, Self::Beiming, Self::Tianque];

    pub(crate) fn coach_level(self) -> u16 {
        match self {
            Self::Qingmo => 1,
            Self::Chixia => 50,
            Self::Beiming => 100,
            Self::Tianque => 150,
        }
    }

    pub(crate) fn arrival(self) -> Vec2 {
        match self {
            // Both historic towns use the same local meters beside the clerk.
            Self::Qingmo | Self::Chixia => crate::town::chixia::ARRIVAL,
            Self::Beiming => crate::town::beiming::ARRIVAL,
            Self::Tianque => crate::town::tianque::ARRIVAL,
        }
    }
}

/// The dialogue holds the selected trip, not an index into a changing menu.
/// The ticket independently binds the live actor, scene and save revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ride {
    actor: CharacterId,
    pub from: City,
    pub to: City,
}

impl Ride {
    pub fn level(self) -> u16 {
        self.from.coach_level().max(self.to.coach_level())
    }

    pub fn check(p: &Profile, to: City) -> Result<Self, &'static str> {
        if p.region.is_some() {
            return Err("请在城镇驿站乘车");
        }
        if p.city == to || !City::ALL.contains(&p.city) || !City::ALL.contains(&to) {
            return Err("驿车线路未开放");
        }
        let trip = Self {
            actor: p.id,
            from: p.city,
            to,
        };
        if p.progress.level < trip.level() {
            return Err("未达到乘车等级");
        }
        Ok(trip)
    }

    pub fn available(p: &Profile) -> impl Iterator<Item = Self> + '_ {
        City::ALL
            .into_iter()
            .filter_map(move |to| Self::check(p, to).ok())
    }

    pub(super) fn next_locked(p: &Profile) -> Option<City> {
        if p.region.is_some() {
            return None;
        }
        City::ALL.into_iter().find(|&to| {
            to != p.city && p.city.coach_level().max(to.coach_level()) > p.progress.level
        })
    }
}
