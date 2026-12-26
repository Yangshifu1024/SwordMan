use super::*;
use crate::character::{Character, CharacterId, School, WeaponId};
use crate::progression::Progress;
fn embroidery() -> App {
    let mut app = world();
    let e = local_entity(&app);
    let school = School::Embroiderer;
    app.world_mut().entity_mut(e).insert((
        Character::new(school, CharacterId(1), "千丝", WeaponId(1)),
        Progress {
            school,
            ..default()
        },
        Hero::default(),
    ));
    arena_mut(&mut app).mobs = demo::thread_targets();
    app
}
#[test]
fn embroiderer_demo_three_or_four_and_exact_steps() {
    for moving in [true, false] {
        let mut app = embroidery();
        let mut hits = vec![];
        for i in 0..=if moving { 65 } else { 49 } {
            if i == 36 {
                arena_mut(&mut app).mobs.push(demo::fourth_guard());
            }
            advance(
                &mut app,
                1,
                match (i, moving) {
                    (0..=39, _) => &[KeyJ],
                    (42, true) => &[KeyS, KeyD, KeyK],
                    (42, false) | (58, true) => &[KeyL],
                    _ => &[],
                },
            );
            let c = &hero(&app).combat;
            if !c.damage_log.is_empty() {
                hits.push((i, c.damage_log.len()));
            }
        }
        let s = hero(&app).combat.silk.as_ref().unwrap();
        assert!(s.pins.is_empty());
        assert_eq!(
            hits,
            if moving {
                vec![(6, 1), (18, 1), (33, 1), (57, 4), (65, 4)]
            } else {
                vec![(6, 1), (18, 1), (33, 1), (49, 3)]
            }
        );
        assert_eq!(s.flower.is_some(), moving);
    }
}
#[test]
fn embroiderer_death_expiry_and_empty_cast() {
    let mut app = embroidery();
    advance(&mut app, 1, &[KeyL]);
    assert_eq!(hero(&app).combat.cooldown[2], 0);
    advance(&mut app, 10, &[KeyJ]);
    assert_eq!(hero(&app).combat.silk.as_ref().unwrap().pins.len(), 1);
    advance(&mut app, 181, &[]);
    assert!(hero(&app).combat.silk.as_ref().unwrap().pins.is_empty());
    let e = local_entity(&app);
    let mut h = app.world_mut().get_mut::<Hero>(e).unwrap();
    h.combat.hurt(9999);
    assert!(h.combat.silk.is_none());
}
