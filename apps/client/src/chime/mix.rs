//! Render all voices into one stream. The device callback never waits on
//! the game thread and never allocates or opens a file.
use super::{
    RATE,
    score::{Frame, Music},
};
use std::sync::mpsc::Receiver;

// Attenuate only repeated footfalls, before the user effects level and limiter.
const FOOTSTEP_GAIN: f32 = 0.30;

// 离线烘焙统一写入 44 字节 WAV 头和 24 kHz 单声道 PCM16。
macro_rules! bank {
    ($($cue:ident => [$($name:literal),+]),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(usize)]
        pub(super) enum Cue { $($cue),+ }

        const CUES: &[Cue] = &[$(Cue::$cue),+];

        impl Cue {
            fn takes(self) -> &'static [&'static [u8]] {
                match self {
                    $(Cue::$cue => &[$(include_bytes!(concat!(
                        "../../../../assets/foley/", $name, ".wav"
                    ))),+]),+
                }
            }
        }
    };
}

bank! {
    StepStone => ["stone0", "stone1", "stone2"],
    StepEarth => ["earth0", "earth1", "earth2"],
    StepSnow => ["snow0", "snow1", "snow2"],
    Jump => ["jump"],
    DoubleJump => ["double"],
    Flip => ["flip"],
    Land => ["land"],
    Blade => ["blade"],
    Return => ["return"],
    Rising => ["rising"],
    AirBlade => ["air0"],
    AirReturn => ["air1"],
    AirFinish => ["air2"],
    Heavy => ["heavy"],
    Plunge => ["plunge"],
    Rush => ["rush"],
    Hit => ["steel0", "steel1"],
    HeavyHit => ["cleave0", "cleave1"],
    BowDraw => ["bow-draw"],
    BowLoose => ["bow-loose", "bow-loose-alt"],
    BowFull => ["bow-full"],
    Pierce => ["bow-pierce"],
    FullPierce => ["bow-pierce-full"],
    Retreat => ["bow-retreat"],
    BowHit => ["bow-hit", "bow-hit-alt"],
    Canopy => ["canopy0", "canopy1"],
    Unfurl => ["unfurl"],
    Ink => ["ink0", "ink1"],
    Cast => ["cast"],
    Spin => ["spin0", "spin1"],
    Extend => ["extend"],
    Catch => ["catch"],
    Breeze => ["breeze"],
    RainHit => ["rain-hit"],
    Needle => ["needle"],
    NeedleBack => ["needle-back"],
    NeedleLast => ["needle-last"],
    Stitch => ["stitch"],
    Weave => ["weave"],
    Cinch => ["cinch"],
    Clasp => ["clasp"],
    Hurt => ["hurt"],
    Enemy => ["enemy"],
    Confirm => ["confirm"],
    Open => ["open"],
    Sand => ["sand"],
    Level => ["level"],
}
use Cue::*;

#[derive(Clone, Copy)]
pub(super) enum Message {
    Ambience(Music),
    Levels([u8; 4]),
    Trigger(Cue),
    EndDraw,
}

fn pcm(bytes: [u8; 2]) -> f32 {
    f32::from(i16::from_le_bytes(bytes)) / 32768.
}

#[derive(Clone, Copy)]
struct Voice {
    cue: Cue,
    samples: &'static [[u8; 2]],
    cursor: f32,
    fade: Option<f32>,
}

impl Voice {
    fn next(&mut self, step: f32) -> Option<f32> {
        let i = self.cursor as usize;
        let a = pcm(*self.samples.get(i)?);
        let b = self.samples.get(i + 1).copied().map_or(0., pcm);
        let sample = a + (b - a) * (self.cursor - i as f32);
        self.cursor += step;
        if let Some(gain) = &mut self.fade {
            if *gain <= 0. {
                return None;
            }
            let out = sample * *gain;
            *gain -= step / (RATE as f32 * 0.012);
            return Some(out);
        }
        Some(sample)
    }
}

