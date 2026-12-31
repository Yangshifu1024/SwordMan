use super::*;
use crate::{
    inventory::{Bag, Item, Stack},
    save::Profile,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    pub clears: [u32; 6],
    pub best_floor: u8,
    pub routes: u8,
    pub pending: u32,
    pub title: Option<Honor>,
    pub ornament: Option<Honor>,
}
impl Ledger {
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn valid(&self) -> bool {
        self.best_floor <= 20
            && self.routes <= 7
            && self.title.is_none_or(|h| self.unlocked(h))
            && self
                .ornament
                .is_none_or(|h| self.unlocked(h) && !h.ornament().is_empty())
    }
    pub fn unlocked(&self, h: Honor) -> bool {
        match h {
            Honor::Wind => self.routes == 7,
            Honor::Fifth | Honor::Tenth | Honor::Fifteenth | Honor::Summit => {
                self.best_floor >= (h as u8 - 3) * 5
            }
            _ => self.clears[h as usize] > 0,
        }
    }
    pub fn resume(&self) -> u8 {
        self.best_floor.min(19) / 5 * 5 + 1
    }
    pub fn cycle(&mut self, adorn: bool) {
        let mut options = Honor::ALL
            .into_iter()
            .filter(|&h| self.unlocked(h) && (!adorn || !h.ornament().is_empty()));
        let current = if adorn { self.ornament } else { self.title };
        if let Some(h) = current {
            options.find(|&i| i == h);
        }
        let next = options.next();
        if adorn {
            self.ornament = next;
        } else {
            self.title = next;
        }
    }
    pub fn claim(&mut self, bag: &mut Bag) -> u32 {
        let mut stack = Stack::new(Item::Sand, self.pending);
        let got = bag.pickup(&mut stack, true);
        self.pending = stack.count;
        got
    }
}

/// Stage all mutations in a private profile. No live state changes until commit.
pub(crate) fn award(
    data: &mut Profile,
    trial: Trial,
    floor: u8,
    route: u8,
) -> Result<String, String> {
    award_with_rates(data, trial, floor, route, [1;3])
}

pub(crate) fn award_with_rates(
    data: &mut Profile, trial: Trial, floor: u8, route: u8, rates: [u32;3],
) -> Result<String,String> {
    let book = &mut data.endgame;
    let prior = book.clone();
    let count = &mut book.clears[trial as usize];
    if trial != Tower || floor == 20 {
        *count = count.saturating_add(1);
    }
    if trial == Tower {
        book.best_floor = book.best_floor.max(floor);
    }
    if trial == Wind {
        book.routes |= 1 << route;
    }
    let mut prefix = String::new();
    if let Some(h) = Honor::ALL
        .into_iter()
        .find(|&h| !prior.unlocked(h) && book.unlocked(h))
    {
        book.title = Some(h);
        if !h.ornament().is_empty() {
            book.ornament = Some(h);
        }
        prefix = format!("首通 · {} {}\n", h.title(), h.ornament());
    }
    let (mut xp, mut sand) = trial.reward();
    if trial == Wind && route == 2 {
        xp *= 2;
        sand *= 2;
    }
    xp *= u64::from(rates[0]);
    sand *= rates[2];
    data.progress.gain(xp);
    book.pending = book.pending.checked_add(sand).ok_or("待领材料已满")?;
    book.claim(&mut data.bag);
    let waiting = if book.pending > 0 {
        format!("（待领 {}）", book.pending)
    } else {
        String::new()
    };
    Ok(format!("{prefix}巅峰 +{xp}  淬锋砂 +{sand}{waiting}"))
}
