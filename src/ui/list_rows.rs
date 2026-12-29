//! The rows of the full-screen lists: two-line rows with an icon and trailing
//! actions, and the list that scrolls under a row pinned beside it.

use super::OskCaret;
use super::favicon::PageIcons;
use super::panel::{self, ROW_GAP, ROW_H, ROW_RADIUS, Tone, section_scroll, unframed_unless};
use super::theme::{self, ROW_FONT, palette, text_size};
use super::toolbar::{ICON, SLOT};
use crate::app::command::{AppCommand, HubAction};
use egui_phosphor::{bold, fill};
use egui_sdl2::egui;
use std::sync::Arc;

/// A row's delete action at `slot`, accent on the selected row.
pub(super) fn delete_button(
    ui: &mut egui::Ui,
    slot: egui::Rect,
    selected: bool,
    dim: egui::Color32,
) -> egui::Response {
    let color = if selected { palette().accent } else { dim };
    row_action(
        ui,
        slot,
        theme::icon(bold::X).color(theme::ink(selected, color)),
    )
}

/// A row's bookmark toggle at `slot`.
pub(super) fn bookmark_button(
    ui: &mut egui::Ui,
    slot: egui::Rect,
    bookmarked: bool,
    selected: bool,
    dim: egui::Color32,
) -> egui::Response {
    let glyph = if bookmarked {
        theme::icon_fill(fill::BOOKMARK_SIMPLE).color(theme::ink(selected, palette().accent))
    } else {
        theme::icon(bold::BOOKMARK_SIMPLE).color(theme::ink(selected, dim))
    };
    row_action(ui, slot, glyph)
}

/// A row's action at `slot` inside the row: a bare glyph, framed under the
/// pointer to show which action a click hits.
fn row_action(ui: &mut egui::Ui, slot: egui::Rect, glyph: egui::RichText) -> egui::Response {
    let button = egui::Button::new(glyph.size(text_size(ICON)))
        .corner_radius(theme::corner(ROW_RADIUS))
        .frame_when_inactive(false);
    ui.put(slot, button)
}

/// The `index`th action slot at `row`'s trailing end, counted from the far
/// end: a toolbar-sized square.
pub(super) fn action_slot(row: egui::Rect, index: usize) -> egui::Rect {
    let right = row.right() - ROW_GAP - index as f32 * SLOT;
    egui::Rect::from_center_size(
        egui::pos2(right - SLOT / 2.0, row.center().y),
        egui::Vec2::splat(SLOT),
    )
}

/// `row` short of its `count` trailing actions.
pub(super) fn actions_start(row: egui::Rect, count: usize) -> egui::Rect {
    row.with_max_x(row.right() - ROW_GAP - count as f32 * SLOT)
}

/// Ask for row `index` to be highlighted when the pointer moved onto `area`,
/// the line that holds `row`.
pub(super) fn follow_pointer(
    area: &egui::Response,
    row: &egui::Response,
    selected: bool,
    index: usize,
    commands: &mut Vec<AppCommand>,
) {
    if !selected && panel::pointer_moved_onto(area, row) {
        commands.push(AppCommand::Hub(HubAction::Select(index)));
    }
}

/// A two-line row's step from its title line down to its detail line.
const LINE_STEP: f32 = ROW_FONT + ROW_GAP;

/// A two-line row: a one-line row's height plus a [`LINE_STEP`].
const ROW2_H: f32 = ROW_H + LINE_STEP;

/// A two-line row's icon, as tall as its two lines of type.
const ROW_ICON: f32 = 2.0 * ROW_FONT;

/// Air between a row's icon or trailing marks and its text.
pub(super) const TEXT_GAP: f32 = 2.0 * ROW_GAP;

/// A selectable two-line row; the caller paints its content over it.
pub(super) fn two_line_row(ui: &mut egui::Ui, width: f32, selected: bool) -> egui::Response {
    let button = egui::Button::selectable(selected, egui::Atom::grow())
        .corner_radius(theme::corner(ROW_RADIUS));
    ui.add_sized([width, ROW2_H], unframed_unless(button, selected))
}

/// Where a two-line row's parts go: its icon at the leading edge, and beside it
/// the title line over the detail line.
pub(super) struct RowSlots {
    pub icon: egui::Rect,
    pub title: egui::Rect,
    pub detail: egui::Rect,
}

