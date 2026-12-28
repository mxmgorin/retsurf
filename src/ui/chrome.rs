//! The toolbar-and-viewport chrome: position and auto-hide, the scroll that
//! drives the hide, the layout decided before the egui closure, and the SDL
//! resize fast path that must agree with it on the reserved strip.

use super::{AppUi, ChromeHidden, ToolbarLayout};
use crate::browser::AppBrowser;
use crate::config::ToolbarPosition;
use crate::platform::window::AppWindow;
use crate::ui::Focus;
use egui_sdl2::egui;
use std::time::Duration;

/// How long the auto-hide bar takes to slide fully in or out.
const TOOLBAR_SLIDE: Duration = Duration::from_millis(200);

impl AppUi {
    /// The engines the search glyphs offer, and the one the empty fields name.
    pub fn set_search_engines(&mut self, browser: &crate::config::BrowserConfig) {
        self.search_engines = super::search_picker::SearchEngines::new(browser);
    }

    /// The filter Game Mode draws the page through (live config change).
    pub fn set_shader(&mut self, shader: &str) {
        self.shader = shader.to_string();
    }

    /// The rows the shader sees the game in (live config change).
    #[inline]
    pub fn set_shader_resolution(&mut self, resolution: crate::config::ShaderResolution) {
        self.shader_resolution = resolution;
    }

    /// Draw the pad cursor over a game or not (live config change).
    #[inline]
    pub fn set_game_cursor(&mut self, on: bool) {
        self.game_cursor = on;
    }

    /// Keep toasts and the loading edge off the page.
    #[inline]
    pub fn set_kiosk(&mut self, on: bool) {
        self.kiosk = on;
    }

    /// Move the toolbar to a window edge (live config change).
    #[inline]
    pub fn set_toolbar_position(&mut self, pos: ToolbarPosition) {
        self.toolbar_position = pos;
    }

    /// Enable/disable scroll-driven auto-hide (live config change). Re-showing
    /// the toolbar avoids leaving it stuck hidden from a prior scroll.
    #[inline]
    pub fn set_toolbar_autohide(&mut self, on: bool) {
        self.toolbar_autohide = on;
        if !on {
            self.toolbar_shown = true;
        }
    }

    /// Scroll the page and feed everything a scroll drives in one call — the only
    /// spelling of the set, so a scroll site cannot silently skip one.
    pub fn scroll_page(&mut self, browser: &AppBrowser, dx: f32, dy: f32, x: f32, y: f32) {
        browser.scroll(dx, dy, x, y);
        self.page_scrolled(dy);
    }

    /// Feed everything a scroll drives for one the engine performs itself.
    pub fn page_scrolled(&mut self, dy: f32) {
        self.notify_page_scroll(dy);
        // Hint rects are viewport-relative, so page movement invalidates them.
        self.hints.mark_stale();
    }

    /// Feed a page-scroll delta (the same `dy` handed to [`AppBrowser::scroll`]:
    /// positive reveals lower content) so the toolbar can hide on scroll-down and
    /// reveal on scroll-up. Accumulates to a threshold; a no-op without auto-hide.
    fn notify_page_scroll(&mut self, dy: f32) {
        if !self.toolbar_autohide || dy == 0.0 {
            return;
        }
        // Reset the accumulator on a direction change so a flick the other way
        // responds immediately instead of cancelling out a long prior drag.
        if (dy > 0.0) != (self.scroll_accum > 0.0) {
            self.scroll_accum = 0.0;
        }
        self.scroll_accum += dy;
        const THRESHOLD: f32 = 48.0;
        if self.scroll_accum > THRESHOLD {
            self.toolbar_shown = false;
            self.scroll_accum = 0.0;
        } else if self.scroll_accum < -THRESHOLD {
            self.toolbar_shown = true;
            self.scroll_accum = 0.0;
        }
    }

