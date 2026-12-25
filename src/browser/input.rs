//! Driving the page on [`AppBrowser`]: pointer/scroll input, and the evaluated
//! scripts that ask the page for what the embedder API cannot (hint rects,
//! clearing a field, scrolling the focused element clear of the OSK).

use super::AppBrowser;
use crate::config::HintColors;
use crate::event::user::UserEvent;
use crate::overlay::hints::{Hint, PageColors};

impl AppBrowser {
    /// A web-view point in the pixels the page is rendered and hit-tested in.
    #[inline]
    fn page_px(&self, x: f32, y: f32) -> (f32, f32) {
        let scale = self.inner.hidpi.get();
        (x * scale, y * scale)
    }

    /// Point the page at `(x, y)` (web-view points), so `:hover` and JS follow.
    pub fn mouse_move(&self, x: f32, y: f32) {
        let (x, y) = self.page_px(x, y);
        self.handle_input(servo::InputEvent::MouseMove(
            crate::event::sdl2_servo::into_mouse_move_event(x, y),
        ));
    }

    /// Press or release `button` at `(x, y)` (web-view points).
    pub fn mouse_button(&self, button: sdl2::mouse::MouseButton, x: f32, y: f32, down: bool) {
        let (x, y) = self.page_px(x, y);
        self.handle_input(servo::InputEvent::MouseButton(
            crate::event::sdl2_servo::into_mouse_button_event(button, x, y, down),
        ));
    }

    /// The DOM `wheel` event at `(x, y)` (web-view points). Fires handlers only —
    /// [`Self::scroll`] is what moves the page.
    pub fn wheel(&self, dx: i32, dy: i32, x: f32, y: f32) {
        let (x, y) = self.page_px(x, y);
        self.handle_input(servo::InputEvent::Wheel(
            crate::event::sdl2_servo::into_wheel_event(dx, dy, x, y),
        ));
    }

    /// A touch point of `finger` at `(x, y)` (web-view points). The engine pans,
    /// flings, pinches and clicks with these.
    pub fn touch(&self, kind: servo::TouchEventType, finger: i64, x: f32, y: f32) {
        let (x, y) = self.page_px(x, y);
        self.handle_input(servo::InputEvent::Touch(servo::TouchEvent::new(
            kind,
            servo::TouchId(finger as i32),
            servo::DevicePoint::new(x, y).into(),
            servo::TouchPointerType::Touch,
        )));
    }

    /// Take focus off the page's text field, as a closed keyboard does.
    #[cfg(target_os = "android")]
    pub fn dismiss_text_input(&self) {
        // Cleared now, or the keyboard rises again before the page's blur lands.
        if self.inner.ime_control.take().is_some() {
            self.handle_input(servo::InputEvent::Ime(servo::ImeEvent::Dismissed));
        }
    }

    /// Type `text` into the page, one key press per character; control
    /// characters are dropped.
    #[cfg(target_os = "android")]
    pub fn type_text(&self, text: &str) {
        for c in text.chars().filter(|c| !c.is_control()) {
            for down in [true, false] {
                self.handle_input(servo::InputEvent::Keyboard(
                    crate::event::sdl2_servo::char_keyboard_event(c, false, down),
                ));
            }
        }
    }

    pub fn handle_input(&self, event: servo::InputEvent) {
        let Some(tab) = self.inner.active_webview() else {
            return;
        };

        tab.notify_input_event(event.clone());

        if let servo::InputEvent::MouseButton(be) = event
            && be.action == servo::MouseButtonAction::Down
        {
            match be.button {
                servo::MouseButton::Back => _ = tab.go_back(1),
                servo::MouseButton::Forward => _ = tab.go_forward(1),
                _ => {}
            }
        }
    }

    /// Scroll the active page by a delta at `(x, y)`, both in web-view points.
    /// Positive `dy` reveals content lower on the page. This is the native
    /// compositor scroll (`InputEvent::Wheel` only fires the DOM event).
    pub fn scroll(&self, dx: f32, dy: f32, x: f32, y: f32) {
        let Some(tab) = self.inner.active_webview() else {
            return;
        };
        let (dx, dy) = self.page_px(dx, dy);
        let (x, y) = self.page_px(x, y);
        let delta = servo::Scroll::Delta(servo::DeviceVector2D::new(dx, dy).into());
        let point = servo::DevicePoint::new(x, y).into();
        tab.notify_scroll_event(delta, point);
    }

    /// Empty the page's focused field (the keyboard's Clr key), notifying the
    /// page as a real edit would.
    pub fn clear_focused_field(&self) {
        let Some(webview) = self.inner.active_webview() else {
            return;
        };
        webview.evaluate_javascript(CLEAR_FIELD_JS, |_| {});
    }

