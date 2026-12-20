//! Rendering of the bookmarks screen of the full-screen list overlay (state
//! lives in [`crate::overlay::hub`]): a section per filter over the bookmarks
//! the filter admits, in the Hub's rows.

use super::favicon::PageIcons;
use super::home::launch_glyph;
use super::hub::RowVerbs;
use super::labels;
use super::list_rows::{
    RowSlots, TEXT_GAP, action_slot, actions_start, add_list, delete_button, follow_pointer,
    one_line, page_icon, paint_icon, paint_line, paint_url, two_line_row,
};
use super::panel::{self, BarItem, BarRoom, ROW_GAP, SIDES, center_selected};
use super::theme::{self, palette};
use crate::app::command::{AppCommand, HubAction};
use crate::data::bookmarks::{Bookmarks, Filter, Launch};
use crate::overlay::hub::Hub;
use egui_phosphor::bold;
use egui_sdl2::egui;

/// The filters offered, as the screen's section bar.
pub(super) fn add_filter_bar(
    ui: &mut egui::Ui,
    room: BarRoom,
    hub: &Hub,
    commands: &mut Vec<AppCommand>,
) {
    let bookmarks = &hub.bookmarks;
    let filters = bookmarks.filters();
    if let Some(at) = filter_bar(ui, room, &filters, bookmarks.filter()) {
        commands.push(AppCommand::Hub(HubAction::FilterBookmarks(
            filters[at].clone(),
        )));
    }
}

/// `filters` as a section bar in `room`, `shown` lit; returns the index of the
/// one clicked.
pub(super) fn filter_bar(
    ui: &mut egui::Ui,
    room: BarRoom,
    filters: &[Filter],
    shown: &Filter,
) -> Option<usize> {
    let labels: Vec<String> = filters.iter().map(Filter::label).collect();
    let items: Vec<BarItem> = (filters.iter().zip(&labels))
        .map(|(filter, label)| BarItem {
            label,
            icon: Some(filter_glyph(filter)),
            mark: None,
        })
        .collect();
    let active = filters
        .iter()
        .position(|filter| filter == shown)
        .expect("the filters offered include the current one");
    panel::section_bar_of(ui, room, &items, active)
}

/// What marks a tag wherever one shows.
pub const TAG_ICON: &str = bold::HASH;

/// A filter's glyph on a section bar.
fn filter_glyph(filter: &Filter) -> &'static str {
    match filter {
        Filter::All => bold::SQUARES_FOUR,
        Filter::Launch(launch) => launch_glyph(*launch).0,
        Filter::Tag(_) => TAG_ICON,
    }
}

/// What A, X and Y do on the highlighted bookmark.
pub(super) fn row_verbs(bookmarks: &Bookmarks) -> RowVerbs {
    let Some(at) = bookmarks.selected_index() else {
        return [None; 3];
    };
    let open = match bookmarks.all()[at].launch {
        Launch::Site => "open",
        Launch::App | Launch::Game => "launch",
    };
    [Some(open), Some("remove"), Some("options")]
}

/// The bookmarks the filter admits, in manual order, highlighted row selected;
/// a named one shows its name and address, an unnamed one its site and path.
pub(super) fn add_bookmarks(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    foot: f32,
    hub: &Hub,
    icons: &PageIcons,
    commands: &mut Vec<AppCommand>,
) {
    let dim = palette().dim;
    let bookmarks = &hub.bookmarks;
    if bookmarks.all().is_empty() {
        ui.label(
            egui::RichText::new("No bookmarks yet. Bookmark a page from Quick Access.").color(dim),
        );
        return;
    }

    // Fixed widths derived from the screen (not `ui.available_width()`, which is
    // unreliable inside a scroll area and made the list jump horizontally).
    let row_w = screen.width() - SIDES;
    add_list(ui, screen, foot, None, |ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        for (row, i) in bookmarks.shown().into_iter().enumerate() {
            let bookmark = &bookmarks.all()[i];
            let selected = row == bookmarks.selected();
            let url = &bookmark.url;
            let resp = two_line_row(ui, row_w, selected);
            let icon = page_icon(icons, url);
            let pad = ui.spacing().button_padding.x;
            let mut text = actions_start(resp.rect, 1);
            // Centred down the row, in line with the actions.
            let tags_right = text.right() - pad;
            let tags_budget = row_w * super::home::TAGS_SHARE;
            let y = resp.rect.center().y;
            let painter = ui.painter();
            let tags_left = super::home::paint_tags(
                painter,
                &bookmark.tags,
                tags_right,
                y,
                tags_budget,
                selected,
            );
            if tags_left < tags_right {
                text.max.x = tags_left - TEXT_GAP + pad;
            }
            let slots = RowSlots::of(ui, text, icon.is_some(), true);
            if let Some(icon) = icon {
                paint_icon(painter, slots.icon, icon, selected);
            }
            let title = slots.title;
            let label = labels::bookmark_label(bookmark);
            let text = theme::ink(selected, palette().text);
            match bookmark.launch {
                // Sites are the default and go unmarked.
                Launch::Site => {
                    paint_line(painter, title, &label, text, egui::Align::Min);
                }
                launch => {
                    let (glyph, color) = super::home::launch_glyph(launch);
                    let color = theme::ink(selected, color);
                    let gap = ui.spacing().icon_spacing;
                    let mark_w = one_line(painter, glyph, color, f32::INFINITY).size().x;
                    let room = title.with_max_x(title.right() - mark_w - gap);
                    let name = paint_line(painter, room, &label, text, egui::Align::Min);
                    let at = title.with_min_x(name.right() + gap);
                    paint_line(painter, at, glyph, color, egui::Align::Min);
                }
            }
            paint_url(ui, slots.detail, url, selected);
            if selected {
                center_selected(&resp);
            }
            if resp.clicked() {
                commands.push(AppCommand::Hub(HubAction::OpenBookmark(i)));
            }
            if resp.secondary_clicked() {
                commands.push(AppCommand::Hub(HubAction::BookmarkOptions(i)));
            }
            if delete_button(ui, action_slot(resp.rect, 0), selected, dim).clicked() {
                commands.push(AppCommand::Hub(HubAction::RemoveAt(i)));
            }
            follow_pointer(&resp, &resp, selected, row, commands);
        }
    });
}
