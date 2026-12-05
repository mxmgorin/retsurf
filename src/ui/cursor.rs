//! The gamepad cursor: [`AppUi`] owns its position and linger timer; the router
//! moves it, the render pass paints it via [`paint_cursor`].

use super::theme::{self, palette, Cursor};
use super::AppUi;
use crate::platform::window::AppWindow;
use egui_sdl2::egui;
use std::time::{Duration, Instant};

/// Gamepad cursor (logical px): an accent disc whose deep-teal rim reads on
/// light pages and whose white dot reads on accent-colored ones. The scroll
/// indicators share the fill and rim.
const CURSOR_RADIUS: f32 = 6.5;
const CURSOR_RIM: f32 = 1.0;
const CURSOR_DOT: f32 = 1.75;
const CURSOR_DOT_FILL: egui::Color32 = egui::Color32::WHITE;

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

/// How far `cursor`'s drawing reaches from the point it clicks: left, up, right
/// and down. Keeps the whole drawing, not just that point, inside the window.
fn reach(cursor: Cursor) -> [f32; 4] {
    match cursor {
        Cursor::Disc => [CURSOR_RADIUS; 4],
        Cursor::Arrow => [0.0, 0.0, ARROW_W, ARROW_H],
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
        Cursor::Disc if scrolling => {
            add_edge_arrows(&painter, pos, CURSOR_RADIUS - CURSOR_RIM, edge_scroll)
        }
        Cursor::Disc => {
            painter.circle_filled(pos, CURSOR_RADIUS, palette().brand.far_wave);
            painter.circle_filled(pos, CURSOR_RADIUS - CURSOR_RIM, palette().accent);
            painter.circle_filled(pos, CURSOR_DOT, CURSOR_DOT_FILL);
        }
        // Around the arrow's middle: its tip may sit on the window's edge.
        Cursor::Arrow if scrolling => {
            let middle = pos + egui::vec2(ARROW_W, ARROW_H) / 2.0;
            let reach = ARROW_W.min(ARROW_H) / 2.0 - CURSOR_RIM;
            add_edge_arrows(&painter, middle, reach, edge_scroll)
        }
        Cursor::Arrow => paint_arrow(&painter, pos),
    }
}

/// The arrow cursor with its tip at `tip`, a quad per run of one color. A mesh,
/// since shapes feather their edges and would blur its one-point lines.
fn paint_arrow(painter: &egui::Painter, tip: egui::Pos2) {
    let p = palette();
    let origin = snap(painter, egui::Rect::from_min_size(tip, egui::Vec2::ZERO)).min;
    let mut mesh = egui::Mesh::default();
    for (y, row) in ARROW.iter().enumerate() {
        let mut runs = row.char_indices().peekable();
        while let Some((x, c)) = runs.next() {
            let mut len = 1;
            while runs.next_if(|&(_, next)| next == c).is_some() {
                len += 1;
            }
            let color = match c {
                'X' => p.brand.far_wave,
                '.' => p.accent,
                _ => continue,
            };
            let min = origin + egui::vec2(x as f32, y as f32);
            let rect = egui::Rect::from_min_size(min, egui::vec2(len as f32, 1.0));
            mesh.add_colored_rect(rect, color);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// `rect` moved onto whole pixels, so a pixel drawing stays crisp.
fn snap(painter: &egui::Painter, rect: egui::Rect) -> egui::Rect {
    let ppp = painter.pixels_per_point();
    egui::Rect::from_min_size((rect.min * ppp).round() / ppp, rect.size())
}

/// Edge-scroll arrows around `pos`, `reach` from it: one arrowhead per
/// scrolling axis, pointing the way the page moves.
fn add_edge_arrows(painter: &egui::Painter, pos: egui::Pos2, reach: f32, (dx, dy): (i8, i8)) {
    let fill = palette().accent;
    let stroke = egui::Stroke::new(CURSOR_RIM, palette().brand.far_wave);
    for dir in [egui::vec2(dx as f32, 0.0), egui::vec2(0.0, dy as f32)] {
        if dir == egui::Vec2::ZERO {
            continue;
        }
        let side = dir.rot90() * reach;
        let base = pos - dir * reach;
        let points = vec![pos + dir * reach, base + side, base - side];
        painter.add(egui::Shape::convex_polygon(points, fill, stroke));
    }
}
