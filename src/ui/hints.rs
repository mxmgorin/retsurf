//! Rendering of link hints; their state lives in [`crate::overlay::hints`].
//! Each clickable element gets a frame and its hint code; the code's D-pad
//! symbols are painted shapes, since the fonts have no pad button glyphs. Hints
//! whose code no longer matches what is typed are hidden, the selected frame
//! excepted.

use super::theme::{TEXT_CONTRAST, cell, contrast, corner, palette, text_size};
use crate::config::{FaceLabels, HintColors, HintTargets, LinkHintsConfig};
use crate::overlay::hints::{Hints, Label, PageColors, Sym};
use egui_sdl2::egui;
use std::sync::Arc;

/// The accent's alpha in the tint over a hint's element, selected or not.
const WASH_ALPHA: u8 = 50;
/// The accent's alpha in the outline around an unselected hint's element.
const FRAME_ALPHA: u8 = 110;
/// A code pill's height off a cell grid (logical px).
const PILL_H: f32 = 15.0;
/// Space between a pill's ends and its symbols, off a cell grid.
const PILL_PAD: f32 = 3.0;
/// Corner rounding of a code's pill.
const PILL_RADIUS: u8 = 3;
/// Width of the dark edge that keeps a pill apart from a page of its color.
const PILL_EDGE: f32 = 1.0;
/// How far a code's pill hangs out past its target's top-left corner.
const OVERHANG: egui::Vec2 = egui::vec2(4.0, 6.0);
/// The share of its color a pill's edge keeps: the accent's on an accent pill,
/// the ink's on one in page colors.
const EDGE_SHARE: f32 = 0.3;
/// The share of its ink a typed symbol keeps.
const TYPED_INK: f32 = 0.4;
/// Text size of a code's letters.
const CODE_SIZE: f32 = 11.0;
/// Width a D-pad triangle takes in a code, off a cell grid.
const TRIANGLE_W: f32 = 8.0;
/// Half-extent of a D-pad triangle from its center.
const TRIANGLE_R: f32 = 3.0;

/// How hints mark their elements and color their codes.
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub targets: HintTargets,
    pub colors: HintColors,
}

impl From<&LinkHintsConfig> for Look {
    fn from(config: &LinkHintsConfig) -> Self {
        Self {
            targets: config.targets,
            colors: config.colors,
        }
    }
}

/// Mark the hints' elements and color their codes as `look` asks, and with
/// `codes` draw the codes in those face labels, clipped to `uncovered`: the
/// part of `webview` the chrome leaves in sight.
pub(super) fn add_hints(
    ctx: &egui::Context,
    hints: &Hints,
    webview: egui::Rect,
    uncovered: egui::Rect,
    look: Look,
    codes: Option<FaceLabels>,
) {
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("hints"),
        ))
        .with_clip_rect(uncovered);
    let frame = accent_alpha(FRAME_ALPHA);
    let wash = accent_alpha(WASH_ALPHA);
    let selected_stroke = egui::Stroke::new(2.0, palette().accent);
    let typed = hints.typed();

    for (i, hint) in hints.hints().iter().enumerate() {
        // Rects are viewport-relative; shift by the web-view origin.
        let rect = egui::Rect::from_min_size(
            egui::pos2(hint.x + webview.left(), hint.y + webview.top()),
            egui::vec2(hint.w, hint.h),
        );
        let matched = hints.matches_prefix(i);
        let selected = i == hints.selected();
        if !matched && !selected {
            continue;
        }

        let (bounds, fill, stroke) = match (selected, look.targets) {
            (true, _) => (rect.expand(2.0), wash, selected_stroke),
            (false, HintTargets::Wash) => (rect, wash, egui::Stroke::NONE),
            (false, HintTargets::Frame) => (
                rect,
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(1.0, frame),
            ),
            (false, HintTargets::None) => (rect, egui::Color32::TRANSPARENT, egui::Stroke::NONE),
        };
        painter.rect(bounds, corner(3.0), fill, stroke, egui::StrokeKind::Outside);

        // With combos disabled, no codes at all — just the spatial frames.
        if let Some(face) = codes.filter(|_| matched) {
            let tag = match (look.colors, hint.colors) {
                (HintColors::Page, Some(colors)) if !selected => TagColors::page(colors),
                _ => None,
            };
            let tag = tag.unwrap_or_else(TagColors::accent);
            let code = hints.code(i);
            draw_code(&painter, rect, uncovered, code, typed.len(), face, tag);
        }
    }
}

/// The accent at `alpha`.
fn accent_alpha(alpha: u8) -> egui::Color32 {
    let accent = palette().accent;
    egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha)
}

/// The colors a code's pill is drawn in.
#[derive(Clone, Copy)]
struct TagColors {
    fill: egui::Color32,
    ink: egui::Color32,
    edge: egui::Color32,
}

impl TagColors {
    fn accent() -> Self {
        Self {
            fill: palette().accent,
            ink: palette().on_accent,
            edge: palette().accent.gamma_multiply(EDGE_SHARE),
        }
    }

    /// Its element's own colors; `None` where its text reads poorly on its ground.
    fn page(colors: PageColors) -> Option<Self> {
        let [ink, fill] =
            [colors.ink, colors.ground].map(|[r, g, b]| egui::Color32::from_rgb(r, g, b));
        (contrast(ink, fill) >= TEXT_CONTRAST).then(|| Self {
            fill,
            ink,
            edge: ink.gamma_multiply(EDGE_SHARE),
        })
    }
}

