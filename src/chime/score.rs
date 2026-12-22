//! Original pentatonic chamber miniatures. Each bar is eight quavers.
//! Zero sustains the previous note. Negative entries begin a rest.
use super::RATE;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(super) enum Music {
    Login,
    Town,
    Path,
    Pine,
    Reed,
    Gorge,
    Court,
    King,
    Oasis,
    Dunes,
    Canyon,
    Sun,
    Sluice,
}
use Music::*;

pub(super) const TRACKS: [Music; 13] = [
    Login, Town, Path, Pine, Reed, Gorge, Court, King, Oasis, Dunes, Canyon, Sun, Sluice,
];

// Gong, shang, jue, zhi, yu. Melody degrees extend into the next octave.
const SCALE: [i32; 5] = [0, 2, 4, 7, 9];
fn pitch(root: i32, degree: i32) -> f32 {
    let n = degree - 1;
    let key = root + SCALE[n.rem_euclid(5) as usize] + 12 * n.div_euclid(5);
    440. * 2f32.powf((key - 69) as f32 / 12.)
}

pub(super) fn music(track: Music) -> Vec<f32> {
    let (root, bpm, melody, bass): (i32, u32, [[i32; 8]; 4], [i32; 8]) = match track {
        Login => (
            62,
            68,
            [
                [3, 0, 5, 6, 0, 5, 3, 2],
                [1, 0, 0, -1, 2, 3, 4, 0],
                [5, 0, 4, 3, 2, 0, 3, 5],
                [2, 0, 3, 2, 1, 0, 0, -1],
            ],
            [1, 4, 5, 1, 3, 4, 2, 1],
        ),
        Town => (
            60,
            84,
            [
                [1, 2, 3, 0, 5, 3, 2, 0],
                [4, 0, 5, 6, 5, 0, 3, -1],
                [6, 5, 3, 0, 4, 3, 2, 1],
                [2, 0, 4, 3, 1, 0, -1, 5],
            ],
            [1, 4, 3, 5, 4, 5, 2, 1],
        ),
        Path => (
            62,
            97,
            [
                [1, 0, 2, 3, 4, 0, 4, 5],
                [3, 0, 2, 1, 2, 0, 0, -1],
                [5, 4, 3, 5, 6, 0, 4, 3],
                [2, 3, 2, 0, 1, 0, 0, -1],
            ],
            [1, 2, 3, 1, 4, 5, 2, 1],
        ),
        Pine => (
            57,
            78,
            [
                [5, 0, 0, 4, 3, 0, 1, -1],
                [2, 0, 3, 4, 5, 0, 0, 0],
                [6, 0, 7, 6, 4, 0, 5, 3],
                [2, 0, 1, 2, 1, 0, -1, -1],
            ],
            [5, 1, 4, 5, 3, 4, 2, 1],
        ),
        Reed => (
            65,
            72,
            [
                [4, 5, 6, 0, 0, 3, 2, 0],
                [1, 0, -1, 2, 4, 0, 5, 0],
                [3, 2, 1, 0, 3, 0, 5, 6],
                [5, 3, 2, 0, 1, 0, 0, -1],
            ],
            [1, 3, 4, 2, 1, 4, 5, 1],
        ),
        Gorge => (
            55,
            88,
            [
                [1, 0, 4, -1, 4, 3, 2, 0],
                [1, 0, 0, 5, 4, -1, 2, 0],
                [5, 0, 6, 5, 4, 0, 3, 0],
                [2, 1, -1, 4, 2, 0, 1, 0],
            ],
            [1, 1, 4, 2, 5, 4, 2, 1],
        ),
        Court => (
            60,
            112,
            [
                [1, 1, 4, 0, 3, 2, 1, -1],
                [4, 4, 6, 5, 3, 0, 0, -1],
                [5, 6, 7, 6, 5, 4, 3, 1],
                [2, 0, 4, 3, 1, 0, 1, -1],
            ],
            [1, 5, 4, 3, 1, 4, 5, 1],
        ),
        King => (
            57,
            124,
            [
                [1, 0, 1, 4, 3, -1, 1, 2],
                [4, 5, 4, 0, 3, 2, 1, -1],
                [5, 0, 6, 7, 6, 5, 4, 0],
                [2, 3, 2, 1, 4, 0, 1, -1],
            ],
            [1, 1, 4, 5, 3, 4, 2, 1],
        ),
        // Short off-beats under the caravan call, a suspended version
        // in the dry channel, then the same falling fourth on the gate drum.
        Canyon => (
            59,
            106,
            [
                [5, -1, 2, 3, 4, 0, 2, 1],
                [2, 3, 5, -1, 6, 0, 4, 5],
                [7, 6, 5, 3, 4, 0, 2, -1],
                [1, 2, 4, 3, 2, -1, 1, 0],
            ],
            [5, 2, 4, 1, 3, 5, 2, 1],
        ),
        Sun => (
            56,
            76,
            [
                [5, 0, 0, 2, 0, 3, 4, 0],
                [2, -1, 1, 0, 0, 0, -1, 2],
                [4, 0, 5, 0, 7, 0, 6, 5],
                [3, 0, 4, 3, 1, 0, -1, -1],
            ],
            [1, 2, 5, 4, 3, 2, 5, 1],
        ),
        Sluice => (
            56,
            132,
            [
                [5, 2, 1, -1, 5, 2, 4, 1],
                [2, 3, 4, 0, 2, 4, 5, -1],
                [7, 6, 5, 2, 6, 5, 4, 2],
                [3, -1, 4, 5, 2, 4, 1, 0],
            ],
            [5, 1, 2, 1, 4, 5, 2, 1],
        ),
        Oasis => (
            63,
            91,
            [
                [3, 4, 5, 0, 4, 3, 1, 0],
                [2, -1, 3, 4, 6, 0, 5, 0],
                [7, 6, 5, -1, 5, 4, 3, 2],
                [1, 0, 2, 3, 1, 0, 0, -1],
            ],
            [1, 3, 2, 5, 4, 5, 2, 1],
        ),
        Dunes => (
            58,
            101,
            [
                [1, 4, 0, 4, 5, 3, 0, 2],
                [1, 0, 3, 5, 4, -1, 2, 0],
                [6, 0, 5, 4, 3, 2, 3, 5],
                [2, 0, 4, 2, 1, 0, 0, -1],
            ],
            [1, 4, 5, 2, 3, 4, 2, 1],
        ),
    };
    let beat = RATE as usize * 30 / bpm as usize;
    let mut sound = vec![0.; beat * 64];
    let drums = matches!(track, Court | King | Gorge | Dunes | Canyon | Sluice);
    for (bar, degree) in bass.into_iter().enumerate() {
        let start = bar * 8 * beat;
        let fundamental = pitch(root - 24, degree);
        note(&mut sound, start, beat * 9, fundamental, 0.18, Voice::Bass);
        for (j, step) in [0, 3, 5, 3].into_iter().enumerate() {
            let swing = if j % 2 == 0 { 0 } else { beat / 22 };
            note(
                &mut sound,
                start + j * beat * 2 + swing,
                beat * 4,
                pitch(root - 12, degree + step),
                if j == 0 { 0.12 } else { 0.075 },
                Voice::Silk,
            );
        }
        let line = melody[bar % 4];
        for (i, &n) in line.iter().enumerate() {
            if n > 0 {
                let sustain = 1 + line[i + 1..].iter().take_while(|&&v| v == 0).count();
                let variation = if bar >= 4 && bar != 7 && i == 0 { 5 } else { 0 };
                let f = pitch(root, n + variation);
                let main = if bar < 4 && !drums {
                    Voice::Reed
                } else {
                    Voice::Silk
                };
                note(
                    &mut sound,
                    start + i * beat,
                    beat * sustain + beat / 3,
                    f,
                    0.145,
                    main,
                );
                if i == 0 || i == 4 {
                    note(
                        &mut sound,
                        start + i * beat + beat * 3 / 4,
                        beat * 2,
                        f * 1.002,
                        0.03,
                        Voice::Silk,
                    );
                }
            }
            if drums
                && (i == 0 || i == 4 || i == 7 && (bar % 2 == 1 || matches!(track, King | Sluice)))
            {
                note(
                    &mut sound,
                    start + i * beat,
                    beat * 2,
                    if i == 0 { 65. } else { 95. },
                    if i == 0 { 0.24 } else { 0.13 },
                    Voice::Drum,
                );
            }
        }
    }
    sound
}

