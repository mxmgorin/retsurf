//! Decoded pictures as tight YUV planes.

use std::sync::{Arc, OnceLock};

use servo_malloc_size_of::{MallocConditionalSizeOf, MallocSizeOf, MallocSizeOfOps};
use servo_media::player::video::{
    Buffer, VideoFrame, VideoFrameData, YuvColorSpace, YuvFrameData, YuvRange,
};
use yuv::{YuvPlanarImage, YuvStandardMatrix, yuv420_to_bgra};

/// The shortest frame taken as HD video, whose colors are BT.709; shorter ones are BT.601.
const HD_HEIGHT: usize = 720;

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
    y: Arc<Vec<u8>>,
    u: Arc<Vec<u8>>,
    v: Arc<Vec<u8>>,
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
            y: Arc::new(y.tight(width, height)),
            u: Arc::new(u.tight(cw, ch)),
            v: Arc::new(v.tight(cw, ch)),
        }
    }

    pub(super) fn pts(&self) -> f64 {
        self.pts_us as f64 / 1e6
    }

    /// Wraps the frame's planes, uncopied, as a YUV video frame; returns `None` if servo-media
    /// rejects it.
    pub(super) fn to_video_frame(&self) -> Option<VideoFrame> {
        let color_space = if self.height >= HD_HEIGHT {
            YuvColorSpace::Rec709
        } else {
            YuvColorSpace::Rec601
        };
        let buffer = YuvBuffer {
            width: self.width,
            height: self.height,
            planes: YuvFrameData {
                y: self.y.clone(),
                u: self.u.clone(),
                v: self.v.clone(),
                color_space,
                range: YuvRange::Limited,
            },
            bgra: OnceLock::new(),
        };
        VideoFrame::new(self.width as i32, self.height as i32, Arc::new(buffer))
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

/// A frame's planes as servo-media holds them; BGRA8 is built on the first request and kept.
struct YuvBuffer {
    width: usize,
    height: usize,
    planes: YuvFrameData,
    bgra: OnceLock<Option<Arc<Vec<u8>>>>,
}

impl YuvBuffer {
    /// Converts the planes to tight BGRA8; returns `None` if the conversion fails.
    fn convert_to_bgra(&self) -> Option<Arc<Vec<u8>>> {
        let (w, h) = (self.width, self.height);
        let planar = YuvPlanarImage {
            y_plane: &self.planes.y,
            y_stride: w as u32,
            u_plane: &self.planes.u,
            u_stride: w.div_ceil(2) as u32,
            v_plane: &self.planes.v,
            v_stride: w.div_ceil(2) as u32,
            width: w as u32,
            height: h as u32,
        };
        let matrix = match self.planes.color_space {
            YuvColorSpace::Rec601 => YuvStandardMatrix::Bt601,
            YuvColorSpace::Rec709 => YuvStandardMatrix::Bt709,
            YuvColorSpace::Rec2020 => YuvStandardMatrix::Bt2020,
        };
        let range = match self.planes.range {
            YuvRange::Limited => yuv::YuvRange::Limited,
            YuvRange::Full => yuv::YuvRange::Full,
        };
        let mut bgra = vec![0; w * h * 4];
        if let Err(e) = yuv420_to_bgra(&planar, &mut bgra, (w * 4) as u32, range, matrix) {
            log::debug!("video: conversion failed: {e}");
            return None;
        }
        Some(Arc::new(bgra))
    }
}

impl MallocSizeOf for YuvBuffer {
    /// Conditional: the frame data shares these allocations.
    fn size_of(&self, ops: &mut MallocSizeOfOps) -> usize {
        let bgra = self.bgra.get().and_then(Option::as_ref);
        self.planes.size_of(ops) + bgra.map_or(0, |bgra| bgra.conditional_size_of(ops))
    }
}

impl Buffer for YuvBuffer {
    fn to_vec(&self) -> Option<VideoFrameData> {
        Some(VideoFrameData::Yuv(self.planes.clone()))
    }

    fn to_bgra(&self) -> Option<Arc<Vec<u8>>> {
        self.bgra.get_or_init(|| self.convert_to_bgra()).clone()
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
        assert_eq!(*frame.y, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(*frame.u, [10, 11]);
        assert_eq!(*frame.v, [20, 21]);
    }
}