impl RowSlots {
    /// The slots of `row`, with room for an icon when `icon`; with no `detail`
    /// the title line is centred down the row.
    pub(super) fn of(ui: &egui::Ui, row: egui::Rect, icon: bool, detail: bool) -> Self {
        let inner = row.shrink2(egui::vec2(ui.spacing().button_padding.x, 0.0));
        let mid = inner.center().y;
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(inner.left() + ROW_ICON / 2.0, mid),
            egui::Vec2::splat(ROW_ICON),
        );
        let left = match icon {
            true => icon_rect.right() + TEXT_GAP,
            false => inner.left(),
        };
        let line = |y: f32| {
            let half = LINE_STEP / 2.0;
            egui::Rect::from_x_y_ranges(left..=inner.right(), (y - half)..=(y + half))
        };
        let step = if detail { LINE_STEP / 2.0 } else { 0.0 };
        Self {
            icon: icon_rect,
            title: line(mid - step),
            detail: line(mid + step),
        }
    }
}

/// `text` in the row font and `color` on one line, cut to `max_w` with an ellipsis.
pub(super) fn one_line(
    painter: &egui::Painter,
    text: &str,
    color: egui::Color32,
    max_w: f32,
) -> Arc<egui::Galley> {
    let font = egui::FontId::proportional(text_size(ROW_FONT));
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap.max_width = max_w.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    painter.layout_job(job)
}

/// Paint `text` in `color` on one line at `align`'s side of `slot`, centred down
/// it and cut to its width; returns the rect the text took.
pub(super) fn paint_line(
    painter: &egui::Painter,
    slot: egui::Rect,
    text: &str,
    color: egui::Color32,
    align: egui::Align,
) -> egui::Rect {
    let galley = one_line(painter, text, color, slot.width());
    let size = galley.size();
    let x = match align {
        egui::Align::Min => slot.left(),
        egui::Align::Center => slot.center().x - size.x / 2.0,
        egui::Align::Max => slot.right() - size.x,
    };
    let at = egui::pos2(x, slot.center().y - size.y / 2.0);
    painter.galley(at, galley, color);
    egui::Rect::from_min_size(at, size)
}

/// Paint `url` past its scheme, dim in `slot`, cut in the middle to fit.
pub(super) fn paint_url(ui: &egui::Ui, slot: egui::Rect, url: &str, selected: bool) {
    let font = egui::FontId::proportional(text_size(ROW_FONT));
    let url = url_without_scheme(url).trim_end_matches('/');
    let text = elide_middle(ui, url, &font, slot.width());
    let color = theme::ink(selected, palette().dim);
    paint_line(ui.painter(), slot, &text, color, egui::Align::Min);
}

/// Paint `icon` to fill the square `rect`, a picture keeping its shape.
pub(super) fn paint_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    icon: ListIcon,
    selected: bool,
) {
    match icon {
        ListIcon::Image(texture) => {
            let size = texture.size * (rect.size() / texture.size).min_elem();
            let at = egui::Rect::from_center_size(rect.center(), size);
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(texture.id, at, uv, egui::Color32::WHITE);
        }
        ListIcon::Glyph(glyph, color) => {
            let color = theme::ink(selected, color);
            let font = egui::FontId::proportional(text_size(rect.height()));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                glyph,
                font,
                color,
            );
        }
    }
}

/// Rendered width of `text` in `font` (logical px).
fn text_width(ui: &egui::Ui, text: &str, font: &egui::FontId) -> f32 {
    ui.ctx().fonts_mut(|f| {
        f.layout_no_wrap(text.to_owned(), font.clone(), palette().dim)
            .size()
            .x
    })
}

