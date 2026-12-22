//! Each swing freezes its form and its caster's stats at the time of activation.
use crate::{
    combat::{HANG, Strike, in_sector},
    progression::{Progress, Stats},
};
use bevy::prelude::*;

pub const PATH_HALF_WIDTH: f32 = 0.62;
pub const DASH_END: u8 = 11;

#[derive(Debug, Clone, Copy)]
pub struct Skill {
    pub name: &'static str,
    pub effect: &'static str,
    pub tier: usize,
    pub reach: f32,
    pub degrees: f32,
    pub distance: f32,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Control {
    pub pull: Vec2,
    pub stagger: u8,
    pub slow: u8,
    pub weaken: u8,
    pub hang: u8,
    pub interrupt: bool,
    pub slam: bool,
}

const CHAIN: [(&str, &str, f32, f32); 7] = [
    ("连斩", "三斩挑飞，空中追斩", 120., 1.),
    ("拂柳三叠", "第二刀聚拢敌人", 130., 1.05),
    ("回澜剑", "首刀也能聚拢敌人", 140., 1.10),
    ("游龙出水", "挑飞高度趋于一致", 150., 1.15),
    ("风卷流云", "空中第二刀聚拢敌人", 160., 1.20),
    ("天河倒悬", "空中终斩延长悬停", 170., 1.25),
    ("万川归海", "空中终斩将敌人聚至脚下", 180., 1.30),
];

const HEAVY: [(&str, &str, f32, f32, f32); 7] = [
    ("重劈", "举剑劈下，震地击飞", 140., 2.37, 3.6),
    ("裂石斩", "剑锋正中与震地内圈增伤", 145., 2.50, 4.0),
    ("断崖式", "重击与震地外圈使敌人踉跄", 150., 2.65, 4.4),
    ("撼岳斩", "砸落浮空目标，震地追加坠伤", 155., 2.80, 4.8),
    ("崩山劲", "重击与震地内圈降低护体", 160., 2.95, 5.2),
    ("地裂天惊", "裂纹使敌人减速", 170., 3.10, 5.6),
    ("一剑开山", "命中正中时全范围增伤", 180., 3.30, 6.0),
];

const DASH: [(&str, &str, f32, f32, f32); 7] = [
    ("突进", "突进下劈", 86., 2.42, 1.2),
    ("追风步", "剑锋斩中沿途敌人", 90., 2.50, 1.5),
    ("穿林斩", "沿途敌人短暂硬直", 96., 2.60, 1.8),
    ("飞燕掠水", "沿途敌人聚向中线", 102., 2.70, 2.1),
    ("逐电式", "终点斩打断蓄力", 108., 2.80, 2.4),
    ("奔雷破阵", "终点斩使正面敌人失衡", 114., 2.90, 2.7),
    ("长虹贯日", "沿途敌人被带向终点", 120., 3.00, 3.0),
];

impl Strike {
    pub fn slot(self) -> usize {
        match self {
            Self::Heavy | Self::Plunge => 1,
            Self::Dash => 2,
            _ => 0,
        }
    }

    pub fn skill(self, p: &Progress) -> Skill {
        let tier = p.tier();
        let stats = p.stats();
        let (name, effect, degrees, reach, distance) = match self {
            Self::Heavy | Self::Plunge => {
                let (name, effect, angle, radius, wave) = HEAVY[tier];
                if self == Self::Plunge {
                    (name, effect, 360., wave * stats.wave, 0.)
                } else {
                    (name, effect, angle, radius * stats.reach, 0.)
                }
            }
            Self::Dash => {
                let (name, effect, angle, radius, distance) = DASH[tier];
                (
                    name,
                    effect,
                    angle,
                    radius * stats.reach,
                    distance * stats.dash,
                )
            }
            _ => {
                let (name, effect, angle, scale) = CHAIN[tier];
                (
                    name,
                    effect,
                    angle,
                    self.data().reach * scale * stats.reach,
                    0.,
                )
            }
        };
        let degrees = if tier == 0 {
            self.data().degrees
        } else {
            degrees
        };
        Skill {
            name,
            effect,
            tier,
            reach,
            degrees,
            distance,
        }
    }
}

/// A finite straight attack. The actual swept segment can stop short at a wall.
pub fn in_line(delta: Vec2, travel: Vec2, half_width: f32) -> bool {
    let length = travel.length();
    if length <= f32::EPSILON {
        return false;
    }
    let along = travel / length;
    (0. ..=length).contains(&delta.dot(along)) && delta.perp_dot(along).abs() <= half_width
}

impl Skill {
    pub fn center(self, kind: Strike, delta: Vec2, facing: Vec2) -> bool {
        if kind == Strike::Plunge {
            delta.length() <= self.reach * 0.5
        } else {
            in_sector(delta, facing, self.reach, 36.)
        }
    }