    /// Resize the browser to the web-view area on SDL window-resize events:
    /// egui's reactive sizing reads the central rect a frame later. Shares
    /// `browser_viewport` with [`AppUi::update`], so the two never double-resize.
    pub fn resize_browser(&mut self, window: &AppWindow, browser: &AppBrowser) {
        let (dw, dh) = window.drawable_size();
        if dw == 0 || dh == 0 {
            return;
        }
        // An auto-hide bar floats as an overlay on either edge, so the web view
        // stays full-height; without auto-hide the bar reserves a strip.
        let overlay = self.toolbar_autohide;
        let toolbar_px = if overlay {
            0
        } else {
            (self.toolbar_height * self.egui_ctx.pixels_per_point()).round() as u32
        };
        let size = (dw, dh.saturating_sub(toolbar_px).max(1));
        if size != self.browser_viewport {
            self.browser_viewport = size;
            self.forced_passes = self.forced_passes.max(1);
            browser.resize(size.0, size.1);
        }
    }

    /// Decide the toolbar layout before the egui closure (these reads borrow all
    /// of `self`, which can't overlap `egui.run`). Auto-hide floats the bar: a
    /// strip that came and went would resize the web view, a full Servo reflow.
    pub(super) fn toolbar_layout(&self, chrome_hidden: ChromeHidden) -> ToolbarLayout {
        // Game Mode is the exception: nothing it opens types into the chrome,
        // so an overlay of its own must not bring the bar back over the game.
        let address = self.address_bar_editing();
        let typing = match chrome_hidden.home {
            // Home without a bar has its own field; only the address brings the bar.
            true => address,
            // Nor do the edge drawers, nor a launched bookmark, which has no bar.
            false => {
                !matches!(self.focus(), Focus::Page | Focus::Drawer)
                    && !chrome_hidden.game_mode
                    && !chrome_hidden.launched
            }
        };
        ToolbarLayout {
            position: self.toolbar_position,
            // Typing still wins: auto-hide forces the bar up for a focused field,
            // and a hidden chrome must not leave an invisible address bar to type into.
            shown: typing
                || (!chrome_hidden.any() && (!self.toolbar_autohide || self.toolbar_shown)),
            overlay: self.toolbar_autohide,
        }
    }

    /// How much of the auto-hide bar shows this frame, from `0.0` to `1.0`,
    /// sliding toward `shown`. Jumps under software composition, where every
    /// frame that moves the page is a full redraw.
    pub(super) fn toolbar_reveal(&self, ctx: &egui::Context, shown: bool) -> f32 {
        let time = match self.browser_tex_id {
            Some(_) => TOOLBAR_SLIDE.as_secs_f32(),
            None => 0.0,
        };
        ctx.animate_bool_with_time_and_easing(
            egui::Id::unique("toolbar_slide"),
            shown,
            time,
            egui::emath::easing::cubic_out,
        )
    }

    /// Whether the pointer is on the toolbar or an overlay rather than the page.
    pub(super) fn is_pointer_over_chrome(&self, window: &AppWindow) -> bool {
        let Some(pos) = window.pointer_pos_in_points() else {
            return false;
        };
        self.toolbar_rect.contains(pos) || self.is_over_overlay(pos)
    }

    /// Whether a *pixel*-space point (raw SDL finger events) lands on the page,
    /// not the chrome.
    pub fn point_over_webview(&self, x_px: f32, y_px: f32) -> bool {
        let pos = egui::pos2(x_px, y_px) / self.egui_ctx.pixels_per_point();
        !self.toolbar_rect.y_range().contains(pos.y) && !self.is_over_overlay(pos)
    }

    /// The web view's on-screen share that the toolbar leaves uncovered.
    pub(super) fn page_uncovered(&self, ctx: &egui::Context) -> egui::Rect {
        let mut area = self.webview_rect.intersect(ctx.content_rect());
        if self.toolbar_rect.is_positive() {
            match self.toolbar_position {
                ToolbarPosition::Top => area.min.y = area.min.y.max(self.toolbar_rect.bottom()),
                ToolbarPosition::Bottom => area.max.y = area.max.y.min(self.toolbar_rect.top()),
            }
        }
        area
    }

    /// Whether an interactable area covers `pos`. The page's panel sits on the
    /// background layer, which egui registers as a full-screen area every pass.
    fn is_over_overlay(&self, pos: egui::Pos2) -> bool {
        self.egui_ctx
            .layer_id_at(pos)
            .is_some_and(|layer| layer.order != egui::Order::Background)
    }
}
