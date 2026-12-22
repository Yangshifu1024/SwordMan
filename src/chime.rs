//! The sand cue belongs to the local presentation, independent of pickup,
//! stacking and filtering. The fixed simulation only raises a pending flag.
use crate::{character::LocalPlayer, loot::Journal};
use bevy::prelude::*;
use std::{f32::consts::TAU, thread};

pub fn install(app: &mut App) {
    app.add_systems(Update, ring.run_if(any_with_component::<Window>));
}

fn ring(
    mut journal: Single<&mut Journal, With<LocalPlayer>>,
    mut worker: Local<Option<thread::JoinHandle<()>>>,
) {
    if !journal.sand_chime {
        return;
    }
    journal.sand_chime = false;
    if worker.as_ref().is_some_and(|handle| !handle.is_finished()) {
        return;
    }
    *worker = thread::Builder::new()
        .name("sand chime".into())
        .spawn(|| play(&chime()))
        .ok();
}

const RATE: u32 = 24_000;
const SAMPLES: u32 = RATE / 2;

// A pair of lightly inharmonic strikes a fifth apart, with a short attack
// and a faster decay on the glassy partials. Mono signed 16-bit PCM.
fn chime() -> Vec<u8> {
    let bytes = SAMPLES * 2;
    let mut wav = Vec::with_capacity((44 + bytes) as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    let strike = |t: f32, hz: f32| {
        if t <= 0. {
            return 0.;
        }
        let phase = TAU * hz * t;
        let ring = phase.sin()
            + (-19. * t).exp() * (0.37 * (phase * 2.64).sin() + 0.14 * (phase * 4.1).sin());
        (t * 390.).min(1.) * (-10. * t).exp() * ring
    };
    for i in 0..SAMPLES {
        let t = i as f32 / RATE as f32;
        let fade = ((SAMPLES - 1 - i) as f32 / 720.).min(1.);
        let tone = strike(t, 880.) + 0.75 * strike(t - 0.087, 1320.);
        wav.extend(((tone * fade * 7300.) as i16).to_le_bytes());
    }
    wav
}

#[cfg(target_os = "macos")]
fn play(wav: &[u8]) {
    use std::{
        fs::{File, remove_file},
        io::Write,
        process::{self, Command, Stdio},
        time::SystemTime,
    };
    // afplay needs a seekable input. Create a private, exclusive file and
    // remove it after the child exits, even on playback or write failure.
    let nonce = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let file = std::env::temp_dir().join(format!("swordman-{}-{nonce}.wav", process::id()));
    use std::os::unix::fs::OpenOptionsExt;
    let Ok(mut stream) = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
    else {
        return;
    };
    if stream.write_all(wav).is_ok() {
        drop(stream);
        let _ = Command::new("/usr/bin/afplay")
            .arg(&file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = remove_file(file);
}

#[cfg(target_os = "linux")]
fn play(wav: &[u8]) {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    for player in ["/usr/bin/paplay", "/usr/bin/aplay"] {
        if let Ok(mut child) = Command::new(player)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut pipe) = child.stdin.take() {
                let _ = pipe.write_all(wav);
            }
            if child.wait().is_ok_and(|s| s.success()) {
                break;
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn play(wav: &[u8]) {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u8, module: *mut std::ffi::c_void, flags: u32) -> i32;
    }
    const SND_MEMORY: u32 = 4;
    const SND_NODEFAULT: u32 = 2;
    // SAFETY: SND_MEMORY interprets the pointer as an in-memory WAV. Only
    // chime() supplies bytes and playback is synchronous for their lifetime.
    unsafe {
        PlaySoundW(
            wav.as_ptr(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_NODEFAULT,
        );
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn play(_: &[u8]) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cue_is_half_a_second_of_unclipped_audio_with_silent_edges() {
        let wav = chime();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(&wav[24..28], &RATE.to_le_bytes());
        assert_eq!(&wav[40..44], &(SAMPLES * 2).to_le_bytes());
        let samples: Vec<_> = wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(i16::from_le_bytes)
            .collect();
        assert_eq!(samples.len(), SAMPLES as usize);
        assert_eq!(samples[0], 0);
        assert_eq!(samples.last(), Some(&0));
        let peak = |v: &[i16]| v.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(peak(&samples) < 16_000);
        assert!(peak(&samples[..240]) > 4_000);
        assert!(peak(&samples[2160..2400]) > 3_000);
        assert!(peak(&samples[samples.len() - 480..]) < 200);
    }

    #[test]
    fn no_window_leaves_simulation_and_device_untouched() {
        let mut app = App::new();
        install(&mut app);
        let mut log = Journal::default();
        log.sand_chime = true;
        let actor = app.world_mut().spawn((LocalPlayer, log)).id();
        app.update();
        assert!(app.world().get::<Journal>(actor).unwrap().sand_chime);
    }
}