/// Shorten `text` to `budget` px by cutting its middle. egui truncates at the
/// end only, which drops the part of a URL that identifies the page.
fn elide_middle(ui: &egui::Ui, text: &str, font: &egui::FontId, budget: f32) -> String {
    if budget <= 0.0 || text_width(ui, text, font) <= budget {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    // Binary search the number of kept chars: the width is monotonic in it.
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if text_width(ui, &join_around_ellipsis(&chars, mid), font) <= budget {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    join_around_ellipsis(&chars, lo)
}

/// `keep` chars around a central ellipsis: a third leading, the rest trailing.
fn join_around_ellipsis(chars: &[char], keep: usize) -> String {
    let head = keep / 3;
    let tail = keep - head;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(&chars[chars.len() - tail..]);
    out
}

/// The strip beside a pinned row that rows scrolled under it fade out in.
pub(super) const FADE_H: f32 = ROW_GAP * 3.0;

/// Which side of a section's list a row is pinned to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pinned {
    Above,
    Below,
}

/// A section's list; beside a `pinned` row, its rows fade out as they scroll
/// under it. A row pinned below follows the list, which leaves it the room.
pub(super) fn add_list(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    foot: f32,
    pinned: Option<Pinned>,
    add_rows: impl FnOnce(&mut egui::Ui),
) {
    let foot = match pinned {
        Some(Pinned::Below) => foot + ui.spacing().item_spacing.y + ROW_H,
        _ => foot,
    };
    let out = section_scroll(ui, screen, foot).show(ui, |ui| {
        if pinned == Some(Pinned::Above) {
            ui.add_space(FADE_H);
        }
        add_rows(ui);
        if pinned == Some(Pinned::Below) {
            ui.add_space(FADE_H);
        }
    });
    if let Some(side) = pinned {
        paint_fade(ui, out.inner_rect, side);
    }
}

/// What a row that makes an item leads with.
pub(super) const NEW_ICON: &str = bold::PLUS;

/// The row that makes an item, pinned under its list.
pub(super) enum NewRow {
    /// Its verb, on a plate.
    Plate(String),
    /// The field the verb opened: the text so far, what shows while it is
    /// empty, and the keyboard's caret.
    Field {
        text: String,
        hint: String,
        caret: Option<OskCaret>,
    },
}

/// `row` `width` wide under a list [`add_list`] pinned it below, on the
/// selection when `selected`.
pub(super) fn add_new_row(
    ui: &mut egui::Ui,
    width: f32,
    row: NewRow,
    selected: bool,
) -> egui::Response {
    match row {
        NewRow::Plate(label) => {
            let icon = panel::ActionIcon::Glyph(NEW_ICON);
            panel::add_action(ui, width, selected, icon, &label, Tone::Plain)
        }
        NewRow::Field { text, hint, caret } => {
            panel::field_row(ui, width, Some(NEW_ICON), &text, &hint, caret)
        }
    }
}

/// Paints the strip along `view`'s edge on `side`, where rows scrolled under a
/// row pinned there fade out; the rows leave [`FADE_H`] of room after them.
pub(super) fn paint_fade(ui: &egui::Ui, view: egui::Rect, side: Pinned) {
    let top = match side {
        Pinned::Above => view.top(),
        Pinned::Below => view.bottom() - FADE_H,
    };
    let strip = egui::Rect::from_x_y_ranges(view.x_range(), top..=top + FADE_H);
    fade_out(ui.painter(), strip, side);
}

/// Paints `strip` from the panel's fill along its edge toward the `pinned` row
/// to clear along the other.
fn fade_out(painter: &egui::Painter, strip: egui::Rect, pinned: Pinned) {
    let fill = palette().panel;
    let clear = egui::Color32::TRANSPARENT;
    let (top, bottom) = match pinned {
        Pinned::Above => (fill, clear),
        Pinned::Below => (clear, fill),
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(strip.left_top(), top);
    mesh.colored_vertex(strip.right_top(), top);
    mesh.colored_vertex(strip.left_bottom(), bottom);
    mesh.colored_vertex(strip.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(mesh);
}

/// `url` past its scheme.
fn url_without_scheme(url: &str) -> &str {
    url.split_once("://").map_or(url, |(_, rest)| rest)
}

/// A card's or row's icon: the site's picture, or a glyph in its colour.
pub(super) enum ListIcon {
    Image(egui::load::SizedTexture),
    Glyph(&'static str, egui::Color32),
}

/// A page's icon: its site's, or a globe without one; `None` with icons off.
pub(super) fn page_icon(icons: &PageIcons, url: &str) -> Option<ListIcon> {
    if !icons.enabled() {
        return None;
    }
    Some(match icons.icon(url) {
        Some(icon) => ListIcon::Image(egui::load::SizedTexture::from_handle(icon.row)),
        None => ListIcon::Glyph(bold::GLOBE, palette().dim),
    })
}

/// A row's leading site icon, or a globe so titles line up; `None` with icons off.
pub(super) fn site_icon(icons: &PageIcons, url: &str) -> Option<egui::Atom<'static>> {
    if !icons.enabled() {
        return None;
    }
    let side = egui::Vec2::splat(text_size(ROW_FONT));
    Some(match icons.icon(url) {
        Some(icon) => egui::Image::new(icon.row).fit_to_exact_size(side).into(),
        None => egui::RichText::new(bold::GLOBE)
            .size(text_size(ROW_FONT))
            .color(palette().dim)
            .into(),
    })
}
