//! The gamepad cursor: [`AppUi`] owns its position and linger timer; the router
//! moves it, the render pass paints it via [`paint_cursor`].

use super::theme::{self, Cursor, Icons, Shadows};
use super::AppUi;
use crate::platform::window::AppWindow;
use egui_sdl2::egui;
use egui_sdl2::egui::Color32;
use std::time::{Duration, Instant};

/// Every cursor's body and edge: a light-dark pair reads on any page.
const BODY: Color32 = Color32::WHITE;
const EDGE: Color32 = Color32::from_gray(16);
/// The smooth shapes' outline width (logical px).
const EDGE_W: f32 = 1.0;

/// The ring cursor (logical px): a white band between dark hairlines around a
/// lightly darkened middle the page shows through.
const RING_RADIUS: f32 = 8.0;
const RING_OUTER_EDGE: f32 = 1.0;
const RING_BAND: f32 = 1.5;
const RING_INNER_EDGE: f32 = 0.75;
const RING_EDGES: Color32 = Color32::from_black_alpha(115);
const RING_MIDDLE: Color32 = Color32::from_black_alpha(41);
/// The edge-scroll arrowhead's circumradius, inside the ring's middle.
const RING_ARROW: f32 = 4.25;

/// The smooth arrow's outline, its tip at the origin.
const SMOOTH_ARROW: [egui::Pos2; 7] = [
    egui::pos2(0.0, 0.0),
    egui::pos2(0.0, 15.0),
    egui::pos2(3.6, 11.6),
    egui::pos2(6.0, 16.6),
    egui::pos2(8.9, 15.3),
    egui::pos2(6.6, 10.6),
    egui::pos2(10.8, 10.6),
];
/// [`SMOOTH_ARROW`]'s fill as triangles over its corners: a filled path must be
/// convex, and the arrow is not.
const SMOOTH_ARROW_FILL: [[u32; 3]; 5] = [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]];
const SMOOTH_ARROW_SIZE: egui::Vec2 = extent(&SMOOTH_ARROW);

/// The soft shadow under the smooth shapes.
const SOFT_SHADOW: egui::Shadow = egui::Shadow {
    offset: [0, 1],
    blur: 3,
    spread: 0,
    color: Color32::from_black_alpha(96),
};
/// A path's soft shadow, which egui cannot blur: [`SOFT_LAYERS`] widening
/// outline strokes, each this color.
const SOFT_HALO: Color32 = Color32::from_black_alpha(18);
const SOFT_LAYERS: u8 = 3;
/// The hard shadow: the shape itself, a point across and down.
const HARD_SHADOW: egui::Shadow = egui::Shadow {
    offset: [1, 1],
    blur: 0,
    spread: 0,
    color: Color32::from_black_alpha(96),
};

/// The arrow cursor as a bitmap, its tip at the top left: `X` the rim, `.` the
/// fill. One pixel is a point, so it scales with the interface.
const ARROW: [&str; 17] = [
    "X",
    "XX",
    "X.X",
    "X..X",
    "X...X",
    "X....X",
    "X.....X",
    "X......X",
    "X.......X",
    "X........X",
    "X.....XXXXX",
    "X..X..X",
    "X.X X..X",
    "XX  X..X",
    "X    X..X",
    "     X..X",
    "      XX",
];
const ARROW_H: f32 = ARROW.len() as f32;
const ARROW_W: f32 = widest(&ARROW) as f32;

/// The pixel edge-scroll arrowhead, pointing down.
const PIXEL_HEAD: [&str; 6] = [
    "XXXXXXXXXXX",
    " X.......X",
    "  X.....X",
    "   X...X",
    "    X.X",
    "     X",
];
const PIXEL_HEAD_H: f32 = PIXEL_HEAD.len() as f32;
const PIXEL_HEAD_W: f32 = widest(&PIXEL_HEAD) as f32;

const fn widest(rows: &[&str]) -> usize {
    let mut i = 0;
    let mut max = 0;
    while i < rows.len() {
        if rows[i].len() > max {
            max = rows[i].len();
        }
        i += 1;
    }
    max
}

/// The far corner of the box from the origin around `points`.
const fn extent(points: &[egui::Pos2]) -> egui::Vec2 {
    let mut i = 0;
    let mut max = egui::Vec2::ZERO;
    while i < points.len() {
        if points[i].x > max.x {
            max.x = points[i].x;
        }
        if points[i].y > max.y {
            max.y = points[i].y;
        }
        i += 1;
    }
    max
}

