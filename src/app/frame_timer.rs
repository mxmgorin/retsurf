//! Paint timing for `[debug] frame_timing`.

use crate::platform::window::CompositeTiming;
use std::time::{Duration, Instant};

/// How often [`FrameTimer`] logs its averages.
const FRAME_REPORT_INTERVAL: Duration = Duration::from_secs(1);

/// Rolling paint timing for `[debug] frame_timing`, split into the two halves
/// that cost differently on a GPU-less device: rasterizing the page (WebRender,
/// swgl in software mode) and drawing the chrome over it and presenting.
pub(super) struct FrameTimer {
    enabled: bool,
    frames: u32,
    /// Loop passes that built the UI, which is more than `frames`: a pass whose
    /// picture came out identical is not drawn (see [`AppUi::take_frame_dirty`](crate::ui::AppUi::take_frame_dirty)).
    passes: u32,
    page: Duration,
    /// Building egui's shapes — the layout pass, before anything is rasterized.
    ui: Duration,
    chrome: Duration,
    /// The software backend's own split of `chrome`; `None` on GL, which leaves
    /// the work to the driver and has nothing to report.
    composite: Option<CompositeTiming>,
    since: Instant,
}

impl FrameTimer {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            frames: 0,
            passes: 0,
            page: Duration::ZERO,
            ui: Duration::ZERO,
            chrome: Duration::ZERO,
            composite: None,
            since: Instant::now(),
        }
    }

    /// The start of a timed half, or `None` when timing is off — which is what
    /// keeps a disabled timer down to one branch per frame.
    #[inline]
    pub(super) fn mark(&self) -> Option<Instant> {
        self.enabled.then(Instant::now)
    }

    #[inline]
    pub(super) fn page_done(&mut self, at: Option<Instant>) {
        if let Some(at) = at {
            self.page += at.elapsed();
        }
    }

    #[inline]
    pub(super) fn ui_done(&mut self, at: Option<Instant>) {
        if let Some(at) = at {
            self.ui += at.elapsed();
            self.passes += 1;
        }
    }

    #[inline]
    pub(super) fn chrome_done(&mut self, at: Option<Instant>, composite: Option<CompositeTiming>) {
        let Some(at) = at else { return };
        self.chrome += at.elapsed();
        if let Some(split) = composite {
            self.composite
                .get_or_insert_with(Default::default)
                .add(split);
        }
        self.frames += 1;
    }

    /// Report the interval just ended. Driven once per loop pass rather than per
    /// frame, so a browser that has stopped drawing still reports the frames it
    /// drew — seeing that number reach zero is the whole point of it.
    pub(super) fn tick(&mut self) {
        if !self.enabled || self.since.elapsed() < FRAME_REPORT_INTERVAL {
            return;
        }
        if self.frames == 0 {
            // Idle is the expected state and does not need a line a second
            // written to an SD card to say so.
            self.since = Instant::now();
            return;
        }
        let per = |total: Duration| total.as_secs_f32() * 1000.0 / self.frames as f32;
        // The UI pass runs whether or not the frame is drawn, so it averages over
        // the passes rather than the frames.
        let per_pass = |total: Duration| total.as_secs_f32() * 1000.0 / self.passes.max(1) as f32;
        let split = match self.composite {
            Some(c) => format!(
                " [page {:.1} tess {:.1} tex {:.1} raster {:.1} upload {:.1} present {:.1}]",
                per(c.page),
                per(c.tessellate),
                per(c.textures),
                per(c.chrome),
                per(c.upload),
                per(c.present)
            ),
            None => String::new(),
        };
        log::info!(
            "frame timing: page {:.1} ms, ui {:.1} ms, chrome+present {:.1} ms ({} frames, {} passes){}",
            per(self.page),
            per_pass(self.ui),
            per(self.chrome),
            self.frames,
            self.passes,
            split
        );
        *self = Self::new(self.enabled);
    }
}
