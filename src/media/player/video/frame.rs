use std::sync::Arc;

use servo_malloc_size_of::{MallocConditionalSizeOf, MallocSizeOf, MallocSizeOfOps};
use servo_media::player::video::{Buffer, VideoFrame, VideoFrameData};
use yuv::{YuvPlanarImage, YuvRange, YuvStandardMatrix, yuv420_to_bgra};

/// A decoded frame waiting for its presentation time; tight YUV 420 planes.
pub(super) struct Frame {
    pts_us: i64,
    width: usize,
    height: usize,
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}

impl Frame {
    /// Copies I420 planes whose rows lie `strides` bytes apart into a frame shown at `pts` seconds.
    pub(super) fn copy_i420(
        pts: f64,
        (width, height): (usize, usize),
        [y, u, v]: [&[u8]; 3],
        [sy, su, sv]: [usize; 3],
    ) -> Self {
        let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
        let tight = |src: &[u8], stride: usize, w: usize, h: usize| {
            let mut out = Vec::with_capacity(w * h);
            for row in 0..h {
                out.extend_from_slice(&src[row * stride..row * stride + w]);
            }
            out
        };
        Self {
            pts_us: (pts * 1e6) as i64,
            width,
            height,
            y: tight(y, sy, width, height),
            u: tight(u, su, cw, ch),
            v: tight(v, sv, cw, ch),
        }
    }

    pub(super) fn pts(&self) -> f64 {
        self.pts_us as f64 / 1e6
    }

    /// Converts the frame to a BGRA8 video frame; returns `None` if conversion fails.
    pub(super) fn to_video_frame(&self) -> Option<VideoFrame> {
        let (w, h) = (self.width, self.height);
        let planar = YuvPlanarImage {
            y_plane: &self.y,
            y_stride: w as u32,
            u_plane: &self.u,
            u_stride: w.div_ceil(2) as u32,
            v_plane: &self.v,
            v_stride: w.div_ceil(2) as u32,
            width: w as u32,
            height: h as u32,
        };
        let matrix = if h >= 720 {
            YuvStandardMatrix::Bt709
        } else {
            YuvStandardMatrix::Bt601
        };
        let mut bgra = vec![0; w * h * 4];
        if let Err(e) = yuv420_to_bgra(
            &planar,
            &mut bgra,
            (w * 4) as u32,
            YuvRange::Limited,
            matrix,
        ) {
            log::debug!("video: conversion failed: {e}");
            return None;
        }
        VideoFrame::new(w as i32, h as i32, Arc::new(BgraBuffer(Arc::new(bgra))))
    }
}

impl PartialEq for Frame {
    fn eq(&self, other: &Self) -> bool {
        self.pts_us == other.pts_us
    }
}
impl Eq for Frame {}
impl PartialOrd for Frame {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Frame {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.pts_us.cmp(&other.pts_us)
    }
}

struct BgraBuffer(Arc<Vec<u8>>);

impl MallocSizeOf for BgraBuffer {
    /// Conditional: the frame data shares this allocation.
    fn size_of(&self, ops: &mut MallocSizeOfOps) -> usize {
        self.0.conditional_size_of(ops)
    }
}

impl Buffer for BgraBuffer {
    fn to_vec(&self) -> Option<VideoFrameData> {
        Some(VideoFrameData::Raw(self.0.clone()))
    }
}
