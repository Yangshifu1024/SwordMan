use super::*;
use crate::{scene::Region, wild::Kind};
use std::{hint::black_box, time::Instant};

// Keep the previous life-ID lookup as an independent oracle.
fn linear<'a>(mobs: &'a [Demon], kills: &[MobId]) -> impl Iterator<Item = &'a Demon> {
    kills
        .iter()
        .filter_map(|id| mobs.iter().find(|m| m.id() == *id && m.hp == 0))
}

fn crowd(n: usize) -> Vec<Demon> {
    (0..n)
        .map(|i| {
            let mut mob = Demon::new(i as f32, 0., 1, 0);
            mob.kind = [Kind::Fox, Kind::Bandit, Kind::Iron][i % 3];
            mob.level = (i % 15 + 1) as u16;
            mob.hp = 0;
            mob
        })
        .collect()
}

fn rewards<'a>(
    deaths: impl Iterator<Item = &'a Demon>,
) -> (Vec<(MobId, Vec<Stack>)>, Bag, Progress, Quests) {
    let mut bag = Bag::default();
    let mut p = Progress::default();
    let mut q = Quests::default();
    q.refresh(1);
    let drops = deaths
        .map(|m| {
            let rank = m.kind.rank();
            q.kill(Region::Chama, m.kind);
            let stacks = bag.field_loot(rank, m.level);
            if p.gain(rank.experience(m.level)) > 0 {
                q.refresh(p.level);
            }
            (m.id(), stacks)
        })
        .collect();
    (drops, bag, p, q)
}

#[test]
fn ordered_and_reordered_deaths_keep_life_ids_drop_rolls_and_credit_order() {
    let mut mobs = crowd(257);
    let mut kills: Vec<_> = mobs.iter().map(Demon::id).collect();
    let check = |mobs: &[Demon], ids: &[MobId]| {
        assert_eq!(rewards(fallen(mobs, ids)), rewards(linear(mobs, ids)));
    };
    check(&mobs, &[]);
    check(&mobs, &kills);
    // A dash can hit its endpoint after a target with a higher slot.
    kills.swap(255, 256);
    check(&mobs, &kills);
    mobs.reverse();
    check(&mobs, &kills);
    mobs.rotate_left(73);
    // Both a live target and a new life in the same slot are ineligible.
    mobs[42].hp = 1;
    mobs[110] = crowd(1).pop().unwrap();
    check(&mobs, &kills);
    check(&mobs, &kills[100..106]);
    check(&[], &kills);
    assert_eq!(fallen(&mobs, &kills).count(), kills.len() - 2);
}

#[test]
fn batched_pickup_preserves_last_four_lines_and_the_full_inventory() {
    for count in 0..=17 {
        let mut actual = Journal::default();
        let mut reference = Journal::default();
        let mut bag = Bag::default();
        let mut expected = Bag::default();
        for j in [&mut actual, &mut reference] {
            j.note("经验".into());
            j.note("新任务".into());
        }
        for i in 1..=count {
            let item = if i % 3 == 0 { Item::Sand } else { Item::Gold };
            let mut stack = Stack::new(item, i);
            actual.scatter(Scene::Town, Vec3::ZERO, vec![stack]);
            let accepted = expected.pickup(&mut stack, false);
            reference.note(format!("{}  +{}", item.name(), accepted));
        }
        let credited = actual.pickup(
            &mut bag,
            &mut Quests::default(),
            Scene::Town,
            Vec3::ZERO,
            false,
        );
        assert_eq!(actual.lines, reference.lines);
        assert!(actual.drops.is_empty());
        assert_eq!(bag, expected);
        assert_eq!(
            credited,
            Pickup {
                gold: bag.gold,
                sand: u64::from(bag.count(Item::Sand)),
                overflow: false,
            }
        );
    }
}

// Compare identical lookup work only. No rendering, movement or reward RNG.
#[test]
#[ignore = "Release-only microbenchmark, not in-game capacity"]
fn lookup_cost() {
    fn checksum<'a>(resolved: impl Iterator<Item = &'a Demon>) -> u64 {
        resolved.fold(0u64, |sum, m| {
            sum.wrapping_mul(31)
                .wrapping_add(u64::from(m.pos.x.to_bits()))
        })
    }
    for (size, repeats) in [(93, 2_000), (2048, 16), (8192, 2)] {
        let mobs = crowd(size);
        let mut kills: Vec<_> = mobs.iter().map(Demon::id).collect();
        for case in ["ordered", "reversed", "sparse"] {
            match case {
                "reversed" => kills.reverse(),
                "sparse" => {
                    kills.truncate(4);
                    kills.reverse();
                }
                _ => {}
            }
            let old = || checksum(linear(black_box(&mobs), black_box(&kills)));
            let new = || checksum(fallen(black_box(&mobs), black_box(&kills)));
            assert_eq!(old(), new());
            let time = |run: &dyn Fn() -> u64| {
                let start = Instant::now();
                for _ in 0..repeats {
                    black_box(run());
                }
                start.elapsed().as_secs_f64() * 1e9 / repeats as f64
            };
            let (before, after) = (time(&old), time(&new));
            println!(
                "headless loot-lookup case={case} mobs={size} kills={} repeats={repeats} old_ns={before:.1} new_ns={after:.1} ratio={:.2}",
                kills.len(),
                before / after
            );
        }
    }
}
