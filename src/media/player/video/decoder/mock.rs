//! A scripted decoder backend for the chain tests.

use std::collections::VecDeque;

use super::Decode;
use crate::media::player::video::frame::{Frame, Plane};

/// What a mock backend does: whether it starts, which unit it rejects, how many pictures it holds.
#[derive(Clone, Copy, Debug)]
pub(in crate::media::player::video) struct Script {
    pub(super) fails_to_start: bool,
    /// Counted from the decoder's start.
    pub(super) rejects_unit: Option<usize>,
    /// Pictures held back for reordering before the first comes out.
    pub(super) reorder: usize,
}

impl Script {
    pub(super) const STARTS: Self = Self {
        fails_to_start: false,
        rejects_unit: None,
        reorder: 0,
    };
}

/// A decoder that outputs a blank picture for every unit it accepts, stamped with the unit's time.
pub(super) struct MockDecoder {
    script: Script,
    units: usize,
    held: VecDeque<f64>,
}

impl MockDecoder {
    pub(super) fn open(script: Script) -> Result<Self, String> {
        if script.fails_to_start {
            return Err("scripted start failure".into());
        }
        Ok(Self {
            script,
            units: 0,
            held: VecDeque::new(),
        })
    }
}

impl Decode for MockDecoder {
    fn decode(&mut self, _: &[u8], pts: f64, out: &mut dyn FnMut(Frame)) -> Result<(), String> {
        let unit = self.units;
        self.units += 1;
        if self.script.rejects_unit == Some(unit) {
            return Err("scripted unit rejection".into());
        }
        self.held.push_back(pts);
        if self.held.len() > self.script.reorder
            && let Some(due) = self.held.pop_front()
        {
            out(blank(due));
        }
        Ok(())
    }

    fn finish(self: Box<Self>, out: &mut dyn FnMut(Frame)) {
        self.held.into_iter().map(blank).for_each(out);
    }
}

/// A black 2x2 picture shown at `pts` seconds.
fn blank(pts: f64) -> Frame {
    Frame::copy_yuv420(
        pts,
        (2, 2),
        [
            Plane::planar(&[0; 4], 2),
            Plane::planar(&[128], 1),
            Plane::planar(&[128], 1),
        ],
    )
}
