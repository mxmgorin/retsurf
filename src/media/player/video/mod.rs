//! `<video>`: H.264 decode (openh264) and frame presentation for [`super::player`].
//!
//! The demux thread routes video packets here over a bounded channel; this
//! module's thread decodes them and presents each picture against the
//! player's clock. Frames are kept as YUV and converted to the BGRA8 WebRender
//! wants only when actually shown.
//!
//! [`avcc`] turns MP4 samples into Annex-B access units, [`decoder`] decodes
//! them into [`frame::Frame`]s, and [`present`] shows each one when it falls due.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use servo_media::player::video::VideoFrameRenderer;

mod avcc;
mod decoder;
mod frame;
mod present;

use self::avcc::AvccFormat;
use self::decoder::H264Decoder;
use self::present::{PACE_MIN, Pace, Presenter};
use super::Shared;

/// Compressed packets buffered ahead of the decoder; the demux thread's send
/// blocking on a full channel is the video-only pacing. Sized to hold a whole
/// GOP so a post-seek catch-up burst never triggers the lag-drop policy.
const CHANNEL_PACKETS: usize = 256;

/// How long a full channel may stall the demuxer before video is declared
/// lagging; the audio side has ~1 s of PCM buffered to ride this out.
const SEND_PATIENCE: Duration = Duration::from_millis(250);

pub(crate) enum VideoMsg {
    Packet {
        epoch: u64,
        pts: f64,
        annexb: Vec<u8>,
        keyframe: bool,
    },
    Eos {
        epoch: u64,
    },
}

/// Seek marker shared between the demux thread (bumps) and the video thread
/// (drops stale packets, resyncs the decoder).
pub(crate) struct FlushPoint {
    epoch: AtomicU64,
    target_bits: AtomicU64,
}

impl FlushPoint {
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    pub(crate) fn flush_to(&self, target: f64) {
        self.target_bits.store(target.to_bits(), Ordering::SeqCst);
        self.epoch.fetch_add(1, Ordering::SeqCst);
    }

    fn target(&self) -> f64 {
        f64::from_bits(self.target_bits.load(Ordering::SeqCst))
    }
}

/// The demux thread's handle to the video thread.
pub(crate) struct VideoPipeline {
    tx: SyncSender<VideoMsg>,
    pub(crate) flush: Arc<FlushPoint>,
    done: Arc<AtomicBool>,
    format: AvccFormat,
}

impl VideoPipeline {
    /// `extra_data` is the container's AVCDecoderConfigurationRecord.
    pub(crate) fn spawn(
        shared: Arc<Shared>,
        renderer: Arc<Mutex<dyn VideoFrameRenderer>>,
        extra_data: &[u8],
    ) -> Option<Self> {
        let format = AvccFormat::parse(extra_data)?;
        let (tx, rx) = mpsc::sync_channel(CHANNEL_PACKETS);
        let flush = Arc::new(FlushPoint {
            epoch: AtomicU64::new(0),
            target_bits: AtomicU64::new(0f64.to_bits()),
        });
        let done = Arc::new(AtomicBool::new(false));

        let headers = format.headers.clone();
        let (flush_, done_) = (flush.clone(), done.clone());
        let spawned = thread::Builder::new()
            .name("video-player".into())
            .spawn(move || video_thread(shared, renderer, rx, flush_, done_, headers));
        if let Err(e) = spawned {
            log::warn!("video: could not spawn the decoder thread: {e}");
            return None;
        }
        Some(Self {
            tx,
            flush,
            done,
            format,
        })
    }

    /// Converts an MP4 sample and queues it. `block` is the video-only pacing
    /// mode; without it a full channel reports `false` so the caller can drop
    /// until the next keyframe (`need_keyframe` re-syncs after such a drop).
    pub(crate) fn send_sample(
        &self,
        pts: f64,
        sample: &[u8],
        block: bool,
        need_keyframe: bool,
    ) -> bool {
        let (annexb, keyframe) = self.format.to_annexb(sample);
        if need_keyframe && !keyframe {
            return false;
        }
        let mut msg = VideoMsg::Packet {
            epoch: self.flush.epoch(),
            pts,
            annexb,
            keyframe,
        };
        if block {
            return self.tx.send(msg).is_ok();
        }
        let deadline = std::time::Instant::now() + SEND_PATIENCE;
        loop {
            match self.tx.try_send(msg) {
                Ok(()) => return true,
                Err(TrySendError::Full(back)) => {
                    if std::time::Instant::now() >= deadline {
                        return false;
                    }
                    msg = back;
                    thread::sleep(PACE_MIN);
                }
                // Thread gone; pretend sent so the demuxer stops caring.
                Err(TrySendError::Disconnected(_)) => return true,
            }
        }
    }

    /// `true` once every frame of the current epoch has been presented.
    pub(crate) fn is_done(&self) -> bool {
        self.done.load(Ordering::SeqCst)
    }

    /// Whether an MP4 sample carries an IDR; the demuxer's seek scan needs it.
    pub(crate) fn is_keyframe(&self, sample: &[u8]) -> bool {
        self.format.to_annexb(sample).1
    }

    pub(crate) fn send_eos(&self) {
        let _ = self.tx.send(VideoMsg::Eos {
            epoch: self.flush.epoch(),
        });
    }
}

fn video_thread(
    shared: Arc<Shared>,
    renderer: Arc<Mutex<dyn VideoFrameRenderer>>,
    rx: Receiver<VideoMsg>,
    flush: Arc<FlushPoint>,
    done: Arc<AtomicBool>,
    headers: Vec<u8>,
) {
    let mut decoder: Option<H264Decoder> = None;
    let mut epoch = 0u64;
    let mut presenter = Presenter::new(shared.clone(), renderer);

    while let Ok(msg) = rx.recv() {
        if shared.is_quit() {
            break;
        }
        let msg_epoch = match &msg {
            VideoMsg::Packet { epoch, .. } | VideoMsg::Eos { epoch } => *epoch,
        };
        if msg_epoch < flush.epoch() {
            continue;
        }
        if msg_epoch > epoch {
            // A seek: resync at the next IDR, drop everything queued.
            epoch = msg_epoch;
            decoder = None;
            presenter.reset(flush.target());
            done.store(false, Ordering::SeqCst);
        }

        match msg {
            VideoMsg::Packet {
                pts,
                annexb,
                keyframe,
                ..
            } => {
                log::trace!("video: packet {pts:.3}s keyframe={keyframe}");
                if decoder.is_none() {
                    if !keyframe {
                        continue;
                    }
                    match H264Decoder::open(&headers) {
                        Ok(fresh) => decoder = Some(fresh),
                        Err(e) => {
                            log::warn!("video: decoder init failed: {e}");
                            break;
                        }
                    }
                }
                let Some(active) = decoder.as_mut() else {
                    continue;
                };
                // Corrupt bitstream: rebuild at the next keyframe.
                if let Err(e) = active.decode(&annexb, pts, |frame| presenter.queue(frame)) {
                    log::debug!("video: decode failed: {e}");
                    decoder = None;
                }
                presenter.present_due(epoch, &flush, false);
            }
            VideoMsg::Eos { .. } => {
                if let Some(active) = decoder.take() {
                    active.finish(|frame| presenter.queue(frame));
                }
                if matches!(presenter.present_due(epoch, &flush, true), Pace::Drained) {
                    done.store(true, Ordering::SeqCst);
                    shared.notify_work();
                }
            }
        }
    }
    // Never leave the demuxer waiting on a dead pipeline.
    done.store(true, Ordering::SeqCst);
    shared.notify_work();
}
