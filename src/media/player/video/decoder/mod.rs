//! H.264 decoder backends behind one interface.

mod openh264;

use self::openh264::OpenH264Decoder;
use super::frame::Frame;

/// A decoder implementation for an H.264 stream.
#[derive(Clone, Copy, Debug)]
pub(super) enum Backend {
    OpenH264,
}

impl Backend {
    /// Opens a decoder primed with the stream's Annex-B parameter sets; returns the error if it
    /// cannot start.
    pub(super) fn open(self, headers: &[u8]) -> Result<Box<dyn Decode>, String> {
        Ok(match self {
            Self::OpenH264 => Box::new(OpenH264Decoder::open(headers).map_err(|e| e.to_string())?),
        })
    }
}

/// An open decoder of one backend.
pub(super) trait Decode {
    /// Decodes an Annex-B access unit shown at `pts` seconds and passes every picture it completes
    /// to `out`; returns the error for a unit the decoder rejects.
    fn decode(&mut self, annexb: &[u8], pts: f64, out: &mut dyn FnMut(Frame))
    -> Result<(), String>;

    /// Passes the pictures still held for reordering to `out`, ending the stream.
    fn finish(self: Box<Self>, out: &mut dyn FnMut(Frame));
}
