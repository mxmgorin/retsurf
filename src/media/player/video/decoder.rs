use std::cmp::Reverse;
use std::collections::BinaryHeap;

use openh264::OpenH264API;
use openh264::decoder::{DecodedYUV, Decoder, DecoderConfig, Flush};
use openh264::formats::YUVSource;

use super::frame::{Frame, Plane};

/// An openh264 decoder that stamps every picture it outputs with its presentation time.
pub(super) struct H264Decoder {
    inner: Decoder,
    /// openh264 emits pictures in display order with a reorder delay, so each
    /// output gets the smallest PTS still outstanding, not its packet's.
    pending_pts: BinaryHeap<Reverse<i64>>,
}

impl H264Decoder {
    /// Opens a decoder primed with the stream's Annex-B parameter sets; returns the error if
    /// openh264 cannot start.
    pub(super) fn open(headers: &[u8]) -> Result<Self, openh264::Error> {
        // Mid-stream flushing corrupts B-frame reordering; frames
        // are pulled out only by later packets and flush_remaining.
        let config = DecoderConfig::new().flush_after_decode(Flush::NoFlush);
        let mut inner = Decoder::with_api_config(OpenH264API::from_source(), config)?;
        if let Err(e) = inner.decode(headers) {
            log::warn!("video: stream headers rejected: {e}");
        }
        Ok(Self {
            inner,
            pending_pts: BinaryHeap::new(),
        })
    }

    /// Decodes an Annex-B access unit shown at `pts` seconds and passes every picture it completes
    /// to `out`; returns the error for a unit openh264 rejects.
    pub(super) fn decode(
        &mut self,
        annexb: &[u8],
        pts: f64,
        mut out: impl FnMut(Frame),
    ) -> Result<(), openh264::Error> {
        self.pending_pts.push(Reverse((pts * 1e6) as i64));
        if let Some(yuv) = self.inner.decode(annexb)? {
            let stamp = self
                .pending_pts
                .pop()
                .map_or(pts, |Reverse(us)| us as f64 / 1e6);
            out(copy_picture(&yuv, stamp));
        }
        Ok(())
    }

    /// Passes the pictures still held for reordering to `out`, ending the stream.
    pub(super) fn finish(mut self, mut out: impl FnMut(Frame)) {
        let Ok(pictures) = self.inner.flush_remaining() else {
            return;
        };
        let mut last = 0.0;
        for yuv in pictures {
            let stamp = self
                .pending_pts
                .pop()
                .map_or(last + 1.0 / 60.0, |Reverse(us)| us as f64 / 1e6);
            last = stamp;
            out(copy_picture(&yuv, stamp));
        }
    }
}

/// Copies an openh264 picture into a frame shown at `pts` seconds.
fn copy_picture(yuv: &DecodedYUV, pts: f64) -> Frame {
    let (sy, su, sv) = yuv.strides();
    Frame::copy_yuv420(
        pts,
        yuv.dimensions(),
        [
            Plane::planar(yuv.y(), sy),
            Plane::planar(yuv.u(), su),
            Plane::planar(yuv.v(), sv),
        ],
    )
}
