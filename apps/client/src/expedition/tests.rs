use super::*;

#[test]
fn landmark_scripts_start_on_walkable_ground_and_leave_time_for_capture() {
    for tour in [
        RIDGE,
        MARSH,
        INK_GORGE,
        RED_CANYON,
        DUNE_ROAD,
        SUN_COURT,
        SKY,
        north::TOUR,
    ] {
        let first_field = tour.cuts.first().unwrap().0;
        assert_eq!(
            first_field,
            if tour.cuts[0].1 == Frost {
                north::FIRST_FIELD
            } else if tour.cuts[0].1 == Skyway {
                38
            } else {
                1
            }
        );
        for &(_, r, x, z, level) in tour.cuts {
            // A zero-height footbridge is walkable, but deliberately not
            // a valid enemy spawn. Elevated decks are reached by walking.
            let point = vec2(x, z);
            assert!(
                r.walkable(point) && crate::terrain::height(r, point) == 0.,
                "{r:?}: {x}, {z}"
            );
            let (min, max) = r.levels();
            assert!((min..=max).contains(&level));
        }
        assert!(tour.shots.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for &(frame, _) in tour.shots {
            if frame < first_field {
                continue;
            }
            let cut = tour.cuts.iter().rev().find(|cut| cut.0 <= frame).unwrap();
            assert!(frame >= cut.0 + 5);
        }
    }
}