pub(super) struct Mixer {
    next_take: [usize; CUES.len()],
    levels: [f32; 4],
    water_gain: f32,
    wind_gain: f32,
    target: (f32, f32),
    voices: [Option<Voice>; 12],
    noise: u32,
    wind: f32,
    water: f32,
}
impl Mixer {
    pub fn new() -> Self {
        Self {
            next_take: [0; CUES.len()],
            levels: [0.; 4],
            water_gain: 0.,
            wind_gain: 0.,
            target: (0., 0.),
            voices: [None; 12],
            noise: 1321,
            wind: 0.,
            water: 0.,
        }
    }
    pub fn apply(&mut self, m: Message) {
        match m {
            Message::Ambience(track) => {
                self.target = match track {
                    Music::Reed | Music::Lake | Music::Ink | Music::Flood => (1., 0.),
                    Music::Town => (0.32, 0.),
                    Music::Pine
                    | Music::Dunes
                    | Music::Gorge
                    | Music::Frost
                    | Music::Ridge
                    | Music::Skyway
                    | Music::Stars
                    | Music::Wind => (0., 1.),
                    _ => (0., 0.),
                }
            }
            Message::Levels(v) => self.levels = v.map(|x| f32::from(x.min(100)) / 100.),
            // 提前松弦、弃蓄或切场时，让残余的弓臂摩擦声平滑退出。
            Message::EndDraw => {
                for v in self
                    .voices
                    .iter_mut()
                    .flatten()
                    .filter(|v| v.cue == BowDraw)
                {
                    v.fade.get_or_insert(1.);
                }
            }
            Message::Trigger(cue) => {
                // One blade sound per swing and at most two tails per cue,
                // independent of how many enemies a single hit reaches.
                let mut copies = 0;
                for v in self.voices.iter().flatten().filter(|v| v.cue == cue) {
                    if v.cursor < RATE as f32 * 0.055 {
                        return;
                    }
                    copies += 1;
                }
                if copies >= 2 {
                    return;
                }
                if let Some(channel) = self.voices.iter_mut().find(|v| v.is_none()) {
                    let takes = cue.takes();
                    let index = &mut self.next_take[cue as usize];
                    let samples = takes[*index][44..].as_chunks::<2>().0;
                    *index = (*index + 1) % takes.len();
                    *channel = Some(Voice {
                        cue,
                        samples,
                        cursor: 0.,
                        fade: None,
                    });
                }
            }
        }
    }
    pub fn receive(&mut self, input: &Receiver<Message>) {
        for m in input.try_iter().take(32) {
            self.apply(m);
        }
    }
    pub fn sample(&mut self, step: f32, music: Frame) -> Frame {
        let mut fx = 0.;
        let mut ui = 0.;
        for channel in &mut self.voices {
            if let Some(v) = channel {
                if let Some(sample) = v.next(step) {
                    match v.cue {
                        Confirm | Open | Sand | Level => ui += sample,
                        StepStone | StepEarth | StepSnow => fx += sample * FOOTSTEP_GAIN,
                        _ => fx += sample,
                    }
                } else {
                    *channel = None;
                }
            }
        }
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = self.noise as f32 / u32::MAX as f32 - 0.5;
        self.wind += (noise - self.wind) * 0.016;
        self.water += (noise - self.water) * 0.19;
        let rate = 3.2 * step / RATE as f32;
        self.water_gain += (self.target.0 - self.water_gain) * rate;
        self.wind_gain += (self.target.1 - self.wind_gain) * rate;
        let ambient =
            self.wind * (0.28 + 0.3 * self.wind_gain) + self.water * 0.24 * self.water_gain;
        let [song, environment, effects, menu] = self.levels;
        let mono = ambient * environment + fx * effects + ui * menu;
        music.map(|v| (v * song + mono).tanh())
    }
}

#[cfg(test)]
mod tests;
