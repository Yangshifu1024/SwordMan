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

pub(crate) fn in_boss_fight(h: &Hero, arena: &crate::enemy::Arena) -> bool {
    let Some(region) = arena.wild.as_ref().map(|pop| pop.region) else {
        return false;
    };
    region
        .boss_home()
        .is_some_and(|center| (h.feet(1.) - region.origin()).xz().distance(center) < 14.)
        && arena.mobs.iter().any(|m| m.kind.is_boss() && m.hp > 0)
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
    if in_boss_fight(h, arena) {
        return Some("决战中无法施展");
    }
    if v.reading || v.map {
        return Some("交互中无法施展");
    }
    if h.combat.life <= 0 {
        return Some("已败北");
    }
    if !h.grounded || h.velocity.length_squared() > 0.001 || h.combat.busy() || h.combat.stop > 0 {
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
        || h.combat.busy()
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

#[cfg(test)]
mod tests;
