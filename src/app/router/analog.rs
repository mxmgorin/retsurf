//! Per-pass analog motion: the cursor and page scroll on the bare page, held
//! steps over an overlay, and the keyboard's own stick.

use crate::app::App;
use crate::app::command::{Analog, AppCommand, InputCommand};
use crate::event::gamepad::cursor_curve;
use crate::event::nav_repeat::{NavRepeat, Pace};
use crate::overlay::osk::PadInput;
use crate::ui::Focus;
use std::time::{Duration, Instant};

/// Longest gap between passes that still integrates as motion.
const MAX_GAP: Duration = Duration::from_millis(100);

/// Most motion one pass integrates, so one slow pass cannot jump the cursor.
const MAX_STEP: Duration = Duration::from_millis(50);

/// What analog motion carries from one pass to the next.
pub(in crate::app) struct Sticks {
    /// When motion was last integrated.
    last_tick: Instant,
    /// Held-stick steps over an overlay.
    nav_repeat: NavRepeat,
}

impl Sticks {
    pub(in crate::app) fn new() -> Self {
        Self {
            last_tick: Instant::now(),
            nav_repeat: NavRepeat::new(),
        }
    }

    /// Seconds this pass's motion integrates over.
    fn dt(&mut self, now: Instant) -> f32 {
        let gap = now - self.last_tick;
        self.last_tick = now;
        // The loop blocks on input while idle, so the first frame after a press
        // would integrate the whole gap; an over-long frame is a fresh start.
        if gap > MAX_GAP {
            0.0
        } else {
            gap.min(MAX_STEP).as_secs_f32()
        }
    }
}

impl App {
    /// Apply per-frame analog state: grid navigation while the keyboard is open,
    /// otherwise cursor movement and page scroll. The roles of the D-pad and the
    /// sticks apply to the bare page only; an overlay gets the raw aim.
    pub(super) fn route_analog(&mut self, analog: Analog, out: &mut Vec<AppCommand>) {
        let Analog {
            aim,
            stick,
            cursor,
            cursor_uncurved,
            scroll,
            right,
        } = analog;
        self.ui.set_edge_scroll((0, 0));
        let now = Instant::now();
        let dt = self.sticks.dt(now);
        // Scalar copies: the config holds non-Copy data (the bindings map), so
        // it can't be borrowed across the `&mut self` calls below.
        let cfg = &self.config.controls;
        let (cursor_speed, scroll_speed, nav_threshold, edge_scroll) = (
            cfg.cursor_speed,
            cfg.scroll_speed,
            cfg.nav_threshold,
            cfg.edge_scroll,
        );
        let (deadzone, curve) = (cfg.deadzone, cfg.cursor_curve);
        let pace = Pace {
            threshold: nav_threshold,
            initial: Duration::from_millis(cfg.nav_initial_delay_ms),
            repeat: Duration::from_millis(cfg.nav_repeat_ms),
        };

        // The right stick carries the keyboard at cursor speed, and scrolls the
        // page once it is pinned against an edge.
        if right != (0.0, 0.0) {
            let step = cursor_speed * dt;
            let moved = self.osk_input(PadInput::Move(right.0 * step, right.1 * step), out);
            if moved && edge_scroll {
                self.edge_scroll(right, self.ui.osk_clipped(), scroll_speed * dt);
            }
        }
        // The keyboard may claim the stick.
        if self.osk_input(PadInput::Stick(stick, nav_threshold), out) {
            return;
        }

        // Over an overlay the stick becomes the same discrete `Nav` steps the
        // keyboard arrows emit, so both devices share one execution path.
        if self.ui.focus() != Focus::Page {
            // Hint mode with combos on hops on the stick alone: the D-pad is
            // reserved for combo symbols, so it must not also drive a hop.
            let nav_vec = if self.ui.focus() == Focus::Hints && self.ui.hints.show_codes {
                stick
            } else {
                aim
            };
            if let Some((dx, dy)) = self.sticks.nav_repeat.step(nav_vec, &pace, now) {
                out.push(AppCommand::Input(InputCommand::Nav(dx, dy)));
            }
            // In hint mode the right stick still scrolls the page; the scroll
            // itself schedules the re-collect its movement calls for.
            if self.ui.hints.visible && scroll != (0.0, 0.0) {
                let (dx, dy) = (scroll.0 * scroll_speed * dt, scroll.1 * scroll_speed * dt);
                let (x, y) = self.ui.hints.anchor(self.ui.cursor_browser_rel());
                self.ui.scroll_page(&self.browser, dx, dy, x, y);
            }
            return;
        }

        let page_aim = (
            (cursor_uncurved.0 + cursor.0).clamp(-1.0, 1.0),
            (cursor_uncurved.1 + cursor.1).clamp(-1.0, 1.0),
        );
        if page_aim != (0.0, 0.0) {
            // Only the stick's share of the aim takes the curve: the D-pad is
            // already full deflection, and Game Mode curves its own sticks.
            let curved = cursor_curve(cursor, deadzone, curve);
            let aim = (
                (cursor_uncurved.0 + curved.0).clamp(-1.0, 1.0),
                (cursor_uncurved.1 + curved.1).clamp(-1.0, 1.0),
            );
            let clipped = self.ui.move_cursor(
                aim.0 * cursor_speed * dt,
                aim.1 * cursor_speed * dt,
                &self.window,
            );
            if edge_scroll && !self.browser.in_game_mode() {
                self.edge_scroll(aim, clipped, scroll_speed * dt);
            }
            // Only hover the page while the cursor is over it; over the toolbar
            // there's nothing in Servo to point at.
            if self.ui.cursor_over_browser() {
                let (x, y) = self.ui.cursor_browser_rel();
                self.browser.mouse_move(x, y);
            }
        }

        if scroll != (0.0, 0.0) && self.ui.cursor_over_browser() {
            // Stick down (+1) reveals lower content (positive Servo dy).
            let (dx, dy) = (scroll.0 * scroll_speed * dt, scroll.1 * scroll_speed * dt);
            let (x, y) = self.ui.cursor_browser_rel();
            self.ui.scroll_page(&self.browser, dx, dy, x, y);
        }
    }

    /// Scroll the page along each axis where the window edge clipped the cursor,
    /// at the scroll stick's rate (`step` is px per unit of deflection this frame).
    fn edge_scroll(&mut self, aim: (f32, f32), clipped: (f32, f32), step: f32) {
        // Clipped against the push, not by a window that shrank under the cursor.
        let dir = |aim: f32, clip: f32| {
            if aim * clip > 0.0 {
                aim.signum() as i8
            } else {
                0
            }
        };
        let dir = (dir(aim.0, clipped.0), dir(aim.1, clipped.1));
        let (width, height) = (self.ui.browser_area_width(), self.ui.browser_area_height());
        if dir == (0, 0) || width <= 0.0 || height <= 0.0 {
            return;
        }
        let along = |dir: i8, aim: f32| if dir != 0 { aim * step } else { 0.0 };
        let (dx, dy) = (along(dir.0, aim.0), along(dir.1, aim.1));
        // Hit-tested at mid-viewport: an edge usually sits in a sticky header or bar.
        self.ui
            .scroll_page(&self.browser, dx, dy, width / 2.0, height / 2.0);
        self.ui.set_edge_scroll(dir);
    }
}
