//! Boss choices are committed on the first wind-up frame. Neither a hit
//! nor a threshold crossing can resize the active red area.
#[cfg(not(headless))]
pub(crate) mod preview;
use super::*;
use crate::wild::species::{Area, Attack};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Pattern {
    #[default]
    Sweep,
    Split,
    Tide,
    Cross,
    Finish,
    Gate,
    Ray,
    Wave,
    Ratchet,
    Seal,
    FlagLine,
    BellLeft,
    BellRight,
    Wheel,
    Outside,
    Decree,
    ScaleLeft,
    ScaleRight,
    OuterSky,
    InnerSky,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Sequence {
    pub pattern: Pattern,
    phase: u8,
    cursor: u8,
}

impl Pattern {
    pub fn attack(self) -> Attack {
        use Area::*;
        match self {
            Self::Sweep => Attack::new(Sector(145.), 2.8, 42, 46),
            Self::Split => Attack::new(Lane(0.72), 3.45, 42, 54),
            Self::Tide => Attack::new(Ring(1.8), 5.5, 64, 62),
            Self::Cross => Attack::new(Sector(188.), 3.05, 34, 18),
            Self::Finish => Attack::new(Lane(0.83), 4.25, 37, 96),
            Self::Gate => Attack::new(Sector(216.), 3.26, 49, 50),
            Self::Ray => Attack::new(Lane(0.54), 4.6, 43, 55),
            Self::Wave => Attack::new(Ring(2.16), 6.25, 67, 58),
            Self::Ratchet => Attack::new(Sector(145.), 3.32, 32, 20),
            Self::Seal => Attack::new(Lane(0.90), 5.2, 46, 108),
            Self::FlagLine => Attack::new(Lane(0.83), 5.32, 52, 84),
            Self::BellLeft => Attack::new(Lane(0.95), 5.45, 43, 14),
            Self::BellRight => Attack::new(Lane(0.95), 5.45, 40, 72),
            Self::Wheel => Attack::new(Sector(360.), 3.42, 60, 18),
            Self::Outside => Attack::new(Ring(2.24), 6.85, 65, 109),
            Self::Decree => Attack::new(Sector(154.), 3.84, 53, 76),
            Self::ScaleLeft => Attack::new(Lane(0.85), 5.81, 51, 18),
            Self::ScaleRight => Attack::new(Lane(0.85), 5.81, 48, 79),
            Self::OuterSky => Attack::new(Ring(2.54), 6.6, 68, 21),
            Self::InnerSky => Attack::new(Sector(360.), 3.29, 66, 102),
        }
        .braced()
    }
    pub fn cue(self) -> &'static str {
        match self {
            Self::Sweep => "横扫",
            Self::Decree => "令剑 · 绕背",
            Self::ScaleLeft => "天衡 · 避左线",
            Self::ScaleRight => "地衡 · 避右线",
            Self::OuterSky => "外环 · 近身",
            Self::InnerSky => "内环 · 退开",
            Self::FlagLine => "铜旗 · 侧闪反击",
            Self::BellLeft => "左铃 · 换边",
            Self::BellRight => "右铃 · 换边",
            Self::Wheel => "轮扫 · 退开",
            Self::Outside => "外令 · 贴身",
            Self::Split => "砸碑",
            Self::Tide => "墨浪 · 贴身避让",
            Self::Cross => "连扫",
            Self::Finish => "断砚 · 侧闪反击",
            Self::Gate => "横闸 · 绕背",
            Self::Ray => "日矢 · 侧闪",
            Self::Wave => "涌流 · 贴身避让",
            Self::Ratchet => "扳闸",
            Self::Seal => "封渠 · 侧移反击",
        }
    }
}

impl Demon {
    pub fn boss_phase(&self) -> u8 {
        match self.hp * 100 / self.max.max(1) {
            0..=30 => 3,
            31..=65 => 2,
            _ => 1,
        }
    }

