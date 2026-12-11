//! The toolbar (top or bottom, per the display config): navigation buttons, the
//! address bar, bookmark toggle, and the chips that jump into Hub sections.

use super::download_chip::Chip;
use super::mark::{Mark, RING_R};
use super::search_picker::{search_button, SearchEngines};
use super::theme;
use super::OskCaret;
use crate::app::command::{AppCommand, DrawerAction, HubAction};
use crate::browser::{BrowserCommand, BrowserState};
use crate::config::ToolbarPosition;
use crate::overlay::drawer::Drawer;
use crate::overlay::hub::Section;
use egui_phosphor::bold;
use egui_sdl2::egui::{self, Vec2};
use std::f32::consts::FRAC_1_SQRT_2;

/// Side of a toolbar icon slot (logical px), sized for a fingertip.
pub(super) const SLOT: f32 = 36.0;

/// Toolbar glyph size, a step up from [`theme::ICON_SIZE`] to fill the slot.
pub(super) const ICON: f32 = 19.0;

/// The address field's height, a step inside the toolbar's slots.
const FIELD_H: f32 = 28.0;

/// Glyphs inside the address field, a step under the toolbar's, and the width
/// of a button holding one.
const FIELD_ICON: f32 = 16.0;
const FIELD_BUTTON_W: f32 = 26.0;

/// The address field's text.
const FIELD_FONT: f32 = 14.0;

/// The zoom pill's text and height, sized to sit inside the address field.
const ZOOM_FONT: f32 = 12.0;
const ZOOM_PILL_H: f32 = 20.0;

/// The downloads count indicator on the ring's upper right, cut out of it by a
/// rim in the toolbar's fill; counts past the cap read as the cap plus `+`.
const INDICATOR_R: f32 = 6.25;
const INDICATOR_RIM: f32 = 1.5;
const INDICATOR_FONT: f32 = 9.0;
const INDICATOR_CAP: usize = 9;

fn icon(glyph: &str) -> egui::RichText {
    theme::icon(glyph).size(theme::text_size(ICON))
}

/// The address field's inner margin across; its rounded ends need the air.
const FIELD_MARGIN_X: i8 = 6;

/// Row height every item centers against: `Align::Center` only knows the height
/// laid out so far.
const ROW_H: f32 = SLOT;

/// Create a frameless button with square sizing, as used in the toolbar.
#[inline]
fn new_toolbar_button<'a>(text: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    egui::Button::new(text)
        .frame(false)
        .min_size(Vec2 { x: SLOT, y: SLOT })
}

/// Vertically centered: egui puts a TextEdit's text at the top of its box, and
/// this box is the field's height, not the text's.
#[inline]
fn new_text_edit<'a>(text: &'a mut String, id: &str) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text)
        .id(egui::Id::new(id))
        .vertical_align(egui::Align::Center)
        .font(egui::FontId::proportional(theme::text_size(FIELD_FONT)))
}

/// A frameless button inside the address field, its glyph muted unless `lit`.
fn add_field_button(ui: &mut egui::Ui, glyph: egui::RichText, lit: bool) -> egui::Response {
    let color = if lit {
        theme::palette().accent
    } else {
        theme::palette().muted
    };
    let button = egui::Button::new(glyph.size(theme::text_size(FIELD_ICON)).color(color))
        .frame(false)
        .min_size(Vec2 {
            x: FIELD_BUTTON_W,
            y: FIELD_H,
        });
    ui.add(button)
}

/// The glyph before the address: search while editing and on Home
/// (whose field is a search), else what the loaded page is.
fn site_glyph(page_url: &str, editing: bool) -> (&'static str, egui::Color32) {
    match page_url {
        url if editing || url == crate::browser::HOME_URL => {
            (bold::MAGNIFYING_GLASS, theme::palette().muted)
        }
        url if url.starts_with("https:") => (bold::LOCK_SIMPLE, theme::palette().muted),
        url if url.starts_with("http:") => (bold::LOCK_SIMPLE_OPEN, theme::palette().warn),
        _ => (bold::GLOBE_SIMPLE, theme::palette().muted),
    }
}