    pub fn bonus(self, kind: Strike, central: bool, airborne: bool) -> f32 {
        let mut bonus = 1.;
        if matches!(kind, Strike::Heavy | Strike::Plunge) && self.tier >= 1 && central {
            bonus += 0.25;
        }
        if kind == Strike::Plunge && self.tier >= 3 && airborne {
            bonus += 0.25;
        }
        bonus
    }

    pub fn control(self, kind: Strike, delta: Vec2, facing: Vec2, airborne: bool) -> Control {
        let mut c = Control::default();
        let central = self.center(kind, delta, facing);
        let tier = self.tier;
        match kind {
            Strike::Return if tier >= 1 => c.pull = toward_line(delta, facing),
            Strike::Light if tier >= 2 => c.pull = toward_line(delta, facing),
            Strike::Air2 if tier >= 4 => c.pull = toward_line(delta, facing),
            Strike::Air3 if tier >= 5 => {
                c.hang = HANG + 10;
                if tier >= 6 {
                    c.pull = -delta * 0.7;
                }
            }
            Strike::Heavy | Strike::Plunge => {
                let heavy = kind == Strike::Heavy;
                if tier >= 2 && (heavy || !central) {
                    c.stagger = 32;
                }
                c.slam = tier >= 3 && heavy && airborne;
                if tier >= 4 && (heavy || central) {
                    c.weaken = 120;
                }
                if tier >= 5 {
                    c.slow = 90;
                }
            }
            Strike::Dash => {
                c.interrupt = tier >= 4;
                if tier >= 5 && central {
                    c.stagger = 36;
                }
            }
            _ => {}
        }
        c
    }

    pub fn path_finish(self, delta: Vec2, facing: Vec2) -> Control {
        let mut pull = toward_line(delta, facing);
        if self.tier >= 6 {
            pull -= facing * delta.dot(facing).min(0.) * 0.8;
        }
        Control { pull, ..default() }
    }
}

fn toward_line(delta: Vec2, facing: Vec2) -> Vec2 {
    (facing * delta.dot(facing) - delta) * 0.42
}

impl Stats {
    pub fn damage(self, kind: Strike, armor: i32, chain: u16, bonus: f32, crit: bool) -> i32 {
        let skill = match kind {
            Strike::Dash => self.dash,
            Strike::Plunge => self.wave,
            _ => 1.,
        };
        let defense = armor.max(0) as f32 * (1. - self.penetration);
        let raw = kind.data().damage as f32 * self.attack as f32 / 20.;
        let scale =
            self.chain_multiplier(chain) * skill * bonus * if crit { self.crit_damage } else { 1. };
        (raw * scale * 100. / (100. + defense)).round().max(1.) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        combat::{COOLDOWN, Combat},
        enemy::Demon,
        input::SlotInput,
        movement::Hero,
    };
    use Strike::*;

    fn at(level: u16) -> Progress {
        Progress { level, ..default() }
    }

    fn press(c: &mut Combat, kind: Strike) {
        let mut input = [SlotInput::default(); 3];
        input[kind.slot()].pressed = true;
        c.read(input, kind == Plunge, [Light, Heavy, Dash]);
    }

    fn start(p: &Progress, kind: Strike) -> Hero {
        let mut h = Hero::default();
        press(&mut h.combat, kind);
        h.combat.begin(kind == Plunge, p, false);
        assert_eq!(h.combat.swing.as_ref().unwrap().kind, kind);
        h
    }

    fn sweep(p: &Progress, kind: Strike, mobs: &mut [Demon]) {
        let mut h = start(p, kind);
        for _ in 0..kind.data().end {
            h.resolve(mobs);
        }
    }

