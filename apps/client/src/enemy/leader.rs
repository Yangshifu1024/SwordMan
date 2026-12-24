//! A field leader commits a move at wind-up. The same immutable move drives
//! warning, damage and recovery, including the hit that crosses half life.
use super::*;
use crate::wild::{
    Kind::*,
    species::{Area::*, Attack},
};

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Hunt {
    phase: bool,
    cursor: u8,
    step: u8,
}

impl Demon {
    pub(crate) fn leader_phase(&self) -> bool {
        self.hp * 2 <= self.max
    }

    pub(super) fn plan_leader(&mut self) {
        let phase = self.leader_phase();
        let h = &mut self.hunt;
        if phase != h.phase {
            h.phase = phase;
            h.cursor = 0;
        }
        // Start the second phase with the signature pair. Each follow-up
        // aims afresh and has a full warning, even when the first blow misses.
        let order: &[u8] = if phase { &[3, 4, 1, 0, 2] } else { &[0, 1, 2] };
        h.step = order[h.cursor as usize % order.len()];
    }
    pub(super) fn commit_leader(&mut self) {
        self.hunt.cursor = self.hunt.cursor.wrapping_add(1);
        self.overhead = self.charge() >= 48;
        if matches!(self.kind, FloodDragon | FrostSword) && self.hunt.step >= 3 {
            self.face =
                Vec2::from_angle(if self.hunt.step == 3 { 0.18 } else { -0.18 }).rotate(self.face);
        }
    }
    pub(crate) fn leader_attack(&self) -> Attack {
        let slash = |a, r, t| Attack::new(Sector(a), r, t, 45);
        let rush = |w, r, t| Attack::new(Lane(w), r, t, 53);
        let wave = |core, r, t| Attack::new(Ring(core), r, t, 66);
        let slam = |r, t| Attack::new(Drop(r), 6.6, t, 59);
        let shot = |w, r, t| Attack {
            projectile: true,
            ..rush(w, r, t)
        };
        let mut a = match self.kind {
            MoonWolf => [
                rush(0.82, 4.6, 34),
                slash(232., 3.1, 29),
                wave(1.55, 5.7, 64),
                rush(0.97, 5.1, 75),
                rush(0.82, 4.8, 32),
            ],
            RockBoar => [
                rush(1., 5.3, 42),
                slash(118., 3.2, 31),
                wave(1.9, 6., 70),
                rush(1.15, 6.2, 82),
                rush(1., 5.9, 38),
            ],
            FloodDragon => [
                wave(1.65, 5.7, 66),
                shot(0.56, 8.3, 33),
                rush(0.94, 4.7, 34),
                shot(1.22, 7.8, 77),
                shot(1.22, 7.8, 40),
            ],
            InkApe => [
                slash(122., 3.6, 51),
                wave(1.7, 5.9, 68),
                slam(1.65, 59),
                slam(2.24, 76),
                slam(2., 53),
            ],
            RedBlade => [
                slash(156., 3.6, 30),
                slash(320., 3.25, 52),
                rush(0.82, 5.2, 34),
                slash(192., 3.7, 74),
                slash(136., 3.95, 25),
            ],
            SandScorpion => [
                slash(124., 3.5, 33),
                shot(0.42, 7.9, 31),
                slam(1.98, 63),
                wave(2.2, 6.75, 82),
                wave(1.45, 5.4, 64),
            ],
            SunLion => [
                slash(144., 3.3, 29),
                rush(1., 4.92, 40),
                shot(1.14, 7.2, 55),
                slash(360., 4.1, 76),
                wave(2.36, 6.85, 66),
            ],
            SnowBear => [
                slash(152., 3.56, 49),
                rush(1.1, 4.8, 42),
                wave(1.86, 5.85, 69),
                slash(174., 3.82, 73),
                slash(194., 3.6, 24),
            ],
            IceTurtle => [
                rush(1.22, 4.25, 44),
                shot(0.8, 7.4, 42),
                slash(360., 3.92, 61),
                wave(2.08, 6.6, 83),
                slash(360., 3.6, 50),
            ],
            IronGiant => [
                slam(1.65, 54),
                slash(182., 3.75, 33),
                shot(1.22, 6.75, 62),
                slash(126., 3.62, 74),
                slam(1.94, 50),
            ],
            SnowApe => [
                slash(227., 4.1, 30),
                slam(1.77, 55),
                rush(0.68, 5.32, 35),
                slash(192., 4.2, 76),
                rush(0.77, 5.6, 31),
            ],
            FrostSword => [
                slash(153., 3.8, 25),
                rush(0.72, 5.65, 31),
                slam(2.1, 61),
                shot(1.26, 7.8, 74),
                slam(2.38, 49),
            ],
            CloudEagle => [
                rush(0.71, 5.1, 39),
                slam(1.53, 53),
                slash(208., 3.2, 41),
                wave(2.25, 6., 73),
                rush(0.93, 5.6, 43),
            ],
            AstralDrake => [
                slash(155., 3.6, 43),
                rush(0.82, 5.24, 37),
                wave(2.1, 6., 72),
                slam(2.03, 63),
                slash(235., 3.8, 44),
            ],
            SwordGhost => [
                slash(214., 3.28, 42),
                shot(0.73, 7.53, 47),
                slam(1.6, 46),
                rush(0.72, 5.7, 59),
                wave(1.83, 6., 61),
            ],
            Censor => [
                slam(1.81, 54),
                slash(162., 3.4, 49),
                rush(0.95, 5., 42),
                wave(1.74, crate::court::geometry::mm(6280), 68),
                slam(2.12, 48),
            ],
            SunCrane => [
                wave(1.98, 6.15, 57),
                shot(0.76, 7.91, 49),
                rush(1., 5., 44),
                slash(222., 3.9, 45),
                wave(2.3, 6.78, 64),
            ],
            _ => unreachable!("only field leaders have a hunt pattern"),
        }[self.hunt.step as usize];
        if self.hunt.step == 3 {
            a.recovery = 14;
        }
        a.braced()
    }
    pub(super) fn charges_forward(&self) -> bool {
        self.kind.is_leader() && self.line_width().is_some() && !self.attack().projectile
    }
    pub(crate) fn shielding(&self) -> bool {
        self.kind == IceTurtle && self.hunt.step == 3 && (self.windup > 0 || self.slash > 0)
    }
    // Reform at the den once all targets leave. This also clears a locked
    // attack on a departing player, but never revives a defeated leader.
    pub(crate) fn disengage(&mut self) {
        let Some(mut home) = self.home else { return };
        home.chase = false;
        let pos = home.destination();
        self.pos = vec3(pos.x, 0.003, pos.y);
        self.previous = self.pos;
        self.home = Some(home);
        self.hp = self.max;
        self.windup = 0;
        self.windup_target = None;
        self.slash = 0;
        self.flash = 0;
        self.number_time = 0;
        self.vel = Vec3::ZERO;
        self.grounded = true;
        self.rest = 18;
        self.hunt = default();
    }
}