/// An address as read at rest: the host without scheme or `www.`, then the rest
/// of the URL. Anything that is not an http(s) URL reads as written, and the
/// Home as nothing, so the field shows its hint.
pub(super) fn display_address(location: &str) -> (String, String) {
    if location == crate::browser::HOME_URL {
        return (String::new(), String::new());
    }
    let Ok(url) = url::Url::parse(location) else {
        return (location.to_string(), String::new());
    };
    let Some(host) = url
        .host_str()
        .filter(|_| matches!(url.scheme(), "http" | "https"))
    else {
        return (location.to_string(), String::new());
    };
    let host = host.strip_prefix("www.").unwrap_or(host);
    let host = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };
    let start = url[..url::Position::BeforePath].len();
    let rest = &url.as_str()[start..];
    let rest = if rest == "/" { "" } else { rest };
    (host, rest.to_string())
}

/// Paint the at-rest address: the host in ink, the rest muted, cut to one
/// line. An address that reads as nothing gets the hint.
fn paint_display_address(ui: &egui::Ui, rect: egui::Rect, location: &str, hint: &str) {
    let (host, rest) = match display_address(location) {
        (host, _) if host.is_empty() && location.is_empty() => return,
        (host, _) if host.is_empty() => (String::new(), hint.to_string()),
        parts => parts,
    };
    let format = |color| egui::TextFormat {
        font_id: egui::FontId::proportional(theme::text_size(FIELD_FONT)),
        color,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::default();
    job.append(&host, 0.0, format(theme::palette().ink));
    job.append(&rest, 0.0, format(theme::palette().muted));
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let galley = ui.painter().layout_job(job);
    let at = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, theme::palette().ink);
}

/// Open the address for editing: focus the field with its text selected, so
/// typing replaces it.
pub(super) fn begin_edit(ctx: &egui::Context, state: &mut BrowserState) {
    let id = egui::Id::new(super::ids::LOCATION);
    let char_count = state.draft_mut().chars().count();
    ctx.memory_mut(|m| m.request_focus(id));
    // Focus given outside the field's own pass never reads as gained: select here.
    super::select_all(ctx, id, char_count);
}

/// The address field: a pill with the site glyph, the address, and its own
/// buttons. Editing (egui focus or the OSK typing here) swaps those buttons for
/// a clear button and shows the raw URL.
fn add_address_field(
    ui: &mut egui::Ui,
    state: &mut std::cell::RefMut<'_, BrowserState>,
    commands: &mut Vec<AppCommand>,
    inputs: &ToolbarInputs<'_>,
) {
    let id = egui::Id::new(super::ids::LOCATION);
    let editing = inputs.editing;
    let avail = ui.available_size();
    let radius = theme::corner(FIELD_H / 2.0);
    let mut refocus = false;
    let field = egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke(ui.visuals().widgets.inactive.bg_stroke)
        .corner_radius(radius)
        .inner_margin(egui::Margin::symmetric(FIELD_MARGIN_X, 0))
        .show(ui, |ui| {
            ui.set_min_width(avail.x - 2.0 * FIELD_MARGIN_X as f32);
            ui.set_height(FIELD_H);
            // The edit and the buttons sit in *disjoint* rects: an icon overlaid
            // on the text edit raced it for the hit-test.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if editing {
                    if !state.address().is_empty()
                        && add_field_button(ui, icon(bold::X_CIRCLE), false).clicked()
                    {
                        state.draft_mut().clear();
                        // The click took focus off the edit; hand it back.
                        refocus = true;
                    }
                } else {
                    // Disabled while loading: servo's WebView exposes no stop().
                    // Always the same Button widget — another kind churns egui's id.
                    let loading = state.is_loading();
                    let glyph = match loading {
                        true => bold::X,
                        false => bold::ARROW_CLOCKWISE,
                    };
                    let reload = ui
                        .add_enabled_ui(!loading, |ui| add_field_button(ui, icon(glyph), false))
                        .inner;
                    if reload.clicked() {
                        commands.push(AppCommand::Browser(BrowserCommand::Reload));
                    }
                    // Shown only off the config default, ahead of the icons so
                    // they never shift; clicking resets.
                    if let Some(pct) = inputs.zoom_pct {
                        if add_zoom_pill(ui, pct).clicked() {
                            commands.push(AppCommand::Browser(BrowserCommand::Zoom(0)));
                        }
                    }
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let (glyph, color) = site_glyph(state.page_url(), editing);
                    if glyph == bold::MAGNIFYING_GLASS {
                        let font = egui::FontId::proportional(theme::text_size(FIELD_ICON));
                        let engines = inputs.search_engines;
                        // A click took focus off the edit; hand it back.
                        if search_button(ui, glyph, font, engines, commands) && editing {
                            refocus = true;
                        }
                    } else {
                        ui.label(icon(glyph).size(theme::text_size(FIELD_ICON)).color(color));
                    }
                    let hint = &inputs.search_engines.hint;
                    if editing {
                        let draft = state.draft_mut();
                        if let Some(pos) = inputs.osk_caret {
                            super::park_caret(ui.ctx(), id, pos, draft.chars().count());
                        }
                        let hint = egui::RichText::new(hint).color(theme::palette().muted);
                        let edit = new_text_edit(draft, super::ids::LOCATION)
                            .frame(egui::Frame::new())
                            .hint_text(hint);
                        let location = ui.add_sized(ui.available_size(), edit);
                        if is_key_pressed(ui, location, egui::Key::Enter) {
                            commands.push(AppCommand::Browser(BrowserCommand::Load));
                        }
                    } else {
                        let (rect, rest) =
                            ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
                        paint_display_address(ui, rect, state.address(), hint);
                        if rest.on_hover_cursor(egui::CursorIcon::Text).clicked() {
                            begin_edit(ui.ctx(), state);
                        }
                    }
                });
            });
        });
    if refocus {
        ui.memory_mut(|m| m.request_focus(id));
    }
    // The accent ring while editing, matching egui's own TextEdit.
    if editing {
        // A selection bar has no stroke: a one-row field is lined in the frame color.
        let stroke = match theme::style().selection {
            theme::Selection::Bar => egui::Stroke::new(1.0, theme::palette().frame),
            theme::Selection::Wash => ui.visuals().selection.stroke,
        };
        ui.painter().rect_stroke(
            field.response.rect,
            radius,
            stroke,
            egui::StrokeKind::Inside,
        );
    }
}