/// One symbol of a code, laid out in its ink.
struct Glyph {
    shape: Shape,
    ink: egui::Color32,
    /// The width it takes in its pill: on a face's cell grid, whole cells.
    width: f32,
}

/// A symbol's shape: a letter or a button name as text, a D-pad direction as
/// a painted triangle.
enum Shape {
    Text(Arc<egui::Galley>),
    Triangle(Sym),
}

impl Glyph {
    fn new(painter: &egui::Painter, label: Label, face: FaceLabels, ink: egui::Color32) -> Self {
        let text = match label {
            Label::Sym(Sym::X) => face.x.to_owned(),
            Label::Sym(Sym::Y) => face.y.to_owned(),
            Label::Sym(Sym::L1) => "L1".to_owned(),
            Label::Sym(Sym::R1) => "R1".to_owned(),
            Label::Sym(sym) => {
                let width = cell().map_or(TRIANGLE_W, |cell| cell.x);
                return Self {
                    shape: Shape::Triangle(sym),
                    ink,
                    width,
                };
            }
            Label::Key(c) => c.to_ascii_uppercase().to_string(),
        };
        let font = egui::FontId::proportional(text_size(CODE_SIZE));
        let galley = painter.layout_no_wrap(text, font, ink);
        Self {
            width: galley.size().x,
            shape: Shape::Text(galley),
            ink,
        }
    }
}

/// Draw the hint code as one pill hanging over the target's top-left corner,
/// moved into `uncovered` where it would leave it. `done` is how many leading
/// symbols are already typed, drawn in faded ink; `tag` colors the pill.
fn draw_code(
    painter: &egui::Painter,
    target: egui::Rect,
    uncovered: egui::Rect,
    code: &[Label],
    done: usize,
    face: FaceLabels,
    tag: TagColors,
) {
    let ink = |j: usize| match j < done {
        true => tag.ink.gamma_multiply(TYPED_INK),
        false => tag.ink,
    };
    let glyphs: Vec<Glyph> = code
        .iter()
        .enumerate()
        .map(|(j, &label)| Glyph::new(painter, label, face, ink(j)))
        .collect();
    // A face on a cell grid keeps its symbols on the grid, edge to edge.
    let (pad, height) = cell().map_or((PILL_PAD, PILL_H), |cell| (0.0, cell.y));
    let width = glyphs.iter().map(|glyph| glyph.width).sum::<f32>();
    let size = egui::vec2(2.0 * pad + width, height);
    let pill = keep_inside(
        egui::Rect::from_min_size(target.min - OVERHANG, size),
        uncovered,
    );

    let radius = corner(PILL_RADIUS);
    painter.rect_filled(pill, radius, tag.fill);
    painter.rect_stroke(
        pill,
        radius,
        egui::Stroke::new(PILL_EDGE, tag.edge),
        egui::StrokeKind::Outside,
    );

    let mut x = pill.left() + pad;
    for glyph in glyphs {
        let slot =
            egui::Rect::from_min_size(egui::pos2(x, pill.top()), egui::vec2(glyph.width, height));
        x = slot.right();
        match glyph.shape {
            Shape::Text(galley) => {
                let top_left = slot.left_center() - egui::vec2(0.0, galley.size().y / 2.0);
                painter.galley(top_left, galley, glyph.ink);
            }
            Shape::Triangle(sym) => triangle(painter, slot, sym, glyph.ink),
        }
    }
}

/// `rect` moved the least that puts it inside `area`; to `area`'s top-left
/// corner on an axis it does not fit.
fn keep_inside(rect: egui::Rect, area: egui::Rect) -> egui::Rect {
    let x = rect
        .left()
        .min(area.right() - rect.width())
        .max(area.left());
    let y = rect
        .top()
        .min(area.bottom() - rect.height())
        .max(area.top());
    egui::Rect::from_min_size(egui::pos2(x, y), rect.size())
}

/// A small filled triangle pointing in the D-pad direction, centered in `cell`.
fn triangle(painter: &egui::Painter, cell: egui::Rect, sym: Sym, ink: egui::Color32) {
    let c = cell.center();
    let r = TRIANGLE_R;
    let pts = match sym {
        Sym::Up => [
            egui::pos2(c.x, c.y - r),
            egui::pos2(c.x - r, c.y + r),
            egui::pos2(c.x + r, c.y + r),
        ],
        Sym::Down => [
            egui::pos2(c.x, c.y + r),
            egui::pos2(c.x - r, c.y - r),
            egui::pos2(c.x + r, c.y - r),
        ],
        Sym::Left => [
            egui::pos2(c.x - r, c.y),
            egui::pos2(c.x + r, c.y - r),
            egui::pos2(c.x + r, c.y + r),
        ],
        // Right (the only remaining direction).
        _ => [
            egui::pos2(c.x + r, c.y),
            egui::pos2(c.x - r, c.y - r),
            egui::pos2(c.x - r, c.y + r),
        ],
    };
    painter.add(egui::Shape::convex_polygon(
        pts.to_vec(),
        ink,
        egui::Stroke::NONE,
    ));
}
