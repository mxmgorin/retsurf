//! The block logo: the brand sun and `retsurf` in the VGA face's letters, a
//! square a text cell wide at most per pixel, the letters casting a one-pixel
//! shadow down and right, over three wave lines in the accent drawn in
//! half-size pixels. `ret` is in ink, `surf` warm over its top rows and accent
//! below with a row alternating the two between. The sun is in bands of its top
//! colour, warm and the accent, cut by one stripe as thin as a wave pixel, its
//! lowest rows as thin and its foot on the far wave.

use super::theme::{palette, Palette, VGA_CELL};
use egui_sdl2::egui;

/// A colour of the logo, as the palette in force names it.
#[derive(Clone, Copy)]
enum Ink {
    SunTop,
    Warm,
    Accent,
    Text,
    FarWave,
}

impl Ink {
    fn color(self, p: &Palette) -> egui::Color32 {
        match self {
            Ink::SunTop => p.brand.sun_top,
            Ink::Warm => p.brand.warm,
            Ink::Accent => p.accent,
            Ink::Text => p.ink,
            Ink::FarWave => p.brand.far_wave,
        }
    }
}

/// The sun, its foot cut by the sea; rows from the top.
const SUN: [&str; 11] = [
    "....####....",
    "..########..",
    ".##########.",
    ".##########.",
    "############",
    "############",
    "############",
    "############",
    ".##########.",
    ".##########.",
    "..########..",
];
/// Each [`SUN`] row's colour.
const SUN_BANDS: [Ink; SUN.len()] = [
    Ink::SunTop,
    Ink::SunTop,
    Ink::SunTop,
    Ink::SunTop,
    Ink::Warm,
    Ink::Warm,
    Ink::Warm,
    Ink::Accent,
    Ink::Accent,
    Ink::Accent,
    Ink::Accent,
];
/// The [`SUN`] row whose lower part the stripe cuts away.
const SUN_STRIPE_ROW: usize = 8;
/// The [`SUN`] rows at its foot, each a wave pixel tall.
const SUN_THIN_ROWS: usize = 2;
/// How far the sun's foot sits below the letters' foot, in wave pixels: on the
/// crest of the far wave under it.
const SUN_FOOT: usize = 2;

/// `r`, twice in the word.
const R: [&str; 10] = [
    "........", "........", "........", "##.###..", ".###.##.", ".##..##.", ".##.....", ".##.....",
    ".##.....", "####....",
];

/// The letters of `retsurf` in the VGA face, each its full cell wide; rows from
/// the ascenders' top to the baseline.
const LETTERS: [[&str; 10]; 7] = [
    R,
    [
        "........", "........", "........", ".#####..", "##...##.", "#######.", "##......",
        "##......", "##...##.", ".#####..",
    ],
    [
        "...#....", "..##....", "..##....", "######..", "..##....", "..##....", "..##....",
        "..##....", "..##.##.", "...###..",
    ],
    [
        "........", "........", "........", ".#####..", "##...##.", ".##.....", "..###...",
        "....##..", "##...##.", ".#####..",
    ],
    [
        "........", "........", "........", "##..##..", "##..##..", "##..##..", "##..##..",
        "##..##..", "##..##..", ".###.##.",
    ],
    R,
    [
        "..###...", ".##.##..", ".##..#..", ".##.....", "####....", ".##.....", ".##.....",
        ".##.....", ".##.....", "####....",
    ],
];

/// How many letters `ret` covers; the rest spell `surf`.
const RET: usize = 3;
/// Rows of `surf` in warm: the ascenders and the x-height's top. The next row
/// alternates warm and accent; the rest are accent.
const WARM_ROWS: usize = 4;
/// A letter's cell, and how far its shadow falls down and right.
const LETTER_W: usize = R[0].len();
const SHADOW: usize = 1;
/// Air between the sun and the letters.
const SUN_GAP: usize = 3;
/// The first letter's column.
const LETTERS_AT: usize = SUN[0].len() + SUN_GAP;
/// The mark across, in pixels; the last letter's cell holds its shadow.
const WIDTH_PX: usize = LETTERS_AT + LETTER_W * LETTERS.len();
/// The mark's pixels down, the letters' shadow included.
const HEIGHT_PX: usize = R.len() + SHADOW;
const _: () = assert!(SUN.len() <= HEIGHT_PX, "the sun must fit the mark's height");

/// One period of the waves, in pixels half the mark's size: `f` the far wave,
/// `m` the middle one, `n` the near one; rows from the top.
const WAVES: [&str; 11] = [
    "............................fffffffffff.....",
    "ffffff...........fffffffffff...........fffff",
    "......fffffffffff...........................",
    "..........mmmmmmmmmmmmmmmm..................",
    "....mmmmmm................mmmmmm............",
    "mmmm....................nnnnnnnnmmmmmmmmmmmm",
    "...................nnnnnnnnnnnnnnnnnn.......",
    "...............nnnnnnnnn........nnnnnnnnn...",
    "nn........nnnnnnnnn..................nnnnnnn",
    "nnnnnnnnnnnnnnn..........................nnn",
    "..nnnnnnnn..................................",
];
/// Air between the mark and the waves, in their pixels.
const WAVE_GAP: usize = 1;

/// One pixel's side across `width`: a text cell, or less where the mark would not fit.
fn unit(width: f32) -> f32 {
    (width / WIDTH_PX as f32).floor().clamp(1.0, VGA_CELL.x)
}