/// A frameless button painting a rounded square with the tab count inside, like
/// a phone browser's. Painted rather than labelled, so the square reads as an
/// icon and not a selection.
fn add_tabs_button(ui: &mut egui::Ui, count: usize) -> egui::Response {
    // Scaled to match a glyph of [`ICON`].
    let scale = ICON / theme::ICON_SIZE;
    let (rect, resp) = ui.allocate_exact_size(
        Vec2 {
            x: 22.0 * scale,
            y: SLOT,
        },
        egui::Sense::click(),
    );
    let color = ui.style().interact(&resp).fg_stroke.color;
    Mark::Tabs(count).paint(ui.painter(), rect, ICON, color);
    resp
}

/// A frameless button painting the downloads as a ring around the download
/// glyph, filled by the share done or stepping an arc while a size is unknown,
/// then a check or a cross once they ended. An indicator counts more than one.
fn add_downloads_button(ui: &mut egui::Ui, chip: Chip) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(SLOT), egui::Sense::click());
    let palette = theme::palette();
    let painter = ui.painter();
    let c = rect.center();
    Mark::Downloads(chip).paint(painter, rect, ICON, palette.text);
    if let Chip::Running { count, .. } = chip {
        if count > 1 {
            let at = c + RING_R * FRAC_1_SQRT_2 * egui::vec2(1.0, -1.0);
            painter.circle(
                at,
                INDICATOR_R,
                palette.accent,
                egui::Stroke::new(INDICATOR_RIM, palette.window),
            );
            let label = match count {
                n if n > INDICATOR_CAP => format!("{INDICATOR_CAP}+"),
                n => n.to_string(),
            };
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(theme::text_size(INDICATOR_FONT)),
                palette.on_accent,
            );
        }
    }
    resp
}

/// The page zoom as a pill inside the address field.
fn add_zoom_pill(ui: &mut egui::Ui, pct: u16) -> egui::Response {
    let label = egui::RichText::new(format!("{pct}%")).size(theme::text_size(ZOOM_FONT));
    let pill = egui::Button::new(label)
        .fill(ui.visuals().widgets.inactive.weak_bg_fill)
        .corner_radius(theme::corner(ZOOM_PILL_H / 2.0))
        .min_size(Vec2 {
            x: 0.0,
            y: ZOOM_PILL_H,
        });
    ui.add(pill)
}

#[inline]
fn is_key_pressed(ui: &mut egui::Ui, response: egui::Response, key: egui::Key) -> bool {
    response.lost_focus() && ui.input(|i| i.key_pressed(key))
}

