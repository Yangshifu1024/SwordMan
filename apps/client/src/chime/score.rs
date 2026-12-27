//! The compressed tracks live in read-only executable pages. Only the audio
//! owner thread touches the MP3 data. No PCM bank or per-map worker threads.
use std::io::Cursor;
use symphonia::{
    core::{
        audio::{AudioBufferRef, Signal},
        codecs::Decoder,
        formats::{FormatOptions, FormatReader},
        io::MediaSourceStream,
    },
    default::{codecs::MpaDecoder, formats::MpaReader},
};

pub(super) const HZ: u32 = 48_000;
pub(super) type Frame = [f32; 2];
pub(super) const BLOCK_FRAMES: usize = 960;
pub(super) type Block = [Frame; BLOCK_FRAMES];

macro_rules! music {
    ($($name:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(super) enum Music { $($name),+ }
        #[cfg(test)]
        pub(super) const TRACKS: &[Music] = &[$(Music::$name),+];
        impl Music {
            fn bytes(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(concat!(
                        "../../../../assets/music/", stringify!($name), ".mp3"
                    ))),+
                }
            }
        }
    }
}

music! {
    Login, Town, Path, Pine, Reed, Gorge, Oasis, Canyon, Dunes, Sun,
    Beiming, Frost, Lake, Mine, Ridge, Palace,
    Tianque, Skyway, Stars, Tombs, Citadel, Empyrean,
    Court, SandCourt, SnowCourt, SkyCourt,
    Ink, Flood, Snow, Sword, Tower, Wind,
    Leader, King, Sluice, Puppet, Arbiter,
}

struct Song {
    music: Music,
    reader: MpaReader,
    decoder: MpaDecoder,
    packet: [Frame; 1152],
    cursor: usize,
    available: usize,
    remaining: u64,
}

impl Song {
    fn open(music: Music) -> Option<Box<Self>> {
        let source =
            MediaSourceStream::new(Box::new(Cursor::new(music.bytes())), Default::default());
        // The Xing/LAME header holds the exact delay and end padding. The
        // decoder applies the packet trims, including a partial final packet.
        let options = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let reader = MpaReader::try_new(source, &options).ok()?;
        let params = &reader.default_track()?.codec_params;
        let remaining = params.n_frames?;
        if remaining == 0
            || params.sample_rate? != HZ
            || params.channels?.count() != 2
            || params.delay.is_none()
            || params.padding.is_none()
        {
            return None;
        }
        let decoder = MpaDecoder::try_new(params, &Default::default()).ok()?;
        Some(Box::new(Self {
            music,
            reader,
            decoder,
            packet: [[0.; 2]; 1152],
            cursor: 0,
            available: 0,
            remaining,
        }))
    }

    fn refill(&mut self) -> Option<()> {
        let packet = self.reader.next_packet().ok()?;
        let AudioBufferRef::F32(samples) = self.decoder.decode(&packet).ok()? else {
            return None;
        };
        self.available = samples.frames();
        self.cursor = 0;
        if self.available == 0
            || self.available > self.packet.len()
            || self.available as u64 > self.remaining
        {
            return None;
        }
        for ((frame, l), r) in self
            .packet
            .iter_mut()
            .zip(samples.chan(0))
            .zip(samples.chan(1))
        {
            *frame = [*l, *r];
        }
        Some(())
    }
    fn next(&mut self) -> Option<Frame> {
        if self.remaining == 0 {
            *self = *Self::open(self.music)?;
        }
        if self.cursor == self.available {
            self.refill()?;
        }
        let f = self.packet[self.cursor];
        self.cursor += 1;
        self.remaining -= 1;
        Some(f)
    }
}

#[derive(Default)]
pub(super) struct Player {
    current: Option<Box<Song>>,
    prior: Option<Box<Song>>,
    fade: f32,
}

impl Player {
    /// A reversal keeps both playheads. For a third request, finish the old
    /// transition in at most 80 ms before opening the latest destination.
    pub fn render(&mut self, target: Music, out: &mut Block) -> Option<()> {
        let mut step = 1. / (1.25 * HZ as f32);
        if self.current.as_ref().map(|s| s.music) != Some(target) {
            if self.prior.as_ref().is_some_and(|s| s.music == target) {
                std::mem::swap(&mut self.current, &mut self.prior);
                self.fade = 1. - self.fade;
            } else if self.prior.is_some() {
                step = 1. / (0.08 * HZ as f32);
            } else {
                let incoming = Song::open(target)?;
                self.prior = self.current.replace(incoming);
                self.fade = 0.;
            }
        }
        if self.prior.is_none() {
            // Start promptly after the first device callback.
            step = 1. / (0.08 * HZ as f32);
        }
        let song = self.current.as_mut()?;
        for frame in out {
            let new = song.next()?;
            if self.fade >= 1. {
                *frame = new;
                continue;
            }
            let old = match &mut self.prior {
                Some(song) => song.next()?,
                None => [0.; 2],
            };
            let t = self.fade;
            // Constant-power approximation for two uncorrelated tracks.
            let k = 1. + 1.6 * t * (1. - t);
            *frame = std::array::from_fn(|i| k * (old[i] * (1. - t) + new[i] * t));
            self.fade = (t + step).min(1.);
            if self.fade >= 1. {
                self.prior = None;
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;
