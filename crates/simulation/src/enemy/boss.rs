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
mod tests;