    /// Scroll the page so its focused element clears the bottom `covered`
    /// fraction of the viewport — the on-screen keyboard, which the page knows
    /// nothing about. In-page because only the document knows where its focused
    /// element is; Servo's IME rect is frame-relative CSS (its own FIXME).
    pub fn lift_focus_above(&self, covered: f32) {
        let Some(webview) = self.inner.active_webview() else {
            return;
        };
        let js = LIFT_FOCUS_JS.replace("COVERED", &format!("{covered:.4}"));
        webview.evaluate_javascript(js, |_| {});
    }

    /// Ask the active page for its visible clickable elements (hint mode). Runs
    /// asynchronously; the rects land in `hint_rects` (drained via
    /// [`Self::take_hint_rects`]) and a wake-up event is sent. An evaluation
    /// error yields an empty list, which exits hint mode. With `colors` reading
    /// the page, each hint also carries its element's colors.
    pub fn collect_hints(&self, colors: HintColors) {
        let Some(webview) = self.inner.active_webview() else {
            // A round that began has to end, or hint mode waits on rects that
            // are never coming; an empty list exits it.
            *self.inner.hint_rects.borrow_mut() = Some(vec![]);
            self.inner.event_sender.send(UserEvent::HintsReady);
            return;
        };
        let inner = self.inner.clone();
        let page_colors = colors == HintColors::Page;
        let js = format!("{COLLECT_HINTS_JS}({page_colors})");
        webview.evaluate_javascript(js, move |result| {
            let mut hints = vec![];
            match result {
                // The script returns a flat array, `HINT_ENTRIES` per element:
                // x, y, w, h (viewport-relative CSS px), the link's URL, then
                // its text and ground colors.
                Ok(servo::JSValue::Array(values)) => {
                    let num = |v: &servo::JSValue| match v {
                        servo::JSValue::Number(n) => Some(*n as f32),
                        _ => None,
                    };
                    let color = |v: &servo::JSValue| match v {
                        servo::JSValue::Number(n) => rgb(*n),
                        _ => None,
                    };
                    for c in values.as_chunks::<HINT_ENTRIES>().0 {
                        let (Some(x), Some(y), Some(w), Some(h)) =
                            (num(&c[0]), num(&c[1]), num(&c[2]), num(&c[3]))
                        else {
                            continue;
                        };
                        let url = match &c[4] {
                            servo::JSValue::String(s) if !s.is_empty() => Some(s.clone()),
                            _ => None,
                        };
                        let colors = match (color(&c[5]), color(&c[6])) {
                            (Some(ink), Some(ground)) => Some(PageColors { ink, ground }),
                            _ => None,
                        };
                        hints.push(Hint {
                            x,
                            y,
                            w,
                            h,
                            url,
                            colors,
                        });
                    }
                }
                Ok(other) => log::warn!("hint collection returned unexpected value: {other:?}"),
                Err(e) => log::warn!("hint collection failed: {e:?}"),
            }
            *inner.hint_rects.borrow_mut() = Some(hints);
            inner.event_sender.send(UserEvent::HintsReady);
        });
    }

    /// Take the rects from the last hint collection, if it has finished since
    /// the previous call. Drained once per frame by the main loop.
    #[inline]
    pub fn take_hint_rects(&self) -> Option<Vec<Hint>> {
        self.inner.hint_rects.borrow_mut().take()
    }
}

/// A `0xRRGGBB` color from the hint script; `None` for its unknown, `-1`.
fn rgb(value: f64) -> Option<[u8; 3]> {
    (value >= 0.0).then(|| {
        let [_, r, g, b] = (value as u32).to_be_bytes();
        [r, g, b]
    })
}

/// Empty the focused field, firing the events a page listens for.
const CLEAR_FIELD_JS: &str = include_str!("assets/clear_field.js");

/// Scroll the focused element clear of the viewport's bottom `COVERED` fraction
/// (substituted by [`AppBrowser::lift_focus_above`]). A fraction, not a pixel
/// count, so it needs no CSS-px / logical-px conversion.
const LIFT_FOCUS_JS: &str = include_str!("assets/lift_focus.js");

/// Values the hint script lists per element.
const HINT_ENTRIES: usize = 7;

/// A function of `PAGE_COLORS`, whether to read each element's colors, that
/// collects the visible clickable elements as a flat `[x, y, w, h, …]` array
/// of [`HINT_ENTRIES`] per element (viewport-relative CSS px). Skips off-viewport,
/// zero-size, hidden, covered and click-through elements; capped so a link-farm
/// page can't flood the IPC channel. Cross-origin iframes are unreachable from
/// the top document — their content gets no hints (the virtual cursor remains
/// the fallback).
const COLLECT_HINTS_JS: &str = include_str!("assets/collect_hints.js");
