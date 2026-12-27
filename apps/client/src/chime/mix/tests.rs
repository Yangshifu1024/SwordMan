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
                assert!(
                    (mixer.sample(1., [0.; 2])[0] - expected).abs() < 1e-6,
                    "{cue:?}"
                );
            }
            assert_eq!(mixer.sample(1., [0.; 2])[0], 0.);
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
        assert!((0..rate / 16).all(|_| mixer.sample(step, [0.; 2])[0] == 0.));
        mixer.apply(Message::Trigger(StepSnow));
        let a = mixer.voices[0].unwrap();
        let b = mixer.voices[1].unwrap();
        assert_ne!(a.samples, b.samples);
        mixer.apply(Message::Levels([0, 0, 100, 0]));
        assert!(
            (0..rate / 16)
                .map(|_| mixer.sample(step, [0.; 2])[0].abs())
                .fold(0., f32::max)
                > 0.04
        );
        mixer.apply(Message::Trigger(StepSnow));
        assert_eq!(mixer.voices.iter().flatten().count(), 2);
        for _ in 0..rate / 4 {
            mixer.sample(step, [0.; 2]);
        }
        mixer.apply(Message::Trigger(Confirm));
        assert!((0..rate / 40).all(|_| mixer.sample(step, [0.; 2])[0] == 0.));
        mixer.apply(Message::Levels([0, 0, 0, 100]));
        assert!(
            (0..rate / 4)
                .map(|_| mixer.sample(step, [0.; 2])[0].abs())
                .fold(0., f32::max)
                > 0.01
        );
        assert!(mixer.voices.iter().all(Option::is_none));
    }
}

#[test]
fn stereo_and_simultaneous_cues_stay_bounded_when_muted_or_saturated() {
    let mut mixer = Mixer::new();
    for &cue in CUES {
        mixer.apply(Message::Trigger(cue));
    }
    for _ in 0..1000 {
        mixer.apply(Message::Trigger(Hit));
    }
    assert_eq!(mixer.voices.iter().flatten().count(), mixer.voices.len());
    assert!((0..512).all(|_| mixer.sample(0.5, [0.5, -0.5])[0] == 0.));
    mixer.apply(Message::Levels([100; 4]));
    let mut peak = 0_f32;
    for i in 0..RATE * 2 {
        if i == RATE {
            mixer.apply(Message::Ambience(Music::Reed));
        }
        let [sample, right] = mixer.sample(1., [0.2, -0.2]);
        assert!(sample > right);
        assert!(sample.is_finite() && sample.abs() < 1.);
        peak = peak.max(sample.abs());
    }
    assert!(peak > 0.1);
    assert!(mixer.water_gain > 0.95 && mixer.wind_gain == 0.);
    assert!(mixer.voices.iter().all(Option::is_none));
    mixer.apply(Message::Levels([0; 4]));
    assert_eq!(mixer.sample(1., [0.; 2])[0], 0.);
}

#[test]
fn cancelling_a_draw_fades_only_the_string_at_device_rate() {
    for rate in [24_000, 44_100, 48_000] {
        let step = RATE as f32 / rate as f32;
        let mut mixer = Mixer::new();
        mixer.apply(Message::Levels([0, 0, 100, 0]));
        mixer.apply(Message::Trigger(BowDraw));
        for _ in 0..rate / 10 {
            mixer.sample(step, [0.; 2]);
        }
        mixer.apply(Message::Trigger(Retreat));
        mixer.apply(Message::EndDraw);
        for _ in 0..rate / 200 {
            mixer.sample(step, [0.; 2]);
        }
        assert!((0.55..0.61).contains(&mixer.voices[0].unwrap().fade.unwrap()));
        for _ in 0..rate / 100 {
            mixer.sample(step, [0.; 2]);
        }
        assert!(mixer.voices[0].is_none());
        assert!(mixer.voices[1].unwrap().fade.is_none());
    }
}
