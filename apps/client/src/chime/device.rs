//! Audio failure must never delay input, combat or saving.
use super::{
    RATE,
    mix::{Message, Mixer},
    score::{BLOCK_FRAMES, Block, Frame, HZ, Music, Player},
};
use cpal::{
    FromSample, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use crossbeam_queue::ArrayQueue;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::{sync::Arc, thread, time::Duration};

pub(super) struct Output {
    tx: SyncSender<Message>,
    choices: SyncSender<Option<Music>>,
}
impl Output {
    pub fn open() -> Option<Self> {
        let (tx, rx) = sync_channel(64);
        let (choices, requests) = sync_channel(2);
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
                let fifo = Arc::new(ArrayQueue::new(6));
                let input = Input::new(Arc::clone(&fifo));
                let stream = match format.sample_format() {
                    cpal::SampleFormat::F32 => stream::<f32>(&device, config, rx, input),
                    cpal::SampleFormat::I16 => stream::<i16>(&device, config, rx, input),
                    cpal::SampleFormat::U16 => stream::<u16>(&device, config, rx, input),
                    _ => return,
                };
                let Ok(s) = stream else { return };
                if s.play().is_err() {
                    return;
                }
                produce(requests, &fifo);
            })
            .ok()?;
        Some(Self { tx, choices })
    }
    pub fn select(&self, music: Option<Music>) -> bool {
        self.choices.try_send(music).is_ok()
    }
    pub fn send(&self, m: Message) -> bool {
        self.tx.try_send(m).is_ok()
    }
}
// Six 20 ms blocks, independent of song length and number of maps. The
// existing CPAL owner decodes ahead; it can also exit if the device stalls.
fn produce(requests: Receiver<Option<Music>>, fifo: &ArrayQueue<Block>) {
    let mut player = Player::default();
    let mut target = None;
    loop {
        let wait = if target.is_none() {
            Duration::from_secs(1)
        } else if fifo.is_full() {
            Duration::from_millis(12)
        } else {
            Duration::ZERO
        };
        match requests.recv_timeout(wait) {
            Ok(next) => {
                target = next;
                continue;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
        let Some(song) = target else { continue };
        if fifo.is_full() {
            continue;
        }
        let mut block = [[0.; 2]; BLOCK_FRAMES];
        if player.render(song, &mut block).is_none() {
            eprintln!("音乐解码失败：{song:?}");
            player = Player::default();
            target = None;
            continue;
        }
        // Single producer, only the callback can change capacity meanwhile.
        let _ = fifo.push(block);
    }
}

struct Input {
    fifo: Arc<ArrayQueue<Block>>,
    block: Block,
    cursor: usize,
    previous: Frame,
    fraction: f32,
}
impl Input {
    fn new(fifo: Arc<ArrayQueue<Block>>) -> Self {
        Self {
            fifo,
            block: [[0.; 2]; BLOCK_FRAMES],
            cursor: BLOCK_FRAMES,
            previous: [0.; 2],
            fraction: 0.,
        }
    }
    // Keep the block-sized move off the per-sample fast path.
    #[inline(never)]
    fn refill(&mut self) -> bool {
        let Some(block) = self.fifo.pop() else {
            return false;
        };
        self.previous = self.block[self.block.len() - 1];
        self.cursor -= self.block.len();
        self.block = block;
        true
    }

    #[inline]
    fn sample(&mut self, step: f32) -> Frame {
        while self.cursor >= self.block.len() {
            if self.fifo.is_empty() || !self.refill() {
                self.cursor = self.block.len();
                self.fraction = 0.;
                return [0.; 2];
            }
        }
        let next = self.block[self.cursor];
        if step == 1. {
            self.cursor += 1;
            return next;
        }
        let previous = if self.cursor == 0 {
            self.previous
        } else {
            self.block[self.cursor - 1]
        };
        let frame = std::array::from_fn(|i| previous[i] + (next[i] - previous[i]) * self.fraction);
        self.fraction += step;
        let advance = self.fraction as usize;
        self.fraction -= advance as f32;
        self.cursor += advance;
        frame
    }
}

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    input: Receiver<Message>,
    mut music: Input,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    // Unattended benchmark runs keep the full mixer and callback cost.
    let mute = std::env::args().any(|s| s == "--mute-output");
    let mut mixer = Mixer::new();
    let channels = usize::from(config.channels);
    let step = RATE as f32 / config.sample_rate as f32;
    let music_step = HZ as f32 / config.sample_rate as f32;
    device.build_output_stream(
        &config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
            mixer.receive(&input);
            for frame in out.chunks_mut(channels) {
                let [left, right] = mixer.sample(step, music.sample(music_step));
                if mute {
                    frame.fill(T::from_sample(0.));
                } else if channels == 1 {
                    frame[0] = T::from_sample((left + right) * 0.5);
                } else {
                    frame[0] = T::from_sample(left);
                    frame[1] = T::from_sample(right);
                    frame[2..].fill(T::from_sample(0.));
                }
            }
        },
        |err| eprintln!("audio stream: {err}"),
        None,
    )
}

#[cfg(test)]
mod tests;
