use super::*;

#[test]
fn registered_attacks_match_their_ground_telegraph_and_role() {
    use crate::{enemy::Arena, scene::Region};
    for (index, k) in Kind::FIELD.into_iter().enumerate() {
        assert_eq!(k as usize, index + 1);
        assert!(!k.name().is_empty());
        let mut d = Demon::new(0., 0., 100, 0);
        d.kind = k;
        for overhead in [false, true] {
            d.overhead = overhead;
            let spec = d.attack();
            assert!(spec.reach > 0. && spec.charge > 0 && spec.recovery > 0);
            assert_eq!(
                spec.projectile,
                matches!(
                    k,
                    Archer
                        | ReedBow
                        | InkSpirit
                        | CliffDart
                        | Blowgun
                        | SunMirror
                        | Needler
                        | Netter
                        | Riveter
                        | FlagGuard
                        | BellCaster
                        | StoneSlinger
                        | SwordBox
                        | Reflection
                )
            );
            match spec.area {
                Area::Ring(inner) | Area::Drop(inner) => assert!(inner > 0. && inner < spec.reach),
                Area::Sector(a) => {
                    assert_eq!(d.threat(), a);
                    assert_eq!(d.line_width(), None);
                }
                Area::Lane(w) => {
                    assert!(w > 0.);
                    assert_eq!(d.line_width(), Some(w));
                }
            }
        }
    }
    for (r, required) in [
        (Region::Pine, [Tusk, Charcoal, AxeChief]),
        (Region::Reed, [Hook, ReedBow, Claw]),
        (Region::Gorge, [InkHound, Stele, InkSpirit]),
        (Region::Sun, [BronzeGuard, SunMirror, SealKeeper]),
        (Region::Dunes, [SandRam, Blowgun, DuneChief]),
        (Region::Canyon, [CliffBlade, CliffDart, CliffChief]),
    ] {
        let a = Arena::wild(r);
        for k in required {
            assert!(a.mobs.iter().any(|m| m.kind == k), "{r:?} {k:?}");
        }
    }
}
