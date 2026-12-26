use super::*;

#[test]
fn bind_confirm_cancel_save_and_damage_on_the_last_tick() {
    let mut inn = InnId::RAIN;
    bind(&mut inn, InnId(2), false).unwrap();
    assert_eq!(inn, InnId::RAIN);
    bind(&mut inn, InnId(2), true).unwrap();
    let inn: InnId = serde_json::from_slice(&serde_json::to_vec(&inn).unwrap()).unwrap();
    for damage in [true, false] {
        let mut h = Hero::in_town(SPAWN);
        h.combat.life = 78;
        let mut v = Visit::start();
        command(
            &mut h,
            &v,
            inn,
            &Actions {
                travel: Some(Travel::ReturnToInn),
                ..default()
            },
            &crate::enemy::Arena::default(),
        );
        for _ in 0..299 {
            finish(&mut h, &mut v, inn);
        }
        assert_eq!(Visit::local(&h), SPAWN);
        if damage {
            h.combat.hurt(4);
        }
        finish(&mut h, &mut v, inn);
        assert_eq!(h.recall.ticks, 0);
        assert_eq!(Visit::local(&h), if damage { SPAWN } else { vec2(3., 3.) });
        if !damage {
            assert_eq!(h.combat.life, 78);
        }
        finish(&mut h, &mut v, inn);
        assert_eq!(h.placement, u64::from(!damage));
    }
}

#[test]
fn defeated_boss_releases_recall_until_a_rematch_starts() {
    use crate::{
        enemy::Arena,
        scene::Region::{Gorge, Sun},
        wild::Kind,
    };
    for (r, kind, level) in [(Gorge, Kind::Boss, 50), (Sun, Kind::SunLord, 100)] {
        let mut arena = Arena::wild(r);
        let v = Visit {
            scene: Scene::Field(r),
            ..default()
        };
        let center = r.boss_home().unwrap();
        let h = Hero::field(r, center);
        assert_eq!(
            unavailable(&h, &v, InnId::RAIN, &arena),
            Some("决战中无法施展")
        );
        assert!(!arena.reset_boss());
        let boss = arena.mobs.iter_mut().find(|m| m.kind == kind).unwrap();
        let id = boss.id();
        boss.hp = 0;
        for _ in 0..1800 {
            arena.vacant_tick();
        }
        assert_eq!(unavailable(&h, &v, InnId::RAIN, &arena), None);
        assert!(arena.reset_boss());
        let boss = arena.mobs.iter().find(|m| m.kind == kind).unwrap();
        assert_ne!(id, boss.id());
        assert_eq!(boss.level, level);
        assert_eq!(boss.hp, boss.max);
        assert_eq!((boss.pos - r.origin()).xz(), center);
        assert!(unavailable(&h, &v, InnId::RAIN, &arena).is_some());
    }
}