/// How far `cursor`'s drawing reaches from the point it clicks: left, up, right
/// and down. Keeps the whole drawing, not just that point, inside the window.
fn reach(cursor: Cursor) -> [f32; 4] {
    match cursor {
        Cursor::Disc => [RING_RADIUS; 4],
        Cursor::Arrow => {
            let size = arrow_size();
            [0.0, 0.0, size.x, size.y]
        }
    }
}

impl AppUi {
    /// Move the gamepad cursor by a logical-px delta and mark it visible, returning
    /// the part of the delta the window edge clipped. Clamped inset by the painted
    /// extent; it may roam over the toolbar so its buttons are clickable.
    #[inline]
    pub fn move_cursor(&mut self, dx: f32, dy: f32, window: &AppWindow) -> (f32, f32) {
        let (w, h) = window.size();
        // The window in points: the cursor is drawn in them, the window is pixels.
        let (w, h) = self.to_points(w as f32, h as f32);
        let want = (self.cursor.0 + dx, self.cursor.1 + dy);
        let [left, up, right, down] = reach(theme::style().cursor);
        self.cursor.0 = want.0.clamp(left, w - right);
        self.cursor.1 = want.1.clamp(up, h - down);
        self.cursor_last_move = Some(Instant::now());
        (want.0 - self.cursor.0, want.1 - self.cursor.1)
    }

    /// Set the direction the cursor is edge-scrolling the page, per axis in
    /// -1..=1, or `(0, 0)` when it is not; drawn as arrows in place of the cursor.
    #[inline]
    pub fn set_edge_scroll(&mut self, dir: (i8, i8)) {
        self.edge_scroll = dir;
    }

    /// Whether the cursor is over the web view (below the toolbar). Clicks there
    /// go to the page; clicks above go to the egui toolbar via [`AppUi::click_ui`].
    #[inline]
    pub fn cursor_over_browser(&self) -> bool {
        // Anywhere off the toolbar chrome is the page; a hidden toolbar's rect
        // is off-screen, so the whole window is the page.
        !self
            .toolbar_rect
            .contains(egui::pos2(self.cursor.0, self.cursor.1))
    }

    /// Click the egui UI element under the cursor by feeding the backend a
    /// synthetic mouse button event (egui never sees the gamepad otherwise).
    /// `pressed` mirrors the A button's press/release so egui registers a click.
    pub fn click_ui(&mut self, pressed: bool, window: &mut AppWindow) {
        let ppp = self.egui_ctx.pixels_per_point();
        let (x, y) = ((self.cursor.0 * ppp) as i32, (self.cursor.1 * ppp) as i32);
        let window_id = window.sdl2_window().id();
        let event = if pressed {
            sdl2::event::Event::MouseButtonDown {
                timestamp: 0,
                window_id,
                which: 0,
                mouse_btn: sdl2::mouse::MouseButton::Left,
                clicks: 1,
                x,
                y,
            }
        } else {
            sdl2::event::Event::MouseButtonUp {
                timestamp: 0,
                window_id,
                which: 0,
                mouse_btn: sdl2::mouse::MouseButton::Left,
                clicks: 1,
                x,
                y,
            }
        };
        let _ = window.on_event(&event);
        self.repaint_pending = true;
    }

    /// Time left before the cursor auto-hides, or `None` if it's already hidden
    /// (never moved or idle past `cursor_linger`).
    #[inline]
    pub(super) fn cursor_visible_for(&self) -> Option<Duration> {
        self.cursor_last_move
            .and_then(|t| self.cursor_linger.checked_sub(t.elapsed()))
    }

    /// Set how long the gamepad cursor lingers after a move (the app calls this
    /// when the interface config changes live via the settings overlay).
    #[inline]
    pub fn set_cursor_linger(&mut self, ms: u64) {
        self.cursor_linger = Duration::from_millis(ms);
    }
}

/// Gamepad cursor overlay, always on top, in the style's shape: the cursor, or
/// edge-scroll arrows toward `edge_scroll`.
/// `pos` is in logical px, which equals egui points at the handheld's 1.0 scale.
pub(super) fn paint_cursor(ctx: &egui::Context, pos: egui::Pos2, edge_scroll: (i8, i8)) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("gamepad_cursor"),
    ));
    let scrolling = edge_scroll != (0, 0);
    match theme::style().cursor {
        Cursor::Disc => paint_ring(&painter, pos, edge_scroll),
        // Around the arrow's middle: its tip may sit on the window's edge.
        Cursor::Arrow if scrolling => {
            let middle = pos + arrow_size() / 2.0;
            if pixel_arrow() {
                add_pixel_heads(&painter, middle, edge_scroll);
            } else {
                let reach = SMOOTH_ARROW_SIZE.min_elem() / 2.0 - EDGE_W;
                add_edge_arrows(&painter, middle, reach, edge_scroll);
            }
        }
        Cursor::Arrow if pixel_arrow() => paint_pixel_arrow(&painter, pos),
        Cursor::Arrow => paint_smooth_arrow(&painter, pos),
    }
}

