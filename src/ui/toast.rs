//! Toasts: a one-line message over the page for something that happened with no
//! visible effect of its own, gone again after a moment. One at a time; a new
//! one replaces whatever is up. Every toast is a pill at the bottom centre: an
//! icon, then words and key caps, fading out at the end of its time.

use super::AppUi;
use super::theme::{ROW_FONT, corner, palette, text_size};
use crate::browser::BrowserToast;
use crate::config::ToolbarPosition;
use egui_phosphor::bold;
use egui_sdl2::egui;
use std::time::{Duration, Instant};

/// The toast's bottom edge above the floor; clears the overlays' bottom hint lines.
const LIFT: f32 = 36.0;

/// How long a toast stays up unless its caller asks for longer.
pub const TOAST: Duration = Duration::from_secs(2);

/// Outlasts a plain toast: nothing else explains the vanished tab.
pub const NOTICE: Duration = Duration::from_secs(6);

/// The tail of a toast's time over which it fades out.
pub(super) const FADE: Duration = Duration::from_millis(400);

/// What a toast says: an icon, then words and key caps in reading order.
#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    icon: &'static str,
    /// Something went wrong or was refused, which the icon's colour says.
    warn: bool,
    pub(super) parts: Vec<Part>,
}

/// One run of a [`Toast`]'s line.
#[derive(Clone, PartialEq, Debug)]
pub enum Part {
    Text(String),
    /// A key or button, drawn framed like a key.
    Key(String),
}

impl Toast {
    /// `text` after `icon`.
    pub fn new(icon: &'static str, text: impl Into<String>) -> Self {
        Self::parts(icon, vec![Part::Text(text.into())])
    }

    /// A line of words and keys after `icon`.
    pub fn parts(icon: &'static str, parts: Vec<Part>) -> Self {
        Self {
            icon,
            warn: false,
            parts,
        }
    }

    /// `text` as a warning: something did not happen, or happened against the
    /// user's wishes.
    pub fn warn(text: impl Into<String>) -> Self {
        Self {
            warn: true,
            ..Self::new(bold::WARNING, text)
        }
    }
}

pub(super) struct ShownToast {
    toast: Toast,
    until: Instant,
    /// Not drawn yet. A toast raised outside input needs forced passes of its
    /// own, or its first sizing frame is the only one it gets.
    fresh: bool,
}

impl AppUi {
    /// Show `toast` for [`TOAST`].
    pub fn toast(&mut self, toast: Toast) {
        self.toast_for(toast, TOAST);
    }

    pub fn toast_for(&mut self, toast: Toast, shown: Duration) {
        if self.kiosk {
            return;
        }
        self.toast = Some(ShownToast {
            toast,
            until: Instant::now() + shown,
            fresh: true,
        });
    }

    /// Whether a toast went up since the last call.
    pub(super) fn take_fresh_toast(&mut self) -> bool {
        self.toast
            .as_mut()
            .is_some_and(|t| std::mem::take(&mut t.fresh))
    }

    /// Time left on the current toast, or `None` once it has gone.
    pub(super) fn toast_visible_for(&self) -> Option<Duration> {
        self.toast
            .as_ref()
            .and_then(|t| t.until.checked_duration_since(Instant::now()))
    }

    /// Draw the toast at the bottom centre, clear of the hint bars and of
    /// whatever holds the bottom edge (a bottom toolbar, the keyboard).
    /// Returns whether a toast was drawn.
    pub(super) fn add_toast(&self, ctx: &egui::Context) -> bool {
        let (Some(shown), Some(left)) = (self.toast.as_ref(), self.toast_visible_for()) else {
            return false;
        };
        // One layer fades at a time: translucent content over a translucent pill
        // stacks, so the key caps would outlast the rest.
        let fade = (left.as_secs_f32() / FADE.as_secs_f32()).min(1.0);
        let pill = (2.0 * fade).min(1.0);
        let content = (2.0 * fade - 1.0).max(0.0);
        let screen = ctx.content_rect();
        let mut floor = screen.bottom();
        if self.toolbar_position == ToolbarPosition::Bottom && self.toolbar_rect.is_positive() {
            floor = floor.min(self.toolbar_rect.top());
        }
        if self.osk.visible {
            floor = floor.min(screen.bottom() - self.osk_height);
        }
        egui::Area::new(egui::Id::new("toast"))
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(egui::pos2(screen.center().x, floor - LIFT))
            // Above every overlay: within one order egui raises whichever area
            // was last clicked, which would bury a toast under the Hub.
            .order(egui::Order::Tooltip)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(pill);
                add_pill(ui, &shown.toast, content);
            });
        true
    }
}

/// The pill with its line drawn at `content` opacity over it.
fn add_pill(ui: &mut egui::Ui, toast: &Toast, content: f32) {
    egui::Frame::new()
        .fill(palette().panel)
        .stroke(egui::Stroke::new(1.0, palette().border))
        .corner_radius(corner(egui::CornerRadius::same(u8::MAX)))
        .inner_margin(egui::Margin::symmetric(16, 8))
        .show(ui, |ui| {
            ui.multiply_opacity(content);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let tint = if toast.warn {
                    palette().warn
                } else {
                    palette().accent
                };
                ui.label(
                    egui::RichText::new(toast.icon)
                        .color(tint)
                        .size(text_size(ROW_FONT)),
                );
                for part in &toast.parts {
                    match part {
                        Part::Text(text) => {
                            let text = egui::RichText::new(text)
                                .color(palette().ink)
                                .size(text_size(ROW_FONT));
                            ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend));
                        }
                        Part::Key(key) => super::keys::key_cap(ui, key, ROW_FONT),
                    }
                }
            });
        });
}

/// How a [`BrowserToast`] reads on screen.
pub fn browser_toast(toast: BrowserToast) -> Toast {
    Toast::warn(match toast {
        BrowserToast::UnusedTabClosed { cap } => {
            format!("Tab limit ({cap}): closed the tab used longest ago")
        }
        BrowserToast::PopupRefused { cap } => {
            format!("Tab limit ({cap}): the page could not open a tab")
        }
    })
}
