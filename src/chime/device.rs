//! Optional output lives on a separate thread. No audio device, a lost stream
//! or a full cue queue must never delay input, combat or saving.
use super::{
    RATE,
    mix::{Message, Mixer},
};
use cpal::{
    FromSample, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread,
    time::Duration,
};

pub(super) struct Output {
    tx: SyncSender<Message>,
    _lifetime: Arc<()>,
}
impl Output {
    pub fn open() -> Option<Self> {
        let (tx, rx) = sync_channel(64);
        let owner = Arc::new(());
        let alive = Arc::downgrade(&owner);
        thread::Builder::new()
            .name("swordman audio".into())
            .spawn(move || {
                let Some(device) = cpal::default_host().default_output_device() else {
                    return;
                };
                let Ok(format) = device.default_output_config() else {
                    return;
                };
                let config = format.config();
                let stream = match format.sample_format() {
                    cpal::SampleFormat::F32 => stream::<f32>(&device, config, rx),
                    cpal::SampleFormat::I16 => stream::<i16>(&device, config, rx),
                    cpal::SampleFormat::U16 => stream::<u16>(&device, config, rx),
                    _ => return,
                };
                let Ok(s) = stream else { return };
                if s.play().is_err() {
                    return;
                }
                while alive.strong_count() != 0 {
                    thread::sleep(Duration::from_millis(250));
                }
            })
            .ok()?;
        Some(Self {
            tx,
            _lifetime: owner,
        })
    }
    pub fn send(&self, m: Message) -> bool {
        self.tx.try_send(m).is_ok()
    }
}
fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    input: Receiver<Message>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    // Unattended benchmark runs keep the full mixer and callback cost.
    let mute = std::env::args().any(|s| s == "--mute-output");
    let mut mixer = Mixer::new();
    let channels = usize::from(config.channels);
    let step = RATE as f32 / config.sample_rate as f32;
    device.build_output_stream(
        &config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
            mixer.receive(&input);
            for frame in out.chunks_mut(channels) {
                let sample = mixer.sample(step);
                frame.fill(T::from_sample(if mute { 0. } else { sample }));
            }
        },
        |err| eprintln!("audio stream: {err}"),
        None,
    )
}
