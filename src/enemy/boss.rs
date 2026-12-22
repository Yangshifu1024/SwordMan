//! Boss choices are committed on the first wind-up frame. Neither a hit
//! nor a threshold crossing can resize the active red area.
pub(crate) mod preview;
use super::*;
use crate::wild::species::{Area, Attack};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pattern {
    #[default]
    Sweep,
    Split,
    Tide,
    Cross,
    Finish,
}

#[derive(Default)]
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
        }
        .braced()
    }
    pub fn cue(self) -> &'static str {
        match self {
            Self::Sweep => "横扫",
            Self::Split => "砸碑",
            Self::Tide => "墨浪 · 贴身避让",
            Self::Cross => "连扫",
            Self::Finish => "断砚 · 侧闪反击",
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
        let plan: &[Pattern] = match phase {
            1 => &[Split, Sweep],
            2 => &[Tide, Sweep, Split],
            _ => &[Cross, Finish, Tide],
        };
        self.sequence.pattern = plan[self.sequence.cursor as usize % plan.len()];
    }
    pub(crate) fn commit_boss(&mut self) {
        self.sequence.cursor = self.sequence.cursor.wrapping_add(1);
        self.overhead = matches!(self.sequence.pattern, Pattern::Split | Pattern::Finish);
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
