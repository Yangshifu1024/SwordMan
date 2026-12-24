//! Recover only positive evidence from a v0.2.0 journal. Opening a chapter
//! or accepting its letter is possible without visiting a single camp.
use super::{City, Quest, Quests, Region};

impl Quests {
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
            Region::Gorge => progressed(Gorge),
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
mod tests {
    use super::*;
    use crate::{inventory::Item, wild::Kind};

    #[test]
    fn accepted_letter_and_unfilled_cargo_do_not_imply_travel() {
        let mut q = Quests::default();
        q.refresh_at(City::Qingmo, 200);
        q.refresh_at(City::Chixia, 200);
        q.collect(Item::Quest, 0);
        assert!(!q.visited_chixia());
        assert!(Region::ALL.into_iter().all(|r| !q.visited_region(r)));
        q.collect(Item::Quest, 1);
        assert!(q.visited_region(Region::Chama));
        assert!(!q.visited_chixia());
        q.kill(Region::Sun, Kind::SunLord);
        assert!(q.visited_chixia() && q.visited_region(Region::Sun));
        assert!(!q.visited_region(Region::Canyon));
    }

    #[test]
    fn credited_targets_recover_only_their_own_maps() {
        for (quest, region) in [
            (Quest::Wolves, Region::Chama),
            (Quest::Cargo, Region::Chama),
            (Quest::Pine, Region::Pine),
            (Quest::Reed, Region::Reed),
            (Quest::Gorge, Region::Gorge),
            (Quest::Cart, Region::Canyon),
            (Quest::WaterMap, Region::Canyon),
            (Quest::Oasis, Region::Dunes),
            (Quest::Sluice, Region::Sun),
            (Quest::Sun, Region::Sun),
        ] {
            let mut q = Quests::default();
            q.active.insert(quest, 1);
            for r in Region::ALL {
                assert_eq!(q.visited_region(r), r == region);
            }
            q.active.clear();
            q.claimed.insert(quest);
            for r in Region::ALL {
                assert_eq!(q.visited_region(r), r == region);
            }
        }
        let mut q = Quests::default();
        q.claimed.insert(Quest::Letter);
        assert!(q.visited_chixia());
        assert!(Region::ALL.into_iter().all(|r| !q.visited_region(r)));
    }
}