/// What one toolbar frame shows, snapshotted by the caller — one bundle, so
/// the panel and overlay spellings can't drift argument by argument.
pub(super) struct ToolbarInputs<'a> {
    pub tab_count: usize,
    /// The downloads button, which jumps to the section; absent while hidden.
    pub downloads: Chip,
    /// Page zoom percent; `None` at the config default, where no chip shows.
    pub zoom_pct: Option<u16>,
    /// The OSK's caret, when it types here; egui's caret is parked on it.
    pub osk_caret: Option<OskCaret>,
    /// Whether the address is being typed, by keyboard or OSK.
    pub editing: bool,
    pub position: ToolbarPosition,
    /// What the search glyph offers and the empty field names.
    pub search_engines: &'a SearchEngines,
}

/// The toolbar row — nav buttons, address-bar field, and the Quick Tabs/tab/download
/// chips — laid out left-to-right. Shared by the space-reserving panel
/// ([`add_toolbar`]) and the auto-hide overlay ([`add_toolbar_overlay`]).
fn toolbar_contents(
    ui: &mut egui::Ui,
    state: &mut std::cell::RefMut<'_, BrowserState>,
    commands: &mut Vec<AppCommand>,
    inputs: &ToolbarInputs<'_>,
) {
    // Height 0 so the row sizes to its content — the panel measures it,
    // and the overlay's `Area` has no bounded height to center within.
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_size().x, 0.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_height(ROW_H);
            // In the corner Quick Tabs opens from, the easiest place for a
            // thumb to find.
            let quick_tabs = icon(super::drawer::drawer_icon(Drawer::QuickTabs));
            if ui.add(new_toolbar_button(quick_tabs)).clicked() {
                commands.push(AppCommand::Drawer(DrawerAction::Toggle(Drawer::QuickTabs)));
            }
            if ui.add(new_toolbar_button(icon(bold::ARROW_LEFT))).clicked() {
                commands.push(AppCommand::Browser(BrowserCommand::Back));
            }
            if ui
                .add(new_toolbar_button(icon(bold::ARROW_RIGHT)))
                .clicked()
            {
                commands.push(AppCommand::Browser(BrowserCommand::Forward));
            }

            ui.add_space(2.0);
            // The chips sit at the right edge; the address bar fills the gap
            // between them and the navigation buttons.
            ui.allocate_ui_with_layout(
                ui.available_size(),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    // A freshly allocated ui does not inherit the row's floor.
                    ui.set_min_height(ROW_H);
                    let access = icon(super::drawer::drawer_icon(Drawer::QuickAccess));
                    if ui.add(new_toolbar_button(access)).clicked() {
                        commands.push(AppCommand::Drawer(DrawerAction::Toggle(
                            Drawer::QuickAccess,
                        )));
                    }
                    if inputs.downloads != Chip::Hidden
                        && add_downloads_button(ui, inputs.downloads).clicked()
                    {
                        commands.push(AppCommand::Hub(HubAction::Open));
                        commands.push(AppCommand::Hub(HubAction::SetSection(Section::Downloads)));
                    }
                    // Shown even at one tab, so the slot never moves.
                    if add_tabs_button(ui, inputs.tab_count).clicked() {
                        commands.push(AppCommand::Hub(HubAction::Open));
                        commands.push(AppCommand::Hub(HubAction::SetSection(Section::Tabs)));
                    }
                    add_address_field(ui, state, commands, inputs);
                },
            );
        },
    );
}

/// Thickness of the loading edge (logical px).
const LOADING_EDGE: f32 = 2.0;

/// Accent line along the toolbar's page-facing edge while the tab loads: static,
/// so unlike a spinner it repaints only when the load status flips. Painted into
/// the bar's own `layer`, so an overlay covering the toolbar covers it too.
fn paint_loading_edge(
    ctx: &egui::Context,
    layer: egui::LayerId,
    bar: egui::Rect,
    position: ToolbarPosition,
) {
    let top = match position {
        ToolbarPosition::Top => bar.bottom() - LOADING_EDGE,
        ToolbarPosition::Bottom => bar.top(),
    };
    paint_edge_line(ctx, layer, bar, top);
}