/// A wave pixel's side under mark pixels `unit` across: half of it, whole so its
/// edges stay sharp.
fn wave_unit(unit: f32) -> f32 {
    (unit / 2.0).floor().max(1.0)
}

/// The mark's height in a column `width` wide: its pixels, then the waves.
pub(super) fn height(width: f32) -> f32 {
    let unit = unit(width);
    unit * HEIGHT_PX as f32 + wave_unit(unit) * (WAVE_GAP + WAVES.len()) as f32
}

/// The mark's size, as large as fits across `width`.
pub(super) fn size(width: f32) -> egui::Vec2 {
    egui::vec2(unit(width) * WIDTH_PX as f32, height(width))
}

/// The mark at its [`size`] for `width`, allocated centred in `ui`.
pub(super) fn add(ui: &mut egui::Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(size(width), egui::Sense::hover());
    paint(ui.painter(), rect.min, width);
}

/// The mark at its [`size`] for `width`, its top-left at `origin`.
pub(super) fn paint(painter: &egui::Painter, origin: egui::Pos2, width: f32) {
    let unit = unit(width);
    let origin = origin.round();
    let p = palette();
    let wave = wave_unit(unit);
    let foot = unit * HEIGHT_PX as f32 + wave * SUN_FOOT as f32;
    paint_sun(
        painter,
        origin + egui::vec2(0.0, foot - sun_height(unit)),
        unit,
    );
    for shadow in [true, false] {
        let fall = if shadow { SHADOW } else { 0 };
        for (i, letter) in LETTERS.iter().enumerate() {
            let left = LETTERS_AT + i * LETTER_W;
            for (y, row) in letter.iter().enumerate() {
                for x in lit(row) {
                    let ink = match (shadow, i < RET) {
                        (true, _) => Ink::FarWave,
                        (false, true) => Ink::Text,
                        (false, false) => surf_ink(left + x, y),
                    };
                    pixel(
                        painter,
                        origin,
                        unit,
                        left + x + fall,
                        y + fall,
                        ink.color(p),
                    );
                }
            }
        }
    }
    let sea = origin + egui::vec2(0.0, unit * HEIGHT_PX as f32 + wave * WAVE_GAP as f32);
    paint_waves(painter, sea, wave, size(width).x);
}

/// The ink of `surf`'s pixel at mark column `x`, row `y`.
fn surf_ink(x: usize, y: usize) -> Ink {
    match y.cmp(&WARM_ROWS) {
        std::cmp::Ordering::Less => Ink::Warm,
        std::cmp::Ordering::Equal if (x + y).is_multiple_of(2) => Ink::Warm,
        _ => Ink::Accent,
    }
}

/// The horizon's height: the sun in pixels half a text cell across, sitting on
/// its waves.
pub(super) fn horizon_height() -> f32 {
    let unit = VGA_CELL.x / 2.0;
    sun_height(unit) + wave_unit(unit) * (WAVE_GAP + WAVES.len()) as f32
}

/// The block logo's horizon, [`horizon_height`] tall: its sun centred on `sun_x`,
/// over its waves run across `x_range` to `bottom`.
pub(super) fn paint_horizon(
    painter: &egui::Painter,
    x_range: egui::Rangef,
    bottom: f32,
    sun_x: f32,
) {
    let unit = VGA_CELL.x / 2.0;
    let wave = wave_unit(unit);
    let sea = egui::pos2(x_range.min, bottom - wave * WAVES.len() as f32).round();
    paint_waves(painter, sea, wave, x_range.span());
    let sun = egui::vec2(SUN[0].len() as f32 * unit, sun_height(unit));
    let sun_bottom = sea.y - wave * WAVE_GAP as f32;
    paint_sun(
        painter,
        egui::pos2(sun_x - sun.x / 2.0, sun_bottom - sun.y).round(),
        unit,
    );
}

/// The sun's height under mark pixels `unit` across.
fn sun_height(unit: f32) -> f32 {
    unit * (SUN.len() - SUN_THIN_ROWS) as f32 + wave_unit(unit) * SUN_THIN_ROWS as f32
}

/// The sun with its top-left at `origin`, each row in its [`SUN_BANDS`] colour, its
/// stripe and its lowest [`SUN_THIN_ROWS`] a wave pixel tall.
fn paint_sun(painter: &egui::Painter, origin: egui::Pos2, unit: f32) {
    let p = palette();
    let wave = wave_unit(unit);
    let mut top = origin.y;
    for (y, (row, ink)) in SUN.iter().zip(SUN_BANDS).enumerate() {
        let step = match y < SUN.len() - SUN_THIN_ROWS {
            true => unit,
            false => wave,
        };
        let height = match y == SUN_STRIPE_ROW {
            true => step - wave,
            false => step,
        };
        for x in lit(row) {
            let at = egui::pos2(origin.x + x as f32 * unit, top);
            painter.rect_filled(
                egui::Rect::from_min_size(at, egui::vec2(unit, height)),
                0.0,
                ink.color(p),
            );
        }
        top += step;
    }
}

/// [`WAVES`] repeated from `origin` across `width`, all in the accent.
fn paint_waves(painter: &egui::Painter, origin: egui::Pos2, unit: f32, width: f32) {
    let color = palette().accent;
    let across = (width / unit) as usize;
    for (y, row) in WAVES.iter().enumerate() {
        let row = row.as_bytes();
        for x in (0..across).filter(|x| row[x % row.len()] != b'.') {
            pixel(painter, origin, unit, x, y, color);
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
