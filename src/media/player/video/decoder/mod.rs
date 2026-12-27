//! H.264 decoder backends behind one interface.

#[cfg(test)]
mod mock;
mod openh264;
#[cfg(test)]
mod tests;

#[cfg(test)]
use self::mock::{MockDecoder, Script};
use self::openh264::OpenH264Decoder;
use super::frame::Frame;

/// A decoder implementation for an H.264 stream.
#[derive(Clone, Copy, Debug)]
pub(super) enum Backend {
    OpenH264,
    #[cfg(test)]
    Mock(Script),
}

impl Backend {
    /// This platform's backends, most preferred first.
    pub(super) fn preferred() -> Vec<Self> {
        vec![Self::OpenH264]
    }

    /// Opens a decoder primed with the stream's Annex-B parameter sets; returns the error if it
    /// cannot start.
    fn open(self, headers: &[u8]) -> Result<Box<dyn Decode>, String> {
        Ok(match self {
            Self::OpenH264 => Box::new(OpenH264Decoder::open(headers).map_err(|e| e.to_string())?),
            #[cfg(test)]
            Self::Mock(script) => Box::new(MockDecoder::open(script)?),
        })
    }
}

/// An open decoder of one backend.
trait Decode {
    /// Decodes an Annex-B access unit shown at `pts` seconds and passes every picture it completes
    /// to `out`; returns the error for a unit the decoder rejects.
    fn decode(&mut self, annexb: &[u8], pts: f64, out: &mut dyn FnMut(Frame))
    -> Result<(), String>;

    /// Passes the pictures still held for reordering to `out`, ending the stream.
    fn finish(self: Box<Self>, out: &mut dyn FnMut(Frame));
}

/// Every backend failed to start.
#[derive(Debug)]
pub(super) struct NoDecoder;

/// A stream's decoder: the first backend that starts, in order of preference.
pub(super) struct DecoderChain {
    backends: Vec<Backend>,
    /// The backend the next keyframe opens; the ones before it failed to start.
    current: usize,
    active: Option<Box<dyn Decode>>,
    headers: Vec<u8>,
}

impl DecoderChain {
    /// A chain over `backends` for a stream whose Annex-B parameter sets are `headers`.
    pub(super) fn new(backends: Vec<Backend>, headers: Vec<u8>) -> Self {
        Self {
            backends,
            current: 0,
            active: None,
            headers,
        }
    }

    /// Decodes an access unit shown at `pts` seconds and passes every picture it completes to
    /// `out`. With no decoder open, a keyframe opens one and other units are skipped.
    /// Returns `NoDecoder` once every backend has failed to start.
    pub(super) fn decode(
        &mut self,
        annexb: &[u8],
        pts: f64,
        keyframe: bool,
        mut out: impl FnMut(Frame),
    ) -> Result<(), NoDecoder> {
        if self.active.is_none() {
            if !keyframe {
                return Ok(());
            }
            self.active = Some(self.open()?);
        }
        // Corrupt bitstream: rebuild at the next keyframe.
        if let Some(active) = self.active.as_mut()
            && let Err(e) = active.decode(annexb, pts, &mut out)
        {
            log::debug!("video: decode failed: {e}");
            self.active = None;
        }
        Ok(())
    }

    /// Closes the open decoder, so the next keyframe opens one; returns whether one was open.
    pub(super) fn close(&mut self) -> bool {
        self.active.take().is_some()
    }

    /// Passes the pictures the open decoder still holds to `out`, closing it.
    pub(super) fn finish(&mut self, mut out: impl FnMut(Frame)) {
        if let Some(active) = self.active.take() {
            active.finish(&mut out);
        }
    }

    /// Opens the first backend from `current` on that starts.
    fn open(&mut self) -> Result<Box<dyn Decode>, NoDecoder> {
        while let Some(&backend) = self.backends.get(self.current) {
            match backend.open(&self.headers) {
                Ok(decoder) => {
                    log::debug!("video: decoding with {backend:?}");
                    return Ok(decoder);
                }
                Err(e) => {
                    log::warn!("video: {backend:?} failed to start: {e}");
                    self.current += 1;
                }
            }
        }
        Err(NoDecoder)
    }
}