/// The loading edge while the toolbar is hidden: along the screen's edge on the
/// toolbar's side, in a layer above the page and Home. The caller
/// keeps it off while an overlay is up, which that layer would cover.
pub(super) fn paint_screen_loading_edge(ctx: &egui::Context, position: ToolbarPosition) {
    let screen = ctx.content_rect();
    let top = match position {
        ToolbarPosition::Top => screen.top(),
        ToolbarPosition::Bottom => screen.bottom() - LOADING_EDGE,
    };
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("loading_edge"));
    paint_edge_line(ctx, layer, screen, top);
}

/// The loading edge's accent line across `span`, its top at `top`.
fn paint_edge_line(ctx: &egui::Context, layer: egui::LayerId, span: egui::Rect, top: f32) {
    let edge = egui::Rect::from_min_size(
        egui::pos2(span.left(), top),
        Vec2 {
            x: span.width(),
            y: LOADING_EDGE,
        },
    );
    ctx.layer_painter(layer)
        .rect_filled(edge, 0.0, theme::palette().accent);
}

/// Draw the toolbar as a space-reserving panel anchored to `position`'s edge
/// (the central panel takes whatever's left). Returns the panel's screen rect.
pub(super) fn add_toolbar(
    ui: &mut egui::Ui,
    state: &mut std::cell::RefMut<'_, BrowserState>,
    commands: &mut Vec<AppCommand>,
    inputs: &ToolbarInputs<'_>,
) -> egui::Rect {
    let frame = egui::Frame::default()
        .fill(ui.style().visuals.window_fill)
        .inner_margin(4.0);
    let panel = match inputs.position {
        ToolbarPosition::Top => egui::Panel::top("toolbar"),
        ToolbarPosition::Bottom => egui::Panel::bottom("toolbar"),
    };
    let response = panel
        .frame(frame)
        .show(ui, |ui| toolbar_contents(ui, state, commands, inputs))
        .response;
    let rect = response.rect;
    if state.is_loading() {
        paint_loading_edge(ui.ctx(), response.layer_id, rect, inputs.position);
    }
    rect
}

/// Draw the toolbar as a floating overlay pinned to `position`'s edge — for
/// auto-hide, where the web view stays full-height and the caller skips this
/// call to hide the bar. Returns the bar's screen rect.
pub(super) fn add_toolbar_overlay(
    ctx: &egui::Context,
    width: f32,
    past_edge: f32,
    state: &mut std::cell::RefMut<'_, BrowserState>,
    commands: &mut Vec<AppCommand>,
    inputs: &ToolbarInputs<'_>,
) -> egui::Rect {
    let frame = egui::Frame::default()
        .fill(ctx.global_style().visuals.window_fill)
        .inner_margin(4.0);
    let (align, offset) = match inputs.position {
        ToolbarPosition::Top => (egui::Align2::CENTER_TOP, -past_edge),
        ToolbarPosition::Bottom => (egui::Align2::CENTER_BOTTOM, past_edge),
    };
    // Unconstrained to slide past the edge, unfaded so the slide is its one transition.
    let area = egui::Area::new(egui::Id::new("toolbar_overlay"))
        .order(egui::Order::Foreground)
        .anchor(align, egui::vec2(0.0, offset))
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_width(width);
            frame
                .show(ui, |ui| toolbar_contents(ui, state, commands, inputs))
                .response
                .rect
        });
    let rect = area.inner;
    if state.is_loading() {
        paint_loading_edge(ctx, area.response.layer_id, rect, inputs.position);
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::display_address;

    fn shown(location: &str) -> (String, String) {
        display_address(location)
    }

    #[test]
    fn the_host_drops_scheme_and_www() {
        let (host, rest) = shown("https://www.example.com/a/b?q=1#top");
        assert_eq!(
            (host.as_str(), rest.as_str()),
            ("example.com", "/a/b?q=1#top")
        );
    }

    #[test]
    fn a_bare_root_reads_as_the_host_alone() {
        assert_eq!(
            shown("http://example.com/"),
            ("example.com".into(), String::new())
        );
        let (host, _) = shown("http://localhost:8080/x");
        assert_eq!(host, "localhost:8080");
    }

    /// A half-typed draft or a non-web scheme must not be rewritten.
    #[test]
    fn anything_else_reads_as_written() {
        assert_eq!(shown("some search"), ("some search".into(), String::new()));
        let data = "data:text/html,hi";
        assert_eq!(shown(data), (data.into(), String::new()));
    }

    #[test]
    fn home_reads_as_nothing() {
        assert_eq!(
            shown(crate::browser::HOME_URL),
            (String::new(), String::new())
        );
    }
}