    #[test]
    fn all_six_milestones_change_names_and_the_actual_hit_boundaries() {
        for level in (30..=180).step_by(30) {
            let (before, after) = (at(level - 1), at(level));
            for kind in [Light, Heavy, Plunge, Dash] {
                let old = kind.skill(&before);
                let new = kind.skill(&after);
                assert_ne!(old.name, new.name);
                assert_ne!(old.effect, new.effect);
                let radius = (old.reach + new.reach) / 2.;
                let angle = ((old.degrees + new.degrees) * 0.25).to_radians();
                for (p, hit) in [(&before, false), (&after, true)] {
                    let mut mobs = [
                        Demon::new(radius, 0., 9999, 0),
                        Demon::new(new.reach + 0.01, 0., 9999, 0),
                        Demon::new(angle.cos(), angle.sin(), 9999, 0),
                    ];
                    sweep(p, kind, &mut mobs);
                    assert_eq!(mobs[0].hp < 9999, hit, "{kind:?} level {}", p.level);
                    assert_eq!(mobs[1].hp, 9999);
                    if kind != Plunge {
                        assert_eq!(mobs[2].hp < 9999, hit);
                    }
                }
                if kind == Dash {
                    assert!(new.distance > old.distance);
                }
            }
        }
        assert_eq!(Plunge.skill(&at(200)).reach, 6.);
    }

    #[test]
    fn independent_startup_cooldowns_do_not_charge_buffered_or_chained_actions() {
        for kind in [Light, Heavy, Plunge, Dash] {
            let p = at(1);
            let mut h = start(&p, kind);
            let mut expected = [0; 3];
            expected[kind.slot()] = COOLDOWN;
            assert_eq!(h.combat.cooldown, expected);
            for _ in 0..29 {
                h.resolve(&mut []);
                h.combat.begin(false, &p, false);
            }
            assert_eq!(h.combat.cooldown[kind.slot()], 1);
            h.combat.begin(false, &p, false);
            assert_eq!(h.combat.cooldown, [0; 3]);
        }

        let mut h = start(&at(1), Light);
        press(&mut h.combat, Light);
        for _ in 0..12 {
            h.resolve(&mut []);
            h.combat.begin(false, &at(1), false);
        }
        assert_eq!(h.combat.swing.as_ref().unwrap().kind, Return);
        assert_eq!(h.combat.cooldown, [18, 0, 0]);
        press(&mut h.combat, Dash);
        h.combat.begin(false, &at(1), false);
        assert_eq!(h.combat.cooldown, [17, 0, 0]);
    }

    #[test]
    fn upgrading_during_a_cut_keeps_its_snapshot_then_uses_the_next_form() {
        let mut p = at(29);
        let mut h = start(&p, Light);
        p.gain(p.needed());
        let mut mobs = [Demon::new(1., 0., 1000, 0), Demon::new(2.3, 0., 1000, 0)];
        press(&mut h.combat, Light);
        for _ in 0..12 {
            h.resolve(&mut mobs);
            h.combat.begin(false, &p, false);
        }
        assert_eq!((mobs[0].damage, mobs[1].damage), (38, 0));
        let next = h.combat.swing.as_ref().unwrap();
        assert_eq!((next.kind, next.skill.tier), (Return, 1));
        for _ in 0..13 {
            h.resolve(&mut mobs);
        }
        assert!(mobs[1].damage > 0);
    }

    #[test]
    fn faster_animation_and_cancel_windows_use_the_same_attack_clock() {
        let mut p = at(50);
        p.qigong[13] = 20;
        let mut h = start(&p, Light);
        let mut mobs = [Demon::new(1., 0., 1000, 0)];
        for _ in 0..7 {
            h.resolve(&mut mobs);
        }
        let s = h.combat.swing.as_ref().unwrap();
        assert_eq!(s.animation_frame(), f32::from(Light.data().start));
        assert_eq!(h.combat.chain, 1);
        for _ in 0..3 {
            h.resolve(&mut mobs);
        }
        assert!(h.combat.can_chain(false));
        assert_eq!(h.combat.chain, 1);
    }