#[derive(Clone, Copy)]
enum Voice {
    Bass,
    Reed,
    Silk,
    Drum,
}
fn note(out: &mut [f32], start: usize, n: usize, hz: f32, volume: f32, v: Voice) {
    let mut phase = 0.;
    let mut noise = 0x89a337_u32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let fall = (n - i) as f32 / RATE as f32;
        let bend = match v {
            Voice::Reed => 1. + 0.003 * (t * 31.).sin() - 0.024 * (-29. * t).exp(),
            Voice::Drum => 1. + 1.4 * (-28. * t).exp(),
            _ => 1.,
        };
        phase += hz * bend * TAU / RATE as f32;
        noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let breath = noise as f32 / u32::MAX as f32 - 0.5;
        let tone = match v {
            Voice::Bass => {
                (t * 11.).min(1.) * (-1.6 * t).exp() * (phase.sin() + 0.23 * (2. * phase).sin())
            }
            Voice::Reed => {
                (t * 21.).min(1.)
                    * (-1.2 * t).exp()
                    * (phase.sin()
                        + 0.18 * (2. * phase).sin()
                        + 0.06 * (3. * phase).sin()
                        + 0.08 * breath)
            }
            Voice::Silk => {
                (t * 440.).min(1.)
                    * (-4.4 * t).exp()
                    * (phase.sin()
                        + (-5. * t).exp()
                            * (0.45 * (2.007 * phase).sin()
                                + 0.25 * (3.019 * phase).sin()
                                + 0.32 * breath * (-82. * t).exp()))
            }
            Voice::Drum => {
                (t * 640.).min(1.)
                    * (-11. * t).exp()
                    * (phase.sin() + 0.63 * breath * (-70. * t).exp())
            }
        };
        out[(start + i) % out.len()] += tone * volume * (fall * 10.).min(1.);
    }
}