/// Whether the arrow is pixel art: it follows the icon set.
fn pixel_arrow() -> bool {
    theme::style().icons == Icons::Pixel
}

/// The arrow's drawn size in the style's art.
fn arrow_size() -> egui::Vec2 {
    if pixel_arrow() {
        egui::vec2(ARROW_W, ARROW_H)
    } else {
        SMOOTH_ARROW_SIZE
    }
}

/// `shadow`'s offset as a vector.
fn offset(shadow: egui::Shadow) -> egui::Vec2 {
    egui::vec2(f32::from(shadow.offset[0]), f32::from(shadow.offset[1]))
}

/// The ring cursor around `pos`; while edge-scrolling, an arrowhead in its
/// middle points toward `edge_scroll`.
fn paint_ring(painter: &egui::Painter, pos: egui::Pos2, (dx, dy): (i8, i8)) {
    let edges = RING_OUTER_EDGE + RING_BAND + RING_INNER_EDGE;
    let edges_radius = RING_RADIUS - edges / 2.0;
    let middle = RING_RADIUS - RING_OUTER_EDGE - RING_BAND;
    match theme::style().shadows {
        // A blurred ring: a disc's shadow would darken the middle.
        Shadows::Soft => {
            let size = egui::Vec2::splat(2.0 * RING_RADIUS);
            let rect = egui::Rect::from_center_size(pos + offset(SOFT_SHADOW), size);
            let shadow = egui::epaint::RectShape::new(
                rect,
                egui::CornerRadius::same(RING_RADIUS as u8),
                Color32::TRANSPARENT,
                egui::Stroke::new(edges, SOFT_SHADOW.color),
                egui::StrokeKind::Inside,
            )
            .with_blur_width(f32::from(SOFT_SHADOW.blur))
            .with_round_to_pixels(false);
            painter.add(shadow);
        }
        Shadows::Hard => {
            let stroke = egui::Stroke::new(edges, HARD_SHADOW.color);
            painter.circle_stroke(pos + offset(HARD_SHADOW), edges_radius, stroke);
        }
    }
    painter.circle_filled(pos, middle, RING_MIDDLE);
    painter.circle_stroke(pos, edges_radius, egui::Stroke::new(edges, RING_EDGES));
    painter.circle_stroke(
        pos,
        middle + RING_BAND / 2.0,
        egui::Stroke::new(RING_BAND, BODY),
    );
    if (dx, dy) != (0, 0) {
        // An equilateral triangle, one corner toward the scroll.
        let tip = egui::vec2(dx as f32, dy as f32).normalized() * RING_ARROW;
        let turn = egui::emath::Rot2::from_angle(std::f32::consts::TAU / 3.0);
        let points = vec![pos + tip, pos + turn * tip, pos + turn * (turn * tip)];
        let stroke = egui::Stroke::new(EDGE_W, EDGE);
        painter.add(egui::Shape::convex_polygon(points, BODY, stroke));
    }
}

/// The smooth arrow with its tip at `tip`, over the style's shadow.
fn paint_smooth_arrow(painter: &egui::Painter, tip: egui::Pos2) {
    let outline = |at: egui::Pos2| SMOOTH_ARROW.iter().map(|p| at + p.to_vec2()).collect();
    match theme::style().shadows {
        Shadows::Soft => {
            let at = tip + offset(SOFT_SHADOW);
            for i in 1..=SOFT_LAYERS {
                let spread = f32::from(SOFT_SHADOW.blur) * f32::from(i) / f32::from(SOFT_LAYERS);
                let stroke = egui::Stroke::new(EDGE_W + spread, SOFT_HALO);
                painter.add(egui::Shape::closed_line(outline(at), stroke));
            }
        }
        Shadows::Hard => {
            painter.add(smooth_arrow_fill(
                tip + offset(HARD_SHADOW),
                HARD_SHADOW.color,
            ));
        }
    }
    painter.add(smooth_arrow_fill(tip, BODY));
    painter.add(egui::Shape::closed_line(
        outline(tip),
        egui::Stroke::new(EDGE_W, EDGE),
    ));
}

