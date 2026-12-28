//! The gamepad cursor: [`AppUi`] owns its position and linger timer; the router
//! moves it, the render pass paints it via [`paint_cursor`].

use super::AppUi;
use super::theme::{self, Cursor, Icons, Shadows, Style};
use crate::platform::window::AppWindow;
use egui_sdl2::egui;
use egui_sdl2::egui::Color32;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// How long the cursor takes to fade out once its linger ends.
pub(super) const FADE: Duration = Duration::from_millis(250);
/// How long the cursor takes to change over a link and on a press (seconds).
const LINK_TIME: f32 = 0.12;
const PRESS_TIME: f32 = 0.08;
/// The least time the pressed look shows: a tap let go within a frame still
/// shows it.
const PRESS_SHOWN: Duration = Duration::from_millis(150);

/// Every cursor's body and edge: a light-dark pair reads on any page.
const BODY: Color32 = Color32::WHITE;
const EDGE: Color32 = Color32::from_gray(16);
/// The body while the click button is held.
const PRESSED_BODY: Color32 = Color32::from_gray(200);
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
/// Over a link the ring grows and its middle takes this share of the accent;
/// pressed, it shrinks and its middle darkens.
const RING_LINK_GROW: f32 = 2.0;
const RING_LINK_WASH: f32 = 0.34;
const RING_PRESS_SHRINK: f32 = 1.5;
const RING_PRESSED: Color32 = Color32::from_black_alpha(56);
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
const SMOOTH_ARROW_SIZE: egui::Vec2 = extent(&SMOOTH_ARROW);

/// The smooth hand's fingers, left to right: center across, half width and round
/// top's center down, the index's tip at the origin. A slot parts each from the
/// next: touching sides turn the outline back, where a stroke's miter spikes.
const HAND_FINGERS: [(f32, f32, f32); 4] = [
    (0.0, 1.6, 1.6),
    (3.5, 1.5, 6.8),
    (6.8, 1.4, 7.7),
    (9.85, 1.25, 8.8),
];
/// Where the palm starts and ends down the hand, and its bottom corners' radii
/// on the thumb's side and on the other.
const HAND_PALM_TOP: f32 = 10.5;
const HAND_PALM_BOTTOM: f32 = 18.0;
const HAND_HEEL_RADII: (f32, f32) = (2.0, 4.5);
/// The thumb: its round tip's center, a point it runs toward, and its width.
const HAND_THUMB: (egui::Pos2, egui::Pos2, f32) =
    (egui::pos2(-4.3, 10.6), egui::pos2(-0.5, 14.6), 3.0);
/// The most an outline's arc turns between two of its points.
const ARC_STEP: f32 = TAU / 24.0;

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

/// The pixel hand over a link, drawn as [`ARROW`] is; it clicks at the top of
/// column [`HAND_TIP`].
const HAND: [&str; 20] = [
    "     XX",
    "    X..X",
    "    X..X",
    "    X..X",
    "    X..X",
    "    X..XXX",
    "    X..X..XXX",
    "    X..X..X..XX",
    "    X..X..X..X.X",
    "XX  X..X..X..X.X",
    "X.X X..........X",
    "X..XX..........X",
    " X.............X",
    " X.............X",
    "  X............X",
    "  X...........X",
    "   X..........X",
    "    X........X",
    "    X........X",
    "    XXXXXXXXXX",
];
const HAND_TIP: f32 = 5.0;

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

