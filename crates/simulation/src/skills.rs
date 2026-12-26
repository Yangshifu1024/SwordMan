//! Each swing freezes its form and its caster's stats at the time of activation.
use crate::{
    character::{Range, Technique},
    combat::{HANG, Strike, in_sector},
    progression::{Progress, Stats},
};
use bevy::prelude::*;

pub const PATH_HALF_WIDTH: f32 = 0.62;
pub const DASH_START: u8 = 4;
pub const DASH_END: u8 = 11;
pub const CENTER_DEGREES: f32 = 36.;
pub const CORE_RATIO: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Skill {
    #[serde(skip)]
    pub name: &'static str,
    #[serde(skip)]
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

impl Strike {
    pub(crate) fn technique(self) -> Technique {
        use Strike::*;
        match self {
            Light | Return | Rising | Air1 | Air2 | Air3 => Technique::Chain,
            Heavy | Plunge => Technique::Cleave,
            Dash => Technique::Rush,
            Volley | SkyVolley => Technique::Volley,
            Pierce | SkyPierce => Technique::Pierce,
            Retreat | SkyRetreat => Technique::Retreat,
        }
    }

    pub fn slot(self) -> usize {
        let art = self.technique();
        let ground = art.definition().ground;
        art.school()
            .definition()
            .slots
            .iter()
            .position(|&s| s == ground)
            .expect("every technique needs a bound slot in its school")
    }

    pub fn base_name(self) -> &'static str {
        self.technique().definition().grades[0].name
    }

    pub fn icon(self, air: bool) -> usize {
        self.technique().definition().icons[usize::from(air)]
    }

    pub fn cooldown(self) -> u8 {
        self.technique().definition().cooldown
    }

    pub fn skill(self, p: &Progress) -> Skill {
        self.resolve(p.tier(), self.technique().school().stats(p))
    }

    // Preview and combat agree on the same form. A live swing already has
    // the caster's immutable stats, including the current qigong investment.
    pub(crate) fn resolve(self, tier: usize, stats: Stats) -> Skill {
        let grade = self.technique().definition().grades[tier];
        let (degrees, reach, distance) = match grade.range {
            Range::Arrow { reach, retreat } => (
                grade.degrees,
                if retreat > 0. {
                    reach
                } else {
                    reach * stats.reach
                },
                retreat * stats.dash,
            ),
            Range::Combo { multiplier } => (
                grade.degrees,
                self.data().reach * multiplier * stats.reach,
                0.,
            ),
            Range::Cleave { wave, .. } if self == Self::Plunge => (360., wave * stats.wave, 0.),
            Range::Cleave { radius, .. } => (grade.degrees, radius * stats.reach, 0.),
            Range::Rush { radius, distance } => {
                (grade.degrees, radius * stats.reach, distance * stats.dash)
            }
        };
        Skill {
            name: grade.name,
            effect: grade.effect,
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
            delta.length() <= self.reach * CORE_RATIO
        } else {
            in_sector(delta, facing, self.reach, CENTER_DEGREES)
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
        self.scaled_damage(kind.data().damage as f32, armor, chain, skill, bonus, crit)
    }
    pub(crate) fn scaled_damage(
        self,
        base: f32,
        armor: i32,
        chain: u16,
        skill: f32,
        bonus: f32,
        crit: bool,
    ) -> i32 {
        let defense = armor.max(0) as f32 * (1. - self.penetration);
        let raw = base * self.attack as f32 / 20.;
        let scale =
            self.chain_multiplier(chain) * skill * bonus * if crit { self.crit_damage } else { 1. };
        (raw * scale * 100. / (100. + defense)).round().max(1.) as i32
    }
}

#[cfg(all(test, not(headless)))]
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
    fn shock_keeps_the_plunge_form_and_center_bonus_after_leveling_and_cancel() {
        for level in [29, 59, 89, 119, 149, 179, 180] {
            let before = at(level);
            let after = at(level + 1);
            let mut h = start(&before, Plunge);
            h.combat.begin(false, &after, false);
            let origin = h.feet(1.);
            h.resolve(&mut [Demon::new(1., 0., 9999, 0)]);
            press(&mut h.combat, Dash);
            for age in 0..28 {
                let (impact, elapsed) = h.combat.wave.unwrap();
                assert_eq!((elapsed, impact.origin), (age, origin));
                assert_eq!(impact.skill, Plunge.skill(&before));
                assert_eq!(impact.center_bonus, level == 180);
                h.combat.begin(false, &after, false);
                h.resolve(&mut []);
                assert_eq!(h.combat.swing.as_ref().unwrap().skill, Dash.skill(&after));
            }
            assert!(h.combat.wave.is_none());
        }
    }

    #[test]
    fn dash_only_shows_the_finisher_during_its_actual_damage_window() {
        for level in [29, 30, 180] {
            let mut h = start(&at(level), Dash);
            for frame in 0..Dash.data().length - 1 {
                h.resolve(&mut []);
                let s = h.combat.swing.as_ref().unwrap();
                assert_eq!(s.traveling(frame), (4..=11).contains(&frame));
                let start = if level == 29 { 8 } else { 11 };
                assert_eq!(s.active(frame), (start..15).contains(&frame));
                if level == 29 || frame < 4 {
                    assert!(s.path().is_empty());
                } else {
                    assert_eq!(s.path().len(), usize::from(frame.min(11) - 4) + 2);
                }
            }
        }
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
        let path = h.combat.swing.as_ref().unwrap().path();
        assert_eq!(path.len(), 9);
        // The physics solver can nudge the grounded capsule after travel ends.
        assert!(path.last().unwrap().xz().distance(h.feet(1.).xz()) < 1e-4);
        assert!(
            (h.feet(1.).x - 3.).abs() < 0.01,
            "{:?} {:?}",
            h.feet(1.),
            h.combat.swing.as_ref().map(|a| a.t)
        );
    }
}
