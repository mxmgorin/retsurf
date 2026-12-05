//! The Retro theme's Home mark: the brand sun and `RETSURF` in block letters, a
//! square a text cell wide per pixel, the letters casting a one-pixel shadow down
//! and right, over a wave drawn in half-size pixels. Its colours are the
//! wordmark's: `RET` in ink, `SURF` warm over its top rows and accent below.

use super::theme::{palette, RETRO_CELL};
use egui_sdl2::egui;

/// The sun, its stripes cut by the sea; rows from the top.
const SUN: [&str; 8] = [
    "...####...",
    ".########.",
    "##########",
    "##########",
    "..........",
    "##########",
    "..........",
    ".########.",
];

/// `R`, twice in the word.
const R: [&str; 7] = [
    "#####.", "##..##", "##..##", "#####.", "##.##.", "##..##", "##..##",
];

/// The letters, in the wordmark's order; rows from the top.
const LETTERS: [[&str; 7]; 7] = [
    R,
    [
        "######", "##....", "##....", "#####.", "##....", "##....", "######",
    ],
    [
        "######", "..##..", "..##..", "..##..", "..##..", "..##..", "..##..",
    ],
    [
        ".#####", "##....", "##....", ".####.", "....##", "....##", "#####.",
    ],
    [
        "##..##", "##..##", "##..##", "##..##", "##..##", "##..##", ".####.",
    ],
    R,
    [
        "######", "##....", "##....", "#####.", "##....", "##....", "##....",
    ],
];

/// How many letters `RET` covers; the rest spell `SURF`.
const RET: usize = 3;
/// Rows of the sun and of `SURF` in their warm top colour; the rest go cooler.
const WARM_ROWS: usize = 3;
/// A letter's width, and how far its shadow falls down and right.
const LETTER_W: usize = R[0].len();
const SHADOW: usize = 1;
/// Air between the sun and the letters, and between two letters.
const SUN_GAP: usize = 3;
const LETTER_GAP: usize = 1;
/// The first letter's column, and each letter's advance.
const LETTERS_AT: usize = SUN[0].len() + SUN_GAP;
const LETTER_STEP: usize = LETTER_W + LETTER_GAP;
/// The mark across, in pixels: the last letter and its shadow included.
const WIDTH_PX: usize = LETTERS_AT + LETTER_STEP * (LETTERS.len() - 1) + LETTER_W + SHADOW;
/// The mark's pixels down, the letters' shadow included.
const HEIGHT_PX: usize = R.len() + SHADOW;
/// One period of the wave under the mark, in pixels half the letters' size,
/// and under the strips' sun.
const WAVE: [&str; 2] = ["..####..", "##....##"];

/// One pixel's side across `width`: a text cell, or less where the mark would not fit.
fn unit(width: f32) -> f32 {
    (width / WIDTH_PX as f32).floor().clamp(1.0, RETRO_CELL.x)
}

/// The mark's height in a column `width` wide: its pixels, a pixel's air, the wave.
pub(super) fn height(width: f32) -> f32 {
    unit(width) * (HEIGHT_PX + 2) as f32
}

/// The mark's size, as large as fits across `width`.
pub(super) fn size(width: f32) -> egui::Vec2 {
    egui::vec2(unit(width) * WIDTH_PX as f32, height(width))
}

/// The mark, allocated centred in `ui`.
pub(super) fn add(ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(size(width), egui::Sense::hover());
    paint(ui.painter(), rect.min, width);
}

/// The mark at its [`size`] for `width`, its top-left at `origin`.
pub(super) fn paint(painter: &egui::Painter, origin: egui::Pos2, width: f32) {
    let unit = unit(width);
    let origin = origin.round();
    let p = palette();
    paint_sun(painter, origin, unit);
    for shadow in [true, false] {
        let fall = if shadow { SHADOW } else { 0 };
        for (i, letter) in LETTERS.iter().enumerate() {
            let left = LETTERS_AT + i * LETTER_STEP + fall;
            for (y, row) in letter.iter().enumerate() {
                let color = match (shadow, i < RET, y < WARM_ROWS) {
                    (true, _, _) => p.deep_teal,
                    (false, true, _) => p.ink,
                    (false, false, true) => p.surf_warm,
                    (false, false, false) => p.accent,
                };
                for x in lit(row) {
                    pixel(painter, origin, unit, left + x, y + fall, color);
                }
            }
        }
    }
    let sea = origin + egui::vec2(0.0, unit * (HEIGHT_PX + 1) as f32);
    paint_wave(painter, sea, unit / 2.0, size(width).x);
}

/// The Retro strips' horizon: the sun in pixels half a text cell across, centred
/// on `sun_x`, over a wave in the same pixels run across `x_range` to `bottom`.
pub(super) fn paint_horizon(
    painter: &egui::Painter,
    x_range: egui::Rangef,
    bottom: f32,
    sun_x: f32,
) {
    let unit = RETRO_CELL.x / 2.0;
    let sea = egui::pos2(x_range.min, bottom - unit * WAVE.len() as f32).round();
    paint_wave(painter, sea, unit, x_range.span());
    let sun = egui::vec2(SUN[0].len() as f32, (SUN.len() + 1) as f32) * unit;
    paint_sun(
        painter,
        (egui::pos2(sun_x - sun.x / 2.0, sea.y - sun.y)).round(),
        unit,
    );
}

/// The sun with its top-left at `origin`, warm over its top rows.
fn paint_sun(painter: &egui::Painter, origin: egui::Pos2, unit: f32) {
    let p = palette();
    for (y, row) in SUN.iter().enumerate() {
        let color = if y < WARM_ROWS {
            p.sun_top
        } else {
            p.surf_warm
        };
        for x in lit(row) {
            pixel(painter, origin, unit, x, y, color);
        }
    }
}

/// [`WAVE`] repeated from `origin` across `width`, in the accent.
fn paint_wave(painter: &egui::Painter, origin: egui::Pos2, unit: f32, width: f32) {
    let across = (width / unit) as usize;
    for (y, row) in WAVE.iter().enumerate() {
        for x in (0..across).filter(|x| row.as_bytes()[x % row.len()] == b'#') {
            pixel(painter, origin, unit, x, y, palette().accent);
        }
    }
}

/// A square `unit` across at pixel `x`, `y` from `origin`.
fn pixel(
    painter: &egui::Painter,
    origin: egui::Pos2,
    unit: f32,
    x: usize,
    y: usize,
    color: egui::Color32,
) {
    let at = origin + egui::vec2(x as f32, y as f32) * unit;
    painter.rect_filled(
        egui::Rect::from_min_size(at, egui::Vec2::splat(unit)),
        0.0,
        color,
    );
}

/// The columns of `row` lit by a `#`.
fn lit(row: &str) -> impl Iterator<Item = usize> + '_ {
    row.bytes()
        .enumerate()
        .filter(|&(_, b)| b == b'#')
        .map(|(x, _)| x)
}