impl Demon {
    pub(crate) fn leader_cue(&self) -> &'static str {
        let names = match self.kind {
            MoonWolf => ["裂风扑", "回身扫", "啸月", "残月连袭", "残月追扑"],
            RockBoar => ["撼山冲", "掀土", "震地", "狂奔", "折返冲撞"],
            FloodDragon => ["卷潮", "水箭", "破浪", "翻江", "交错水浪"],
            InkApe => ["碎碑", "墨震", "投石", "墨化", "二次震击"],
            RedBlade => ["断崖斩", "旋沙刀", "踏石追风", "狂刀式", "狂刀二式"],
            SandScorpion => ["双钳合击", "穿沙刺", "潜沙破土", "沙暴", "环形沙浪"],
            SunLion => ["铜爪", "日轮扑", "赤曜吐息", "开轮", "日辉环"],
            SnowBear => ["熊掌裂地", "抱山扑", "雪崩震击", "暴怒连掌", "裂雪掌"],
            IceTurtle => ["寒甲冲", "冰棱喷射", "旋甲扫", "玄冰护体", "回旋扫"],
            IronGiant => ["重锤落", "铁钳横扫", "炉火喷涌", "过载连击", "熔铁落锤"],
            SnowApe => ["横扫千军", "跃山棍", "回马棍", "踏雪连环", "折身追棍"],
            FrostSword => ["寒锋斩", "逐影刺", "剑阵落", "万刃归匣", "开匣变阵"],
            CloudEagle => ["掠空", "落羽", "展翅", "卷云", "破霄"],
            AstralDrake => ["摆尾", "穿星", "环月", "星落", "回翼"],
            SwordGhost => ["扫墓", "御剑", "剑坠", "逐风", "剑潮"],
            Censor => ["落印", "鸣堂", "奔雷", "戒环", "惊木"],
            SunCrane => ["天光", "鹤唳", "飞渡", "振翅", "日轮"],
            _ => return "",
        };
        names[self.hunt.step as usize]
    }
}

#[cfg(test)]
mod tests {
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
}