    #[test]
    fn higher_forms_keep_previous_controls_and_share_center_damage_across_the_wave() {
        let mut mobs = [Demon::new(5., 0., 9999, 0), Demon::new(1., 0., 9999, 0)];
        for m in &mut mobs {
            m.armor = 20;
        }
        sweep(&at(180), Plunge, &mut mobs);
        assert_eq!(mobs[0].damage, mobs[1].damage);
        assert!(mobs[0].stagger > 0 && mobs[0].slow > 0);
        assert_eq!((mobs[0].defense(), mobs[1].defense()), (20, 10));
        let side = vec2(1., 1.);
        for (cut, level) in [(Return, 30), (Light, 60), (Air2, 120)] {
            let c = cut.skill(&at(level)).control(cut, side, Vec2::X, false);
            assert!(c.pull.y < 0. && c.pull.x == 0.);
        }
        let c = Air3.skill(&at(180)).control(Air3, side, Vec2::X, true);
        assert!(c.hang > HANG && c.pull.dot(side) < 0.);
        assert!(
            Heavy
                .skill(&at(90))
                .control(Heavy, side, Vec2::X, true)
                .slam
        );
    }

    #[test]
    fn straight_hits_obey_width_and_stop_at_the_actual_travel_endpoint() {
        for i in 0..8 {
            let dir = Vec2::from_angle(std::f32::consts::FRAC_PI_4 * i as f32);
            let travel = dir * 1.5;
            assert!(in_line(dir + dir.perp() * 0.61, travel, PATH_HALF_WIDTH));
            assert!(!in_line(dir + dir.perp() * 0.63, travel, PATH_HALF_WIDTH));
            assert!(!in_line(dir * 1.51, travel, PATH_HALF_WIDTH));
            assert!(!in_line(-dir, travel, PATH_HALF_WIDTH));
        }
        assert!(!in_line(Vec2::ZERO, Vec2::ZERO, PATH_HALF_WIDTH));
    }

    #[test]
    fn wild_kills_credit_each_life_once_and_practice_never_pays_rewards() {
        let mut p = at(50);
        p.qigong[6] = 1;
        for field in [true, false] {
            let mut h = Hero::default();
            h.combat.life = 10;
            press(&mut h.combat, Light);
            h.combat.begin(false, &p, field);
            let mut mobs = [Demon::new(1., 0., 1, 0)];
            for _ in 0..11 {
                h.resolve(&mut mobs);
            }
            if field {
                assert_eq!(h.combat.life, 10 + p.stats().regen);
                assert_eq!(h.combat.kills, [mobs[0].id()]);
            } else {
                assert_eq!(h.combat.life, 10);
                assert!(h.combat.kills.is_empty());
            }
        }
    }

    #[test]
    fn dash_path_and_endpoint_share_damage_but_the_finish_can_still_interrupt() {
        use crate::{
            character::{Character, CharacterId, WeaponId},
            input::{Actions, InputQueue, PlayerCommand},
            scene::Arenas,
        };
        let mut app = crate::tests::simulation();
        let id = CharacterId(7);
        let hero = app
            .world_mut()
            .spawn((Character::swordsman(id, "段云", WeaponId(7)), at(180)))
            .id();
        app.finish();
        app.cleanup();
        for _ in 0..6 {
            app.update();
        }
        app.world_mut()
            .resource_mut::<Arenas>()
            .get_mut(default())
            .mobs = vec![Demon::new(0.9, 0., 9999, 240)];
        let mut actions = Actions::default();
        actions.slots[2].pressed = true;
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(PlayerCommand {
                actor: id,
                sequence: 1,
                actions,
            });
        for _ in 0..8 {
            app.update();
        }
        let hp = {
            let mut arenas = app.world_mut().resource_mut::<Arenas>();
            let m = &mut arenas.get_mut(default()).mobs[0];
            assert!(m.hp < 9999 && m.stagger > 0);
            // The same target crosses back in front of the finishing sword.
            m.pos.x = 4.;
            m.windup = 30;
            m.hp
        };
        for _ in 0..8 {
            app.update();
        }
        let m = &app.world().resource::<Arenas>().get(default()).mobs[0];
        assert_eq!((m.hp, m.windup), (hp, 0));
        assert!(m.stagger >= 30);
        let h = app.world().get::<Hero>(hero).unwrap();
        assert_eq!(h.combat.chain, 1);
        assert!(
            (h.feet(1.).x - 3.).abs() < 0.01,
            "{:?} {:?}",
            h.feet(1.),
            h.combat.swing.as_ref().map(|a| a.t)
        );
    }
}
