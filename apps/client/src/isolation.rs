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

mod tests {
    use super::*;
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