/// [`SMOOTH_ARROW`] filled in `color`, its tip at `tip`.
fn smooth_arrow_fill(tip: egui::Pos2, color: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    for p in SMOOTH_ARROW {
        mesh.colored_vertex(tip + p.to_vec2(), color);
    }
    for [a, b, c] in SMOOTH_ARROW_FILL {
        mesh.add_triangle(a, b, c);
    }
    egui::Shape::mesh(mesh)
}

/// The pixel arrow with its tip at `tip`. A mesh, since shapes feather their
/// edges and would blur its one-point lines.
fn paint_pixel_arrow(painter: &egui::Painter, tip: egui::Pos2) {
    let mut mesh = egui::Mesh::default();
    add_pixel_art(
        &mut mesh,
        &ARROW,
        snap(painter, tip),
        egui::Vec2::X,
        egui::Vec2::Y,
    );
    painter.add(egui::Shape::mesh(mesh));
}

/// Pixel edge-scroll arrowheads centered on `middle`: one per scrolling axis,
/// pointing the way the page moves.
fn add_pixel_heads(painter: &egui::Painter, middle: egui::Pos2, (dx, dy): (i8, i8)) {
    let mut mesh = egui::Mesh::default();
    for dir in [egui::vec2(dx as f32, 0.0), egui::vec2(0.0, dy as f32)] {
        if dir == egui::Vec2::ZERO {
            continue;
        }
        // `dir` runs from the head's base to its tip, `across` along the base.
        let across = egui::vec2(dir.y.abs(), dir.x.abs());
        let origin = middle - dir * PIXEL_HEAD_H / 2.0 - across * PIXEL_HEAD_W / 2.0;
        add_pixel_art(&mut mesh, &PIXEL_HEAD, snap(painter, origin), across, dir);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Adds pixel art to `mesh` over its hard shadow, whatever the style's: a blur
/// would smear its one-point steps. Character `i` of row `j` covers the point
/// square at `origin + across * i + along * j`, so turned axes turn the art.
fn add_pixel_art(
    mesh: &mut egui::Mesh,
    rows: &[&str],
    origin: egui::Pos2,
    across: egui::Vec2,
    along: egui::Vec2,
) {
    let shadow = origin + offset(HARD_SHADOW);
    add_pixels(mesh, rows, shadow, across, along, |c| {
        (c != ' ').then_some(HARD_SHADOW.color)
    });
    add_pixels(mesh, rows, origin, across, along, |c| match c {
        'X' => Some(EDGE),
        '.' => Some(BODY),
        _ => None,
    });
}

/// Adds `rows` to `mesh` laid out as [`add_pixel_art`] does, a quad per run of
/// one character; `color` gives each character's color, `None` for a gap.
fn add_pixels(
    mesh: &mut egui::Mesh,
    rows: &[&str],
    origin: egui::Pos2,
    across: egui::Vec2,
    along: egui::Vec2,
    color: impl Fn(char) -> Option<Color32>,
) {
    for (j, row) in rows.iter().enumerate() {
        let mut runs = row.char_indices().peekable();
        while let Some((i, c)) = runs.next() {
            let mut len = 1;
            while runs.next_if(|&(_, next)| next == c).is_some() {
                len += 1;
            }
            let Some(color) = color(c) else {
                continue;
            };
            let corner = origin + across * i as f32 + along * j as f32;
            let far = corner + across * len as f32 + along;
            mesh.add_colored_rect(egui::Rect::from_two_pos(corner, far), color);
        }
    }
}

/// `pos` moved onto whole pixels, so a pixel drawing stays crisp.
fn snap(painter: &egui::Painter, pos: egui::Pos2) -> egui::Pos2 {
    let ppp = painter.pixels_per_point();
    (pos * ppp).round() / ppp
}

/// Edge-scroll arrows around `pos`, `reach` from it: one arrowhead per
/// scrolling axis, pointing the way the page moves.
fn add_edge_arrows(painter: &egui::Painter, pos: egui::Pos2, reach: f32, (dx, dy): (i8, i8)) {
    let stroke = egui::Stroke::new(EDGE_W, EDGE);
    for dir in [egui::vec2(dx as f32, 0.0), egui::vec2(0.0, dy as f32)] {
        if dir == egui::Vec2::ZERO {
            continue;
        }
        let side = dir.rot90() * reach;
        let base = pos - dir * reach;
        let points = vec![pos + dir * reach, base + side, base - side];
        painter.add(egui::Shape::convex_polygon(points, BODY, stroke));
    }
}
