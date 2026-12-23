//! The old two chapter-specific pairs of fields migrate into a city-keyed
//! map. An absent entry auto-selects a task. An explicit null mutes it.
use super::{BTreeMap, City, Deserialize, Quest, Serialize};

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredTracking")]
pub(super) struct Tracking {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    selections: BTreeMap<City, Option<Quest>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StoredTracking {
    selections: BTreeMap<City, Option<Quest>>,
    tracked: Option<Quest>,
    muted: bool,
    chixia_tracked: Option<Quest>,
    chixia_muted: bool,
}

impl From<StoredTracking> for Tracking {
    fn from(stored: StoredTracking) -> Self {
        let mut selections = stored.selections;
        for (city, quest, muted) in [
            (City::Qingmo, stored.tracked, stored.muted),
            (City::Chixia, stored.chixia_tracked, stored.chixia_muted),
        ] {
            if muted || quest.is_some() {
                selections
                    .entry(city)
                    .or_insert(if muted { None } else { quest });
            }
        }
        Self { selections }
    }
}

impl Tracking {
    pub(super) fn valid(&self) -> bool {
        self.selections
            .iter()
            .all(|(&city, &quest)| quest.is_none_or(|q| q.city() == city))
    }
    pub(super) fn selected(&self, city: City) -> Option<Quest> {
        self.selections.get(&city).copied().flatten()
    }
    pub(super) fn muted(&self, city: City) -> bool {
        self.selections.get(&city) == Some(&None)
    }
    pub(super) fn set(&mut self, city: City, value: Option<Quest>) {
        self.selections.insert(city, value);
    }
    pub(super) fn reset(&mut self, city: City) {
        self.selections.remove(&city);
    }
}

#[cfg(test)]
mod tests {
    use crate::quests::{Chapter, Quest::*, Quests, Stage};
    use crate::scene::City::{Chixia, Qingmo};

    #[test]
    fn display_order_and_extra_rows_never_reassign_legacy_quests_or_mutes() {
        let old = r#"{"active":{"Cargo":2,"Letter":1},"tracked":"Cargo","chixia_muted":true}"#;
        let mut book: Quests = serde_json::from_str(old).unwrap();
        let rows = Chapter(&[Wolves, Caravan, Cargo, Pine, Reed, Gorge, Letter, Cart]);
        let reordered = Chapter(&[Cart, Letter, Pine, Wolves, Reed, Caravan, Gorge, Cargo]);
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[2], reordered[7]);
        assert_eq!(rows[6], reordered[1]);
        for chapter in [rows, reordered] {
            assert_eq!(book.current_at(Qingmo), Some(Cargo));
            assert_eq!(book.current_at(Chixia), None);
            assert_eq!(
                chapter
                    .into_iter()
                    .find(|q| book.stage(*q, 50) == Stage::Deliver),
                Some(Letter)
            );
            assert_eq!(book.stage(Cargo, 50), Stage::Active(2));
            book.validate().unwrap();
            book = serde_json::from_slice(&serde_json::to_vec(&book).unwrap()).unwrap();
        }
        book.cycle_at(Chixia);
        assert_eq!(book.current_at(Chixia), Some(Letter));
        assert_eq!(book.current_at(Qingmo), Some(Cargo));
    }

    #[test]
    fn quantities_and_ordered_steps_require_acceptance_and_cannot_replace_each_other() {
        // Isolate a mixed objective from the live quest catalogue. It requires
        // three ordered checks and seven kills, in either interleaving.
        let mut task = Wolves.details();
        task.inspections = 3;
        let mut book = Quests::default();
        book.credit(Wolves, &task, 10, None);
        book.credit(Wolves, &task, 0, Some(1));
        assert_eq!(book, Quests::default());
        book.refresh(1);
        for step in [2, 1, 1, 3, 2] {
            book.credit(Wolves, &task, 0, Some(step));
        }
        book.credit(Wolves, &task, u32::MAX, None);
        assert_eq!(book.stage(Wolves, 1), Stage::Active(9));
        book.follow(Wolves);
        let mut loaded: Quests =
            serde_json::from_slice(&serde_json::to_vec(&book).unwrap()).unwrap();
        assert_eq!(loaded, book);
        assert_eq!(loaded.current_at(Qingmo), None);
        loaded.credit(Wolves, &task, 0, Some(3));
        assert_eq!(loaded.stage(Wolves, 1), Stage::Deliver);
        assert!(
            loaded.validate().is_err(),
            "a mixed test objective must not validate as the actual wolves quest"
        );
    }

    #[test]
    fn no_foreign_selections_or_unowned_clues() {
        for bad in [
            r#"{"selections":{"Chixia":"Cargo"}}"#,
            r#"{"inspected":{"Letter":1}}"#,
            r#"{"active":{"Wolves":1},"inspected":{"Wolves":1}}"#,
        ] {
            let q: Quests = serde_json::from_str(bad).unwrap();
            assert!(q.validate().is_err(), "{bad}");
        }
    }
}
