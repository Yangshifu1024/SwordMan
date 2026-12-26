use super::*;
use crate::{
    scene::Region,
    wild::{formation, sites},
};

#[test]
fn the_warning_is_locked_through_half_life_and_each_move_has_a_recovery() {
    for r in Region::ALL {
        let mut m = formation::populate(r)
            .mobs
            .into_iter()
            .find(|m| m.kind.is_leader())
            .unwrap();
        let k = m.kind;
        m.home.as_mut().unwrap().chase = true;
        let mut c = Combat::default();
        let mut names = std::collections::HashSet::new();
        for step in [0, 1, 2, 3, 4] {
            let mut actor = Target {
                id: CharacterId(1),
                pos: m.pos + Vec3::X * 2.,
                combat: &mut c,
            };
            actor.combat.life = 10000;
            m.rest = 0;
            m.vel = Vec3::ZERO;
            m.advance(std::slice::from_mut(&mut actor), Vec2::ZERO);
            assert_eq!(m.hunt.step, step, "{k:?}");
            assert!(names.insert(m.leader_cue()));
            let facing = m.face;
            let warning = (
                m.charge(),
                m.reach(),
                m.threat(),
                m.line_width(),
                m.safe_core(),
                m.drop_zone(),
            );
            if step == 2 {
                m.hit(Strike::Plunge, actor.pos, Vec2::X, m.max / 2 + 1, false);
                assert!(m.leader_phase());
            }
            actor.pos.y = 3.;
            for _ in 0..warning.0 {
                assert_eq!(m.face, facing);
                assert_eq!(
                    (
                        m.charge(),
                        m.reach(),
                        m.threat(),
                        m.line_width(),
                        m.safe_core(),
                        m.drop_zone()
                    ),
                    warning
                );
                m.advance(std::slice::from_mut(&mut actor), Vec2::ZERO);
            }
            assert_eq!(m.windup, 0);
            assert!(m.rest > 0 && m.slash > 0, "{k:?} {step}");
            assert_eq!(
                actor.combat.life,
                10000,
                "jump over {k:?} {}",
                m.leader_cue()
            );
        }
    }
}

#[test]
fn abandoning_a_den_resets_only_a_live_leader_and_never_rerolls_a_death() {
    for r in Region::ALL {
        let mut a = formation::populate(r);
        let i = a.mobs.iter().position(|m| m.kind.is_leader()).unwrap();
        let mut c = Combat::default();
        let den = sites::leader(r);
        let mut target = Target {
            id: CharacterId(1),
            pos: r.origin() + vec3(den.x + 1., 0., den.y),
            combat: &mut c,
        };
        let pop = a.wild.as_mut().unwrap();
        pop.prepare(&mut a.mobs, std::slice::from_ref(&target));
        let m = &mut a.mobs[i];
        assert!(m.can_target(target.pos));
        let id = m.id();
        m.hp = 1;
        m.windup = 20;
        target.pos += Vec3::X * 17.;
        pop.prepare(&mut a.mobs, std::slice::from_ref(&target));
        let m = &mut a.mobs[i];
        assert_eq!((m.hp, m.windup, m.id()), (m.max, 0, id));
        m.hit(Strike::Heavy, target.pos, Vec2::X, m.max, false);
        let wait = m.home.unwrap().wait;
        assert!((180 * 60..=300 * 60).contains(&wait));
        if let Some(b) = a.mobs.iter_mut().find(|b| b.kind.is_boss()) {
            b.hp = 0;
            assert!(a.reset_boss());
            assert!(!a.reset_boss());
        }
        assert_eq!(a.mobs[i].home.unwrap().wait, wait);
        a.vacant_tick();
        assert_eq!(a.mobs[i].home.unwrap().wait, wait - 1);
        a.mobs[i].home.as_mut().unwrap().wait = 1;
        target.pos = a.mobs[i].pos;
        a.wild.as_mut().unwrap().prepare(&mut a.mobs, &[target]);
        assert_eq!(a.mobs[i].hp, 0);
        for _ in 0..60 {
            a.vacant_tick();
        }
        assert_ne!(a.mobs[i].id(), id);
        assert_eq!(a.mobs[i].hp, a.mobs[i].max);
    }
}
