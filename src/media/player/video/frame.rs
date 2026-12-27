//! Decoded pictures as tight YUV planes.

use std::sync::Arc;

use servo_malloc_size_of::{MallocConditionalSizeOf, MallocSizeOf, MallocSizeOfOps};
use servo_media::player::video::{Buffer, VideoFrame, VideoFrameData};
use yuv::{YuvPlanarImage, YuvRange, YuvStandardMatrix, yuv420_to_bgra};

/// One plane of a decoded picture: rows lie `row_stride` bytes apart, samples `pixel_stride`.
pub(super) struct Plane<'a> {
    pub(super) data: &'a [u8],
    pub(super) row_stride: usize,
    pub(super) pixel_stride: usize,
}

impl<'a> Plane<'a> {
    /// A plane whose samples lie next to each other.
    pub(super) fn planar(data: &'a [u8], row_stride: usize) -> Self {
        Self {
            data,
            row_stride,
            pixel_stride: 1,
        }
    }

    /// Copies the top-left `width` x `height` samples; returns them without row padding.
    fn tight(&self, width: usize, height: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(width * height);
        for row in self.data.chunks(self.row_stride).take(height) {
            if self.pixel_stride == 1 {
                out.extend_from_slice(&row[..width]);
            } else {
                out.extend(row.iter().step_by(self.pixel_stride).take(width));
            }
        }
        out
    }
}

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
    /// Copies 4:2:0 Y, U and V planes into a frame shown at `pts` seconds.
    pub(super) fn copy_yuv420(
        pts: f64,
        (width, height): (usize, usize),
        [y, u, v]: [Plane; 3],
    ) -> Self {
        let (cw, ch) = (width.div_ceil(2), height.div_ceil(2));
        Self {
            pts_us: (pts * 1e6) as i64,
            width,
            height,
            y: y.tight(width, height),
            u: u.tight(cw, ch),
            v: v.tight(cw, ch),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_interleaved_chroma() {
        let y = [1, 2, 3, 4, 0, 0, 5, 6, 7, 8, 0, 0];
        let uv = [10, 20, 11, 21, 0, 0];
        let frame = Frame::copy_yuv420(
            0.0,
            (4, 2),
            [
                Plane::planar(&y, 6),
                Plane {
                    data: &uv,
                    row_stride: 6,
                    pixel_stride: 2,
                },
                Plane {
                    data: &uv[1..],
                    row_stride: 6,
                    pixel_stride: 2,
                },
            ],
        );
        assert_eq!(frame.y, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(frame.u, [10, 11]);
        assert_eq!(frame.v, [20, 21]);
    }
}
