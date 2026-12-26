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
mod tests;
