//! Render all voices into one stream. The device callback never waits on
//! the game thread and never allocates or opens a file.
use super::{
    RATE,
    score::{self, Music},
};
use std::sync::mpsc::Receiver;

// Attenuate only repeated footfalls, before the user effects level and limiter.
const FOOTSTEP_GAIN: f32 = 0.30;

// tools/bake-foley.py writes canonical 44-byte WAV headers followed by 24 kHz
// mono PCM16. No startup decoding.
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
    Heavy => ["heavy"],
    Plunge => ["plunge"],
    Rush => ["rush"],
    BowDraw=>["bow-draw"],
    BowLoose=>["bow-loose"],
    BowFull=>["bow-full"],
    BowHit=>["bow-hit"],
    Needle => ["needle"],
    Weave => ["weave"],
    Cinch => ["cinch"],
    Clasp => ["clasp"],
    Hit => ["hit0", "hit1"],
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
    Track(Music),
    Levels([u8; 4]),
    Trigger(Cue),
}

fn pcm(bytes: [u8; 2]) -> f32 {
    f32::from(i16::from_le_bytes(bytes)) / 32768.
}

#[derive(Clone, Copy)]
struct Voice {
    cue: Cue,
    samples: &'static [[u8; 2]],
    cursor: f32,
}

impl Voice {
    fn next(&mut self, step: f32) -> Option<f32> {
        let i = self.cursor as usize;
        let a = pcm(*self.samples.get(i)?);
        let b = self.samples.get(i + 1).copied().map_or(0., pcm);
        let sample = a + (b - a) * (self.cursor - i as f32);
        self.cursor += step;
        Some(sample)
    }
}

pub(super) struct Mixer {
    tracks: Vec<Vec<f32>>,
    next_take: [usize; CUES.len()],
    levels: [f32; 4],
    time: f64,
    weights: [f32; score::TRACKS.len()],
    target: Music,
    voices: [Option<Voice>; 12],
    noise: u32,
    wind: f32,
    water: f32,
}
impl Mixer {
    pub fn new() -> Self {
        let tracks = score::TRACKS.into_iter().map(score::music).collect();
        Self {
            tracks,
            next_take: [0; CUES.len()],
            levels: [0.; 4],
            time: 0.,
            weights: [0.; score::TRACKS.len()],
            target: Music::Login,
            voices: [None; 12],
            noise: 1321,
            wind: 0.,
            water: 0.,
        }
    }
    pub fn apply(&mut self, m: Message) {
        match m {
            Message::Track(track) => self.target = track,
            Message::Levels(v) => self.levels = v.map(|x| f32::from(x.min(100)) / 100.),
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
    pub fn sample(&mut self, step: f32) -> f32 {
        let t = self.time as usize;
        self.time += step as f64;
        let mut music = 0.;
        for (i, w) in self.weights.iter_mut().enumerate() {
            let goal = if i == self.target as usize { 1. } else { 0. };
            *w += (goal - *w) * (3.2 * step / RATE as f32);
            if *w > 0.0001 {
                let samples = &self.tracks[i];
                music += samples[t % samples.len()] * *w;
            }
        }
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
        let river = self.weights[Music::Reed as usize] + self.weights[Music::Town as usize] * 0.32;
        let gust = self.weights[Music::Pine as usize]
            + self.weights[Music::Dunes as usize]
            + self.weights[Music::Gorge as usize];
        let ambient = self.wind * (0.28 + 0.3 * gust) + self.water * 0.24 * river;
        let [song, environment, effects, menu] = self.levels;
        (music * song + ambient * environment + fx * effects + ui * menu).tanh()
    }
}

#[cfg(test)]
mod tests;
