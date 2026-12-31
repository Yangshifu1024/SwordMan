use super::*;
use crate::enemy::MobId;
use std::collections::HashMap;

const CONTRIBUTION_RANGE_SQ: f32 = 20. * 20.;
const PARTY_REWARD_RANGE_SQ: f32 = 60. * 60.;

#[derive(Resource, Default)]
pub(super) struct Credit {
    pub teams: BTreeMap<u64, u64>,
    hits: HashMap<MobId, BTreeMap<u64, (i64, u64)>>,
    tick: u64,
}
// Aggregate once per monster life before the original per-character loot system.
pub(super) fn distribute(
    mut book: ResMut<Credit>,
    arenas: Res<Arenas>,
    mut actors: Query<(&Character, &Visit, &mut Hero)>,
) {
    book.tick += 1;
    let now = book.tick;
    let mut deaths = vec![];
    for (c, v, mut h) in &mut actors {
        if !matches!(v.scene, Scene::Field(_)) {
            continue;
        }
        for &(mob, amount) in &h.combat.damage_log {
            let entry = book.hits.entry(mob).or_default().entry(c.id.0).or_default();
            if now - entry.1 > 600 {
                entry.0 = 0
            }
            entry.0 += i64::from(amount);
            entry.1 = now;
        }
        for mob in h.combat.kills.drain(..) {
            deaths.push((v.scene, mob));
        }
    }
    for (scene, mob) in deaths {
        let Some(d) = arenas.get(scene).mobs.iter().find(|m| m.id() == mob) else {
            continue;
        };
        let Some(hits) = book.hits.remove(&mob) else {
            continue;
        };
        #[cfg(headless)]
        if d.manual_reward == Some(false) {
            continue;
        }
        let mut totals = BTreeMap::<u64, i64>::new();
        let mut contributors = vec![];
        for (c, v, h) in &actors {
            if v.scene != scene
                || h.combat.life <= 0
                || h.feet(1.).distance_squared(d.pos) > CONTRIBUTION_RANGE_SQ
            {
                continue;
            }
            let Some(&(damage, at)) = hits.get(&c.id.0) else {
                continue;
            };
            if now - at > 600 {
                continue;
            }
            let team = book.teams.get(&c.id.0).copied().unwrap_or(c.id.0);
            *totals.entry(team).or_default() += damage;
            contributors.push((c.id, team));
        }
        if let Some((&winner, _)) = totals
            .iter()
            .max_by_key(|(id, sum)| (**sum, std::cmp::Reverse(**id)))
        {
            for (c, v, mut h) in &mut actors {
                if contributors.contains(&(c.id, winner)) {
                    h.combat.kills.push(mob);
                } else if v.scene == scene
                    && h.combat.life > 0
                    && book.teams.get(&c.id.0) == Some(&winner)
                    && h.feet(1.).distance_squared(d.pos) <= PARTY_REWARD_RANGE_SQ
                {
                    h.combat.party_loot.push(mob);
                }
            }
        }
    }
    if now.is_multiple_of(60) {
        book.hits.retain(|_, h| {
            h.retain(|_, (_, at)| now - *at <= 600);
            !h.is_empty()
        });
    }
}