/// How far the style's cursor reaches from the point it clicks: left, up, right
/// and down. Keeps the arrow and the grown ring, not just that point, inside
/// the window; the hand over a link may spill past an edge.
fn reach(style: &Style) -> [f32; 4] {
    match style.cursor {
        Cursor::Ring => [RING_RADIUS + RING_LINK_GROW; 4],
        Cursor::Arrow => {
            let size = arrow_size(style);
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
        let [left, up, right, down] = reach(theme::style());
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
    /// (never moved, or idle past `cursor_linger` and its fade).
    #[inline]
    pub(super) fn cursor_visible_for(&self) -> Option<Duration> {
        self.cursor_last_move
            .and_then(|t| (self.cursor_linger + FADE).checked_sub(t.elapsed()))
    }

    /// Show the click button held or let go; a press also shows the cursor.
    #[inline]
    pub fn press_cursor(&mut self, pressed: bool) {
        self.cursor_pressed = pressed;
        if pressed {
            let now = Instant::now();
            self.cursor_last_move = Some(now);
            self.cursor_pressed_at = Some(now);
        }
    }

    /// Time left of the least a press shows, or `None` once it has passed.
    #[inline]
    pub(super) fn press_shown_for(&self) -> Option<Duration> {
        self.cursor_pressed_at
            .and_then(|t| PRESS_SHOWN.checked_sub(t.elapsed()))
    }

    /// Set how long the gamepad cursor lingers after a move (the app calls this
    /// when the interface config changes live via the settings overlay).
    #[inline]
    pub fn set_cursor_linger(&mut self, ms: u64) {
        self.cursor_linger = Duration::from_millis(ms);
    }
}

/// What the cursor shows besides where it is.
pub(super) struct Look {
    /// The way the page is edge-scrolling, per axis in -1..=1; `(0, 0)` when not.
    pub edge_scroll: (i8, i8),
    /// The page under it offers a click, as a link does.
    pub on_link: bool,
    /// The click button is held.
    pub pressed: bool,
    /// Time left before it hides; it fades out through the last [`FADE`].
    pub left: Duration,
}

/// How far the cursor has turned into its link look and its pressed one, each
/// from 0 to 1.
#[derive(Clone, Copy)]
struct Change {
    link: f32,
    press: f32,
}

impl Change {
    /// The arrow's body color.
    fn body(self) -> Color32 {
        BODY.lerp_to_gamma(PRESSED_BODY, self.press)
    }

    /// Whether the arrow has turned into the hand.
    fn hand(self) -> bool {
        self.link > 0.5
    }
}

/// Gamepad cursor overlay, always on top, in the style's shape: the cursor, or
/// edge-scroll arrows toward `edge_scroll`.
/// `pos` is in logical px, which equals egui points at the handheld's 1.0 scale.
pub(super) fn paint_cursor(ctx: &egui::Context, pos: egui::Pos2, look: &Look) {
    let mut painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("gamepad_cursor"),
    ));
    painter.set_opacity((look.left.as_secs_f32() / FADE.as_secs_f32()).min(1.0));
    let change = Change {
        link: ctx.animate_bool_with_time(egui::Id::unique("cursor_link"), look.on_link, LINK_TIME),
        press: ctx.animate_bool_with_time(
            egui::Id::unique("cursor_press"),
            look.pressed,
            PRESS_TIME,
        ),
    };
    let style = theme::style();
    let scrolling = look.edge_scroll != (0, 0);
    match (style.cursor, scrolling) {
        (Cursor::Ring, _) => paint_ring(&painter, style, pos, look.edge_scroll, change),
        (Cursor::Arrow, true) => paint_arrow_heads(&painter, style, pos, look.edge_scroll),
        (Cursor::Arrow, false) => paint_arrow(&painter, style, pos, change),
    }
}

/// Whether the arrow is pixel art: it follows the icon set.
fn pixel_arrow(style: &Style) -> bool {
    style.icons == Icons::Pixel
}

/// The arrow's drawn size in the style's art.
fn arrow_size(style: &Style) -> egui::Vec2 {
    if pixel_arrow(style) {
        egui::vec2(ARROW_W, ARROW_H)
    } else {
        SMOOTH_ARROW_SIZE
    }
}

/// The soft halo's layers, each how far past the shape's edge it spreads.
fn halo_spreads() -> impl Iterator<Item = f32> {
    (1..=SOFT_LAYERS).map(|i| f32::from(SOFT_SHADOW.blur) * f32::from(i) / f32::from(SOFT_LAYERS))
}

/// The arrow clicking at `tip` in the style's art, a hand over a link.
fn paint_arrow(painter: &egui::Painter, style: &Style, tip: egui::Pos2, change: Change) {
    if pixel_arrow(style) {
        paint_pixel_arrow(painter, tip, change);
    } else if change.hand() {
        paint_smooth_hand(painter, style, tip, change.body());
    } else {
        paint_smooth(painter, style, &SMOOTH_ARROW_OUTLINE, tip, change.body());
    }
}

/// Edge-scroll arrowheads in the style's art around the middle of the arrow
/// clicking at `tip`: its tip may sit on the window's edge.
fn paint_arrow_heads(
    painter: &egui::Painter,
    style: &Style,
    tip: egui::Pos2,
    edge_scroll: (i8, i8),
) {
    let middle = tip + arrow_size(style) / 2.0;
    if pixel_arrow(style) {
        add_pixel_heads(painter, middle, edge_scroll);
    } else {
        let reach = SMOOTH_ARROW_SIZE.min_elem() / 2.0 - EDGE_W;
        add_edge_arrows(painter, middle, reach, edge_scroll);
    }
}

