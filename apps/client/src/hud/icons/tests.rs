use super::*;

#[test]
fn both_stances_and_every_breakthrough_change_the_visible_art() {
    for slot in [0, 1, 2, 6, 7] {
        let mut seen = std::collections::BTreeSet::new();
        let mut previous = None::<Vec<u8>>;
        for tier in 0..7 {
            let pixels = emblem(slot, tier).data.unwrap();
            assert_eq!(pixels.len(), SIDE * SIDE * 4);
            assert_eq!(
                [pixels[3], pixels[SIDE * 4 - 1], pixels[pixels.len() - 1]],
                [0; 3]
            );
            if let Some(last) = previous {
                // A small rank pip does not constitute a new technique.
                let changed = last
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(pixels.as_chunks::<4>().0)
                    .filter(|(a, b)| {
                        a.iter()
                            .zip(b.iter())
                            .map(|(x, y)| u16::from(x.abs_diff(*y)))
                            .sum::<u16>()
                            > 80
                    })
                    .count();
                assert!(
                    changed > SIDE * SIDE / 12,
                    "slot {slot} tier {tier} barely changed"
                );
            }
            if slot >= 6 {
                assert!(emblem(slot - 6, tier).data.unwrap() != pixels);
            }
            assert!(seen.insert(pixels.clone()));
            previous = Some(pixels);
        }
    }
}

#[test]
fn utility_art_is_stable_and_each_quick_item_is_distinct() {
    for slot in [3, 4, 5] {
        assert!(emblem(slot, 0).data == emblem(slot, 6).data);
    }
    let all: std::collections::BTreeSet<_> = Item::MEDICINES
        .into_iter()
        .map(|item| medicine(item).data.unwrap())
        .collect();
    assert_eq!(all.len(), Item::MEDICINES.len());
}

#[test]
fn character_icons_are_valid_and_distinct_per_school() {
    use crate::character::School;

    let schools = [School::Swordsman, School::Archer, School::Umbrella];
    let images: Vec<_> = schools
        .into_iter()
        .map(|school| character_icon(school).data.unwrap())
        .collect();
    for pixels in &images {
        assert_eq!(pixels.len(), SIDE * SIDE * 4);
        assert_eq!(
            [pixels[3], pixels[SIDE * 4 - 1], pixels[pixels.len() - 1]],
            [0; 3]
        );
    }
    for (i, left) in images.iter().enumerate() {
        for (j, right) in images.iter().enumerate().skip(i + 1) {
            let changed = left
                .as_chunks::<4>()
                .0
                .iter()
                .zip(right.as_chunks::<4>().0)
                .filter(|(a, b)| {
                    a.iter()
                        .zip(b.iter())
                        .map(|(x, y)| u16::from(x.abs_diff(*y)))
                        .sum::<u16>()
                        > 80
                })
                .count();
            assert!(
                changed > SIDE * SIDE / 12,
                "schools {:?} and {:?} icons barely differ ({changed} px)",
                schools[i],
                schools[j]
            );
        }
    }
}