    // Only choose while pursuing. After committing, retain the old pattern
    // for hit detection, slash display and the entire recovery interval.
    pub(crate) fn plan_boss(&mut self) {
        use Pattern::*;
        let phase = self.boss_phase();
        if phase != self.sequence.phase {
            self.sequence.phase = phase;
            self.sequence.cursor = 0;
        }
        let plan: &[Pattern] = match (self.kind, phase) {
            (Kind::SunLord, 1) => &[Gate, Ray],
            (Kind::Puppeteer, 1) => &[FlagLine],
            (Kind::Puppeteer, 2) => &[BellLeft, BellRight],
            (Kind::Puppeteer, _) => &[Wheel, Outside],
            (Kind::Arbiter, 1) => &[Decree],
            (Kind::Arbiter, 2) => &[ScaleLeft, ScaleRight],
            (Kind::Arbiter, _) => &[OuterSky, InnerSky],
            (Kind::SunLord, 2) => &[Wave, Ray, Gate],
            (Kind::SunLord, _) => &[Ratchet, Seal, Wave, Gate],
            (_, 1) => &[Split, Sweep],
            (_, 2) => &[Tide, Sweep, Split],
            _ => &[Cross, Finish, Tide],
        };
        self.sequence.pattern = plan[self.sequence.cursor as usize % plan.len()];
    }
    pub(crate) fn commit_boss(&mut self) {
        match self.sequence.pattern {
            Pattern::BellLeft | Pattern::ScaleLeft => {
                self.face = Vec2::from_angle(0.24).rotate(self.face)
            }
            Pattern::BellRight | Pattern::ScaleRight => {
                self.face = Vec2::from_angle(-0.24).rotate(self.face)
            }
            _ => {}
        }
        self.sequence.cursor = self.sequence.cursor.wrapping_add(1);
        self.overhead = matches!(
            self.sequence.pattern,
            Pattern::Split | Pattern::Finish | Pattern::Ray | Pattern::Seal
        );
    }
    pub fn safe_core(&self) -> Option<f32> {
        match self.attack().area {
            Area::Ring(inner) => Some(inner),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progression::Progress;
    #[test]
    fn puppeteer_keeps_committed_areas_and_has_walkable_gaps() {
        use Pattern::*;
        for (life, plan) in [
            (3600, &[FlagLine][..]),
            (1900, &[BellLeft, BellRight][..]),
            (900, &[Wheel, Outside][..]),
        ] {
            let (mut b, mut c) = duel(150);
            b.kind = Kind::Puppeteer;
            b.hp = life;
            b.level = 150;
            for &pattern in plan {
                for _ in 0..=b.rest {
                    frame(&mut b, &mut c, Vec2::X * 2.5);
                }
                assert_eq!(b.sequence.pattern, pattern);
                let face = b.face;
                let safe = match pattern {
                    Wheel => Vec2::X * 4.,
                    Outside => Vec2::X,
                    _ => Vec2::Y * 2.,
                };
                let before = c.life;
                b.hp = 1;
                for _ in 0..b.charge() {
                    frame(&mut b, &mut c, safe);
                    assert_eq!(b.face, face);
                    assert_eq!(b.sequence.pattern, pattern);
                }
                assert_eq!(c.life, before);
                assert!(b.rest >= pattern.attack().recovery);
                b.hp = life;
            }
        }
    }
    #[test]
    fn arbiter_keeps_committed_areas_and_has_walkable_gaps() {
        use Pattern::*;
        for (life, plan) in [
            (3600, &[Decree][..]),
            (1900, &[ScaleLeft, ScaleRight][..]),
            (900, &[OuterSky, InnerSky][..]),
        ] {
            let (mut b, mut c) = duel(200);
            b.kind = Kind::Arbiter;
            b.hp = life;
            b.level = 200;
            for &pattern in plan {
                for _ in 0..=b.rest {
                    frame(&mut b, &mut c, Vec2::X * 2.5);
                }
                assert_eq!(b.sequence.pattern, pattern);
                let face = b.face;
                let safe = match pattern {
                    InnerSky => Vec2::X * 4.,
                    OuterSky => Vec2::X,
                    _ => Vec2::Y * 2.,
                };
                let before = c.life;
                b.hp = 1;
                for _ in 0..b.charge() {
                    frame(&mut b, &mut c, safe);
                    assert_eq!(b.face, face);
                    assert_eq!(b.sequence.pattern, pattern);
                }
                assert_eq!(c.life, before);
                assert!(b.rest >= pattern.attack().recovery);
                b.hp = life;
            }
        }
    }
    fn duel(level: u16) -> (Demon, Combat) {
        let mut monster = Demon::new(0., 0., 3600, 0);
        monster.kind = Kind::Boss;
        monster.level = 50;
        let mut combat = Combat::default();
        let progress = Progress { level, ..default() };
        combat.begin(false, &progress, false);
        combat.life = progress.stats().max_life;
        (monster, combat)
    }
    fn frame(b: &mut Demon, c: &mut Combat, p: Vec2) {
        b.advance(
            &mut [Target {
                id: CharacterId(1),
                pos: vec3(p.x, 0., p.y),
                combat: c,
            }],
            Vec2::ZERO,
        );
    }
    #[test]
    fn approach_dodge_and_miss_leave_a_counter_window_at_all_three_levels() {
        for level in [30, 40, 50] {
            for (hp, pattern, evade) in [
                (3600, Pattern::Split, vec2(1., 1.6)),
                (2100, Pattern::Tide, Vec2::X),
                (900, Pattern::Cross, Vec2::NEG_X),
            ] {
                for dodge in [true, false] {
                    let (mut b, mut c) = duel(level);

                    let before = c.life;
                    b.hp = hp;
                    frame(&mut b, &mut c, Vec2::X * 7.);
                    assert_eq!(b.windup, 0);
                    frame(&mut b, &mut c, Vec2::X * 2.35);
                    assert_eq!(b.sequence.pattern, pattern);
                    let active = b.charge();
                    b.hp = 800;
                    for _ in 0..active {
                        frame(&mut b, &mut c, if dodge { evade } else { Vec2::X * 2.35 });
                        assert_eq!(b.sequence.pattern, pattern);
                    }
                    assert_eq!(c.life == before, dodge, "{level} {pattern:?}");
                    assert!(b.rest >= pattern.attack().recovery);
                }
            }
        }
    }
    #[test]
    fn gates_follow_the_committed_warning_through_phase_changes() {
        use Pattern::*;
        for (life, pattern, evade) in [
            (3600, Gate, Vec2::NEG_X),
            (2100, Wave, Vec2::X),
            (1000, Ratchet, Vec2::NEG_X),
        ] {
            for dodge in [false, true] {
                let (mut b, mut c) = duel(100);
                b.kind = Kind::SunLord;
                b.level = 100;
                b.hp = life;
                let before = c.life;
                frame(&mut b, &mut c, Vec2::X * 2.52);
                assert_eq!(b.sequence.pattern, pattern);
                assert_eq!(b.windup, pattern.attack().charge);
                let face = b.face;
                b.hp = 620;
                for _ in 0..b.charge() {
                    frame(&mut b, &mut c, if dodge { evade } else { Vec2::X * 2.52 });
                    assert_eq!(b.sequence.pattern, pattern);
                    assert_eq!(b.face, face);
                }
                assert_eq!(before == c.life, dodge, "{pattern:?}");
                assert_eq!(b.rest, pattern.attack().recovery);
            }
        }
    }

    #[test]
    fn gate_sequences_alternate_reachable_attacks_and_reward_side_steps() {
        use Pattern::*;
        for (life, plan) in [
            (3600, &[Gate, Ray][..]),
            (2100, &[Wave, Ray, Gate][..]),
            (1000, &[Ratchet, Seal, Wave, Gate][..]),
        ] {
            let (mut b, mut c) = duel(100);
            b.kind = Kind::SunLord;
            b.level = 100;
            b.hp = life;
            let before = c.life;
            for &pattern in plan.iter().chain(&plan[..1]) {
                for _ in 0..=b.rest {
                    frame(&mut b, &mut c, Vec2::X * 2.52);
                }
                assert_eq!(b.sequence.pattern, pattern);
                let safe = match pattern.attack().area {
                    Area::Sector(_) => Vec2::NEG_X,
                    Area::Ring(_) => Vec2::X,
                    Area::Drop(_) | Area::Lane(_) => Vec2::Y * 1.75,
                };
                for _ in 0..b.charge() {
                    frame(&mut b, &mut c, safe);
                }
                assert_eq!(c.life, before);
                if pattern == Seal {
                    assert!(b.rest >= 100);
                }
            }
        }
    }

    #[test]
    fn combo_locks_its_second_warning_and_then_exposes_the_boss() {
        let (mut b, mut c) = duel(50);
        b.hp = 720;
        frame(&mut b, &mut c, Vec2::X);
        for _ in 0..b.charge() {
            frame(&mut b, &mut c, Vec2::NEG_X);
        }
        for _ in 0..=b.rest {
            frame(&mut b, &mut c, Vec2::X);
        }
        assert_eq!(b.sequence.pattern, Pattern::Finish);
        for _ in 0..b.charge() {
            frame(&mut b, &mut c, Vec2::Y);
        }
        assert!(b.rest >= 90);
        assert_eq!(
            c.life,
            Progress {
                level: 50,
                ..default()
            }
            .stats()
            .max_life
        );
    }
    #[test]
    fn unguarded_last_hit_defeats_the_player() {
        for level in [30, 40, 50] {
            let (mut b, mut c) = duel(level);
            c.life = 1;

            frame(&mut b, &mut c, Vec2::X);
            for _ in 0..b.charge() {
                frame(&mut b, &mut c, Vec2::X);
            }
            assert_eq!(c.life, 0);
        }
    }
}