/// `shadow`'s offset as a vector.
fn offset(shadow: egui::Shadow) -> egui::Vec2 {
    egui::vec2(f32::from(shadow.offset[0]), f32::from(shadow.offset[1]))
}

/// The ring cursor around `pos`; while edge-scrolling, an arrowhead in its
/// middle points toward `edge_scroll`.
fn paint_ring(
    painter: &egui::Painter,
    style: &Style,
    pos: egui::Pos2,
    (dx, dy): (i8, i8),
    change: Change,
) {
    let radius = RING_RADIUS + RING_LINK_GROW * change.link - RING_PRESS_SHRINK * change.press;
    let edges = RING_OUTER_EDGE + RING_BAND + RING_INNER_EDGE;
    let edges_radius = radius - edges / 2.0;
    let middle = radius - RING_OUTER_EDGE - RING_BAND;
    match style.shadows {
        // A blurred ring: a disc's shadow would darken the middle.
        Shadows::Soft => {
            let size = egui::Vec2::splat(2.0 * radius);
            let rect = egui::Rect::from_center_size(pos + offset(SOFT_SHADOW), size);
            // Rounded up: corners past half the side clamp to a circle.
            let shadow = egui::epaint::RectShape::new(
                rect,
                egui::CornerRadius::same(radius.ceil() as u8),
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
    painter.circle_filled(pos, middle, RING_MIDDLE.gamma_multiply(1.0 - change.link));
    painter.circle_filled(pos, middle, RING_PRESSED.gamma_multiply(change.press));
    let wash = theme::palette()
        .accent
        .gamma_multiply(RING_LINK_WASH * change.link);
    painter.circle_filled(pos, middle, wash);
    painter.circle_stroke(pos, edges_radius, egui::Stroke::new(edges, RING_EDGES));
    painter.circle_stroke(
        pos,
        middle + RING_BAND / 2.0,
        egui::Stroke::new(RING_BAND, BODY),
    );
    if (dx, dy) != (0, 0) {
        // An equilateral triangle, one corner toward the scroll.
        let reach = RING_ARROW * radius / RING_RADIUS;
        let tip = egui::vec2(dx as f32, dy as f32).normalized() * reach;
        let turn = egui::emath::Rot2::from_angle(std::f32::consts::TAU / 3.0);
        let points = vec![pos + tip, pos + turn * tip, pos + turn * (turn * tip)];
        let stroke = egui::Stroke::new(EDGE_W, EDGE);
        painter.add(egui::Shape::convex_polygon(points, BODY, stroke));
    }
}

/// A smooth cursor's shape: its outline around the point it clicks, and the
/// area inside cut into triangles over the outline's points.
struct Outline {
    points: Vec<egui::Pos2>,
    triangles: Vec<[u32; 3]>,
}

impl Outline {
    fn new(points: Vec<egui::Pos2>) -> Self {
        let triangles = triangulate(&points);
        Self { points, triangles }
    }

    /// The outline moved to click at `tip`.
    fn at(&self, tip: egui::Pos2) -> Vec<egui::Pos2> {
        self.points.iter().map(|p| tip + p.to_vec2()).collect()
    }

    /// The area clicking at `tip`, in `color`. A mesh, since a filled path must
    /// be convex.
    fn fill(&self, tip: egui::Pos2, color: Color32) -> egui::Shape {
        let mut mesh = egui::Mesh::default();
        for p in self.at(tip) {
            mesh.colored_vertex(p, color);
        }
        for &[a, b, c] in &self.triangles {
            mesh.add_triangle(a, b, c);
        }
        egui::Shape::mesh(mesh)
    }
}

static SMOOTH_ARROW_OUTLINE: LazyLock<Outline> =
    LazyLock::new(|| Outline::new(SMOOTH_ARROW.to_vec()));
static HAND_OUTLINE: LazyLock<Outline> = LazyLock::new(hand_outline);

/// The smooth hand's outline, clockwise from the index finger's left side. One
/// outline, not overlapping fingers and palm: overlaps fade unevenly.
fn hand_outline() -> Outline {
    let mut points: Vec<egui::Pos2> = Vec::new();
    for (x, radius, top) in HAND_FINGERS {
        // Down the last finger's side to the bottom of the slot before this one.
        if let Some(&last) = points.last() {
            points.push(egui::pos2(last.x, top));
        }
        add_arc(&mut points, egui::pos2(x, top), radius, PI, TAU);
    }
    let (first, first_radius, _) = HAND_FINGERS[0];
    let (last, last_radius, _) = HAND_FINGERS[HAND_FINGERS.len() - 1];
    let (left, right) = (first - first_radius, last + last_radius);
    let (thumb_side, far_side) = HAND_HEEL_RADII;
    let corner = egui::pos2(right - far_side, HAND_PALM_BOTTOM - far_side);
    add_arc(&mut points, corner, far_side, 0.0, FRAC_PI_2);
    let corner = egui::pos2(left + thumb_side, HAND_PALM_BOTTOM - thumb_side);
    add_arc(&mut points, corner, thumb_side, FRAC_PI_2, PI);
    // The thumb's sides run from the palm's left edge out to its round tip.
    let (tip, toward, width) = HAND_THUMB;
    let along = (toward - tip).normalized();
    let side = along.rot90() * (width / 2.0);
    let leaves = |side: egui::Vec2| {
        let start = tip + side;
        start + along * ((left - start.x) / along.x)
    };
    points.push(leaves(-side));
    add_arc(
        &mut points,
        tip,
        width / 2.0,
        (-side).angle(),
        (-side).angle() + PI,
    );
    points.push(leaves(side));
    Outline::new(points)
}

/// Adds the arc of the circle at `center` from angle `from` to `to` (radians,
/// clockwise on screen) to `points`, both ends included.
fn add_arc(points: &mut Vec<egui::Pos2>, center: egui::Pos2, radius: f32, from: f32, to: f32) {
    let steps = ((to - from) / ARC_STEP).ceil().max(1.0) as usize;
    for i in 0..=steps {
        let angle = from + (to - from) * i as f32 / steps as f32;
        points.push(center + radius * egui::Vec2::angled(angle));
    }
}

/// Cuts the area inside the simple polygon `points` into triangles over its
/// points, an ear at a time: a convex corner with no other point inside.
fn triangulate(points: &[egui::Pos2]) -> Vec<[u32; 3]> {
    let cross = |a: egui::Vec2, b: egui::Vec2| a.x * b.y - a.y * b.x;
    let n = points.len();
    // The winding: the sign of the polygon's area.
    let turn = (0..n)
        .map(|i| cross(points[i].to_vec2(), points[(i + 1) % n].to_vec2()))
        .sum::<f32>()
        .signum();
    let mut left: Vec<usize> = (0..n).collect();
    let mut triangles = Vec::with_capacity(n.saturating_sub(2));
    while left.len() > 3 {
        let m = left.len();
        let corner = |i: usize| (left[(i + m - 1) % m], left[i], left[(i + 1) % m]);
        let ear = (0..m).find(|&i| {
            let (a, b, c) = corner(i);
            let (pa, pb, pc) = (points[a], points[b], points[c]);
            let inside = |p: egui::Pos2| {
                cross(pb - pa, p - pa) * turn > 0.0
                    && cross(pc - pb, p - pb) * turn > 0.0
                    && cross(pa - pc, p - pc) * turn > 0.0
            };
            cross(pb - pa, pc - pb) * turn > 0.0
                && !left
                    .iter()
                    .any(|&j| j != a && j != b && j != c && inside(points[j]))
        });
        // Only a polygon crossing itself runs out of ears.
        let Some(i) = ear else {
            break;
        };
        let (a, b, c) = corner(i);
        triangles.push([a as u32, b as u32, c as u32]);
        left.remove(i);
    }
    if let &[a, b, c] = &left[..] {
        triangles.push([a as u32, b as u32, c as u32]);
    }
    triangles
}

/// The smooth `outline` clicking at `tip`: its body in `body` inside a dark
/// edge, over the style's shadow.
fn paint_smooth(
    painter: &egui::Painter,
    style: &Style,
    outline: &Outline,
    tip: egui::Pos2,
    body: Color32,
) {
    match style.shadows {
        Shadows::Soft => {
            let at = tip + offset(SOFT_SHADOW);
            for spread in halo_spreads() {
                let stroke = egui::Stroke::new(EDGE_W + spread, SOFT_HALO);
                painter.add(egui::Shape::closed_line(outline.at(at), stroke));
            }
        }
        Shadows::Hard => {
            painter.add(outline.fill(tip + offset(HARD_SHADOW), HARD_SHADOW.color));
        }
    }
    painter.add(outline.fill(tip, body));
    let edge = egui::Stroke::new(EDGE_W, EDGE);
    painter.add(egui::Shape::closed_line(outline.at(tip), edge));
}

/// The smooth hand clicking at `tip`, its body in `body`; a crease runs on from
/// each slot between the fingers down to the palm.
fn paint_smooth_hand(painter: &egui::Painter, style: &Style, tip: egui::Pos2, body: Color32) {
    paint_smooth(painter, style, &HAND_OUTLINE, tip, body);
    let stroke = egui::Stroke::new(EDGE_W, EDGE);
    for pair in HAND_FINGERS.windows(2) {
        let ((x0, r0, _), (x1, r1, from)) = (pair[0], pair[1]);
        let x = (x0 + r0 + x1 - r1) / 2.0;
        let crease = [
            tip + egui::vec2(x, from),
            tip + egui::vec2(x, HAND_PALM_TOP),
        ];
        painter.line_segment(crease, stroke);
    }
}

/// The pixel arrow clicking at `tip`, a hand over a link. A mesh, since shapes
/// feather their edges and would blur its one-point lines.
fn paint_pixel_arrow(painter: &egui::Painter, tip: egui::Pos2, change: Change) {
    let mut mesh = egui::Mesh::default();
    let (rows, origin): (&[&str], _) = if change.hand() {
        (&HAND, tip - egui::vec2(HAND_TIP, 0.0))
    } else {
        (&ARROW, tip)
    };
    let origin = snap(painter, origin);
    add_pixel_art(
        &mut mesh,
        rows,
        origin,
        egui::Vec2::X,
        egui::Vec2::Y,
        change.body(),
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
        add_pixel_art(
            &mut mesh,
            &PIXEL_HEAD,
            snap(painter, origin),
            across,
            dir,
            BODY,
        );
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Adds pixel art with its body in `body` to `mesh` over its hard shadow,
/// whatever the style's: a blur would smear its one-point steps. Character `i`
/// of row `j` covers the point square at `origin + across * i + along * j`.
fn add_pixel_art(
    mesh: &mut egui::Mesh,
    rows: &[&str],
    origin: egui::Pos2,
    across: egui::Vec2,
    along: egui::Vec2,
    body: Color32,
) {
    // Only where the art leaves it bare: under the art it would show through a fade.
    let shift = offset(HARD_SHADOW);
    let (di, dj) = (shift.dot(across) as isize, shift.dot(along) as isize);
    let drawn = |i: isize, j: isize| {
        let row = usize::try_from(j).ok().and_then(|j| rows.get(j));
        let cell = row
            .zip(usize::try_from(i).ok())
            .and_then(|(row, i)| row.as_bytes().get(i));
        cell.is_some_and(|&c| c != b' ')
    };
    let (w, h) = (widest(rows) as isize, rows.len() as isize);
    for j in dj.min(0)..h + dj.max(0) {
        for i in di.min(0)..w + di.max(0) {
            if drawn(i - di, j - dj) && !drawn(i, j) {
                let corner = origin + across * i as f32 + along * j as f32;
                let cell = egui::Rect::from_two_pos(corner, corner + across + along);
                mesh.add_colored_rect(cell, HARD_SHADOW.color);
            }
        }
    }
    add_pixels(mesh, rows, origin, across, along, body);
}

/// Adds `rows` to `mesh` laid out as [`add_pixel_art`] does, a quad per run of
/// one character: `X` the edge, `.` the body in `body`.
fn add_pixels(
    mesh: &mut egui::Mesh,
    rows: &[&str],
    origin: egui::Pos2,
    across: egui::Vec2,
    along: egui::Vec2,
    body: Color32,
) {
    for (j, row) in rows.iter().enumerate() {
        let mut runs = row.char_indices().peekable();
        while let Some((i, c)) = runs.next() {
            let mut len = 1;
            while runs.next_if(|&(_, next)| next == c).is_some() {
                len += 1;
            }
            let color = match c {
                'X' => EDGE,
                '.' => body,
                _ => continue,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_outlines_fill_their_whole_area_once() {
        let cross = |a: egui::Vec2, b: egui::Vec2| a.x * b.y - a.y * b.x;
        for outline in [&*SMOOTH_ARROW_OUTLINE, &*HAND_OUTLINE] {
            let p = &outline.points;
            assert_eq!(outline.triangles.len(), p.len() - 2);
            let area = (0..p.len())
                .map(|i| cross(p[i].to_vec2(), p[(i + 1) % p.len()].to_vec2()))
                .sum::<f32>()
                .abs();
            let covered: f32 = outline
                .triangles
                .iter()
                .map(|&[a, b, c]| {
                    let (a, b, c) = (p[a as usize], p[b as usize], p[c as usize]);
                    cross(b - a, c - a).abs()
                })
                .sum();
            assert!((area - covered).abs() < 1e-3, "{area} vs {covered}");
        }
    }
}
