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
mod tests {
    use super::*;

    #[test]
    fn embedded_clips_have_the_expected_format_peak_and_silent_edges() {
        for &cue in CUES {
            for wav in cue.takes() {
                assert_eq!(&wav[..4], b"RIFF");
                assert_eq!(&wav[8..16], b"WAVEfmt ");
                assert_eq!(&wav[16..24], &[16, 0, 0, 0, 1, 0, 1, 0]);
                assert_eq!(wav[24..28], RATE.to_le_bytes());
                assert_eq!(&wav[32..40], b"\x02\x00\x10\x00data");
                assert_eq!(wav[40..44], ((wav.len() - 44) as u32).to_le_bytes());
                let (frames, remainder) = wav[44..].as_chunks::<2>();
                assert!(remainder.is_empty());
                let peak =
                    |samples: &[[u8; 2]]| samples.iter().map(|x| pcm(*x).abs()).fold(0., f32::max);
                assert_eq!(frames[0], [0; 2]);
                assert_eq!(frames.last(), Some(&[0; 2]));
                assert!((0.1..0.7).contains(&peak(frames)), "{cue:?}");
                assert!(peak(&frames[..960]) > 0.02, "late {cue:?}");
                if cue == Sand {
                    assert_eq!(frames.len(), RATE as usize / 2);
                    assert!(peak(frames) < 0.485);
                    assert!(peak(&frames[..240]) > 0.12);
                    assert!(peak(&frames[2160..2400]) > 0.09);
                    assert!(peak(&frames[frames.len() - 480..]) < 0.007);
                }
            }
        }
    }

    #[test]
    fn only_footsteps_are_at_thirty_percent_before_the_limiter() {
        let mut mixer = Mixer::new();
        mixer.apply(Message::Levels([0, 0, 45, 35]));
        for &cue in CUES {
            let level = match cue {
                StepStone | StepEarth | StepSnow => 0.30 * 0.45,
                Confirm | Open | Sand | Level => 0.35,
                _ => 0.45,
            };
            for wav in cue.takes() {
                mixer.apply(Message::Trigger(cue));
                for &frame in wav[44..].as_chunks::<2>().0 {
                    let expected = (pcm(frame) * level).tanh();
                    assert!((mixer.sample(1.) - expected).abs() < 1e-6, "{cue:?}");
                }
                assert_eq!(mixer.sample(1.), 0.);
            }
        }
    }

    #[test]
    fn variants_share_limits_and_ui_and_game_levels_are_independent() {
        let mut mixer = Mixer::new();
        for rate in [24_000, 44_100, 48_000] {
            let step = RATE as f32 / rate as f32;
            mixer.apply(Message::Levels([0, 0, 0, 100]));
            for _ in 0..1000 {
                mixer.apply(Message::Trigger(StepSnow));
            }
            assert_eq!(mixer.voices.iter().flatten().count(), 1);
            assert!((0..rate / 16).all(|_| mixer.sample(step) == 0.));
            mixer.apply(Message::Trigger(StepSnow));
            let a = mixer.voices[0].unwrap();
            let b = mixer.voices[1].unwrap();
            assert_ne!(a.samples, b.samples);
            mixer.apply(Message::Levels([0, 0, 100, 0]));
            assert!(
                (0..rate / 16)
                    .map(|_| mixer.sample(step).abs())
                    .fold(0., f32::max)
                    > 0.04
            );
            mixer.apply(Message::Trigger(StepSnow));
            assert_eq!(mixer.voices.iter().flatten().count(), 2);
            for _ in 0..rate / 4 {
                mixer.sample(step);
            }
            mixer.apply(Message::Trigger(Confirm));
            assert!((0..rate / 40).all(|_| mixer.sample(step) == 0.));
            mixer.apply(Message::Levels([0, 0, 0, 100]));
            assert!(
                (0..rate / 4)
                    .map(|_| mixer.sample(step).abs())
                    .fold(0., f32::max)
                    > 0.01
            );
            assert!(mixer.voices.iter().all(Option::is_none));
        }
    }

    #[test]
    fn songs_crossfade_and_simultaneous_cues_stay_bounded_when_muted_or_saturated() {
        let mut mixer = Mixer::new();
        for (&track, samples) in score::TRACKS.iter().zip(&mixer.tracks) {
            let peak = samples.iter().copied().map(f32::abs).fold(0., f32::max);
            assert!(peak > 0.01 && peak < 1.);
            assert!(samples.iter().all(|s| s.is_finite()));
            eprintln!(
                "{track:?} {:.2}s peak={peak:.3}",
                samples.len() as f32 / RATE as f32
            );
        }
        for &cue in CUES {
            mixer.apply(Message::Trigger(cue));
        }
        for _ in 0..1000 {
            mixer.apply(Message::Trigger(Hit));
        }
        assert_eq!(mixer.voices.iter().flatten().count(), mixer.voices.len());
        assert!((0..512).all(|_| mixer.sample(0.5) == 0.));
        mixer.apply(Message::Levels([100; 4]));
        let mut peak = 0_f32;
        for i in 0..RATE * 2 {
            if i == RATE {
                mixer.apply(Message::Track(Music::King));
            }
            let sample = mixer.sample(1.);
            assert!(sample.is_finite() && sample.abs() < 1.);
            peak = peak.max(sample.abs());
        }
        assert!(peak > 0.1);
        assert!(mixer.weights[Music::King as usize] > 0.95);
        assert!(mixer.weights[Music::Login as usize] > 0.);
        assert!(mixer.voices.iter().all(Option::is_none));
        mixer.apply(Message::Levels([0; 4]));
        assert_eq!(mixer.sample(1.), 0.);
    }
}
