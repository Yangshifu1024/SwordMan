//! Recover only positive evidence from a v0.2.0 journal. Opening a chapter
//! or accepting its letter is possible without visiting a single camp.
use super::{City, Quest, Quests, Region};

impl Quests {
    /// 旧版同时写入格位和收集进度。取两者较大值，不重复累计或重开已交付的委托。
    pub(crate) fn migrate_cargo(&mut self, bag: &mut crate::inventory::Bag) {
        use crate::inventory::Item;
        let mut held = 0u32;
        bag.slots.retain(|slot| {
            if slot.item == Item::Quest {
                held = held.saturating_add(slot.count);
                false
            } else {
                true
            }
        });
        bag.locked.remove(&Item::Quest);
        if held > 0 && !self.claimed.contains(&Quest::Cargo) {
            let count = self.active.entry(Quest::Cargo).or_default();
            let target = Quest::Cargo.details().target;
            *count = (*count).max(held.min(u32::from(target)) as u16);
        }
    }

    pub(crate) fn visited_region(&self, region: Region) -> bool {
        use Quest::*;
        let progressed = |quest| {
            self.claimed.contains(&quest) || self.active.get(&quest).is_some_and(|&n| n > 0)
        };
        match region {
            Region::Chama => {
                self.iron_down || self.rescued || progressed(Wolves) || progressed(Cargo)
            }
            // These maps did not exist in saves predating discovery.
            Region::Frost
            | Region::Lake
            | Region::Mine
            | Region::Ridge
            | Region::Palace
            | Region::Skyway
            | Region::Stars
            | Region::Tombs
            | Region::Citadel
            | Region::Empyrean => false,
            Region::Pine => progressed(Pine),
            Region::Reed => progressed(Reed),
            Region::Gorge => self.gorge_defeated || progressed(Gorge),
            Region::Canyon => progressed(Cart) || progressed(WaterMap),
            Region::Dunes => progressed(Oasis),
            Region::Sun => self.sun_defeated || progressed(Sluice) || progressed(Sun),
        }
    }

    pub(crate) fn visited_chixia(&self) -> bool {
        self.claimed.iter().any(|q| q.city() == City::Chixia)
            || [Region::Canyon, Region::Dunes, Region::Sun]
                .into_iter()
                .any(|r| self.visited_region(r))
    }
}

#[cfg(test)]
mod tests;
