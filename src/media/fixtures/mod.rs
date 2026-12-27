//! Media test inputs, a synthesized tone and recorded H.264 clips, and the polling
//! wait for tests that watch a thread.

use std::thread;
use std::time::{Duration, Instant};

/// How long a wait may take before the test fails.
const PATIENCE: Duration = Duration::from_secs(10);
/// How often waits poll.
const POLL: Duration = Duration::from_millis(2);

/// Polls `done` until it holds; fails the test once [`PATIENCE`] runs out.
pub(super) fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(POLL);
    }
}

/// Test tone frequency; odd on purpose so resampling errors shift it visibly.
pub(super) const TONE_HZ: f32 = 441.0;

pub(super) const TONE_PEAK: f32 = 0.5;

/// Clips from `make.sh`: H.264 with an AAC track, and the same video alone.
pub(super) const AV_CLIP: &[u8] = include_bytes!("av.mp4");
pub(super) const VIDEO_CLIP: &[u8] = include_bytes!("v.mp4");
pub(super) const VIDEO_SECONDS: f64 = 1.0;
pub(super) const VIDEO_FRAMES: usize = 30;
pub(super) const VIDEO_SIZE: (i32, i32) = (64, 64);

/// A 16-bit PCM wav holding a [`TONE_HZ`] sine, the same tone on every channel.
pub(super) fn synth_wav(rate: u32, channels: u16, frames: u32) -> Vec<u8> {
    let data_len = frames * u32::from(channels) * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for frame in 0..frames {
        let sample = tone_pcm(rate, frame);
        for _ in 0..channels {
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }
    out
}

/// The tone's sample at `frame` of a [`synth_wav`] clip as the decoder hands it over.
pub(super) fn tone_sample(rate: u32, frame: u32) -> f32 {
    f32::from(tone_pcm(rate, frame)) / -f32::from(i16::MIN)
}

/// The tone's 16-bit sample at `frame` of a clip at `rate`.
fn tone_pcm(rate: u32, frame: u32) -> i16 {
    let phase = std::f32::consts::TAU * TONE_HZ * frame as f32 / rate as f32;
    (phase.sin() * TONE_PEAK * f32::from(i16::MAX)) as i16
}
