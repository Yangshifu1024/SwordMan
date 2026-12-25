//! 归燕诀. Travel is committed only after the last tick's incoming attacks.
use crate::{
    character::InnId,
    input::{Actions, Travel},
    movement::Hero,
    scene::Scene,
    town::{SPAWN, Visit},
};
use bevy::prelude::*;

pub const TICKS: u16 = 300;
#[derive(Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Recall {
    pub ticks: u16,
    pub landing: u8,
    start_life: i32,
    #[serde(skip)]
    pub notice: Option<&'static str>,
}

impl InnId {
    pub fn city(self) -> crate::scene::City {
        if self == Self::CLOUD {
            crate::scene::City::Tianque
        } else if self == Self::SNOW {
            crate::scene::City::Beiming
        } else if self == Self::SUN {
            crate::scene::City::Chixia
        } else {
            crate::scene::City::Qingmo
        }
    }
    pub fn destination(self) -> Option<(&'static str, Vec2)> {
        match self {
            Self::SUN => Some(("迎沙客栈", SPAWN)),
            Self::CLOUD => Some(("栖霞客栈", SPAWN)),
            Self::SNOW => Some(("松灯客栈", SPAWN)),
            Self::RAIN => Some(("听雨客栈", SPAWN)),
            #[cfg(test)]
            Self(2) => Some(("测试客栈", vec2(3., 3.))),
            _ => None,
        }
    }
}
pub fn bind(current: &mut InnId, next: InnId, confirmed: bool) -> Result<(), String> {
    if next.destination().is_none() {
        return Err("该客栈暂不可用".into());
    }
    if confirmed {
        *current = next;
    }
    Ok(())
}
fn interrupted(h: &mut Hero) {
    h.recall.ticks = 0;
    h.recall.notice = Some("归燕诀已打断");
}

pub fn unavailable(
    h: &Hero,
    v: &Visit,
    inn: InnId,
    arena: &crate::enemy::Arena,
) -> Option<&'static str> {
    if matches!(v.scene, Scene::Trial(..)) {
        return Some("挑战中请使用回镇");
    }
    if matches!(v.scene, Scene::Court(_)) {
        return Some("演武中无法施展");
    }
    if let Some(pop) = &arena.wild
        && let Some(center) = pop.region.boss_home()
        && (h.feet(1.) - pop.region.origin()).xz().distance(center) < 14.
        && arena.mobs.iter().any(|m| m.kind.is_boss() && m.hp > 0)
    {
        return Some("决战中无法施展");
    }
    if v.reading || v.map {
        return Some("交互中无法施展");
    }
    if h.combat.life <= 0 {
        return Some("已败北");
    }
    if !h.grounded
        || h.velocity.length_squared() > 0.001
        || h.combat.swing.is_some()
        || h.combat.stop > 0
    {
        return Some("请在地面站定");
    }
    let Some((_, p)) = inn.destination() else {
        return Some("客栈暂不可用");
    };
    if v.scene == inn.city().scene() && v.position(h).distance_squared(p) < 0.64 {
        return Some("已在客栈");
    }
    None
}
pub fn command(h: &mut Hero, v: &Visit, inn: InnId, a: &Actions, arena: &crate::enemy::Arena) {
    let request = a.travel == Some(Travel::ReturnToInn);
    let acted = a.jump
        || a.direction != Vec2::ZERO
        || a.medicine
        || a.slots.iter().any(|k| k.pressed || k.held)
        || a.travel.is_some() && !request;
    if h.recall.ticks > 0 {
        if acted || request {
            interrupted(h)
        }
    } else if request && !acted {
        if let Some(reason) = unavailable(h, v, inn, arena) {
            h.recall.notice = Some(reason);
            return;
        }
        h.release_input();
        h.recall.start_life = h.combat.life;
        h.recall.ticks = 1;
    }
}
pub fn finish(h: &mut Hero, v: &mut Visit, inn: InnId) {
    h.recall.landing = h.recall.landing.saturating_sub(1);
    if h.recall.ticks == 0 {
        return;
    }
    if h.combat.life < h.recall.start_life
        || h.combat.invulnerable == 48
        || !h.grounded
        || h.combat.stop > 0
        || h.combat.swing.is_some()
    {
        interrupted(h);
        return;
    }
    if h.recall.ticks < TICKS {
        h.recall.ticks += 1;
        return;
    }
    let Some((name, p)) = inn.destination() else {
        h.recall.ticks = 0;
        h.recall.notice = Some("客栈暂不可用，请稍候再试");
        return;
    };
    *v = Visit::in_city(inn.city());
    h.relocate(Hero::in_city(v.scene, p));
    h.recall.landing = 42;
    h.recall.notice = Some(name);
}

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
