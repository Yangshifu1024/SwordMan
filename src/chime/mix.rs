//! Render all voices into one stream. The device callback never waits on
//! the game thread and never allocates or opens a file.
use super::{
    RATE,
    score::{self, Music},
};
use std::{f32::consts::TAU, sync::mpsc::Receiver};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(super) enum Cue {
    Step,
    Blade,
    Heavy,
    Rush,
    Hit,
    Confirm,
    Open,
    Sand,
    Level,
    Enemy,
}
use Cue::*;
const CUES: [Cue; 10] = [
    Step, Blade, Heavy, Rush, Hit, Confirm, Open, Sand, Level, Enemy,
];
#[derive(Clone, Copy)]
pub(super) enum Message {
    Track(Music),
    Levels([u8; 4]),
    Trigger(Cue),
}

fn effect(cue: Cue) -> Vec<f32> {
    let duration = match cue {
        Step => 0.085,
        Blade => 0.24,
        Heavy => 0.51,
        Rush => 0.37,
        Hit => 0.15,
        Confirm => 0.23,
        Open => 0.31,
        Sand => 0.5,
        Level => 1.2,
        Enemy => 0.48,
    };
    let count = (duration * RATE as f32) as usize;
    let mut seed = 75421_u32;
    let mut lo = 0.;
    let mut mid = 0.;
    (0..count)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let p = t * TAU;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = seed as f32 / u32::MAX as f32 * 2. - 1.;
            lo += (noise - lo) * 0.065;
            mid += (noise - mid) * 0.47;
            let air = mid - lo;
            let bell = |hz: f32, lag: f32| {
                let dt = t - lag;
                if dt <= 0. {
                    return 0.;
                }
                let u = dt * TAU * hz;
                (dt * 420.).min(1.)
                    * (-9. * dt).exp()
                    * (u.sin()
                        + (-17. * dt).exp() * (0.37 * (u * 2.64).sin() + 0.14 * (u * 4.1).sin()))
            };
            let sound = match cue {
                Step => {
                    ((-44. * t).exp() * (lo * 1.1 + 0.11 * (p * 136.).sin())
                        + air * 0.12 * (-27. * t).exp())
                        * 0.65
                }
                Blade => {
                    ((t * 13.).min(1.) * air * 0.9 + 0.17 * (p * (800. - 900. * t)).sin())
                        * (-10. * t).exp()
                }
                Heavy => {
                    (lo * 1.9 + (p * (116. - 90. * t)).sin() * 0.47 + air * 0.25) * (-9. * t).exp()
                        + 0.14 * bell(381., 0.028)
                }
                Rush => {
                    ((p * (310. + 900. * t)).sin() * 0.09 + air * 0.65 + lo * 0.46)
                        * (t * 9.).min(1.)
                        * (-6. * t).exp()
                }
                Hit => {
                    (air * 0.44 + lo * 1.35 + (p * (226. - 273. * t)).sin() * 0.34)
                        * (-29. * t).exp()
                }
                Open => {
                    0.16 * (bell(392., 0.) + 0.7 * bell(587., 0.055))
                        + air * 0.19 * (-13. * t).exp()
                }
                Confirm => 0.18 * bell(784., 0.) + 0.1 * bell(988., 0.052),
                Sand => 0.223 * (bell(880., 0.) + 0.75 * bell(1320., 0.087)),
                Level => [392., 494., 587., 784., 988., 1175.]
                    .iter()
                    .enumerate()
                    .map(|(j, hz)| 0.17 * bell(*hz, j as f32 * 0.085))
                    .sum(),
                Enemy => ((p * (88. - 47. * t)).sin() * 0.3 + lo * 1.2) * (-7. * t).exp(),
            };
            let release = if cue == Sand { 0.03 } else { 0.013 };
            let remaining = (count - 1 - i) as f32 / RATE as f32;
            sound * (t * 540.).min(1.) * (remaining / release).min(1.)
        })
        .collect()
}
#[derive(Clone, Copy)]
struct Voice {
    cue: Cue,
    cursor: f32,
}

pub(super) struct Mixer {
    tracks: Vec<Vec<f32>>,
    sounds: Vec<Vec<f32>>,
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
        let sounds = CUES.into_iter().map(effect).collect();
        Self {
            tracks,
            sounds,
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
                    *channel = Some(Voice { cue, cursor: 0. });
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
                let samples = &self.sounds[v.cue as usize];
                if let Some(&sample) = samples.get(v.cursor as usize) {
                    match v.cue {
                        Confirm | Open | Sand | Level => ui += sample,
                        _ => fx += sample,
                    }
                    v.cursor += step;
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
    fn cue_is_half_a_second_of_unclipped_audio_with_silent_edges() {
        let data = effect(Cue::Sand);
        assert_eq!(data.len(), RATE as usize / 2);
        let peak = |v: &[f32]| v.iter().map(|s| s.abs()).fold(0., f32::max);
        assert_eq!(data[0], 0.);
        assert_eq!(*data.last().unwrap(), 0.);
        assert!(peak(&data) < 0.485);
        assert!(peak(&data[..240]) > 0.12);
        assert!(peak(&data[2160..2400]) > 0.09);
        assert!(peak(&data[data.len() - 480..]) < 0.007);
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
        for cue in CUES {
            mixer.apply(Message::Trigger(cue));
        }
        for _ in 0..1000 {
            mixer.apply(Message::Trigger(Hit));
        }
        assert_eq!(mixer.voices.iter().flatten().count(), 10);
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
