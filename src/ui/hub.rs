//! Rendering of the full-screen list overlay (state lives in
//! [`crate::overlay::hub`]): the section bar with the close action over the
//! shown screen's list, the Hub's History / Downloads sections, the open tabs
//! by space or the bookmarks by filter ([`super::bookmark_list`]).

use super::clear_row::add_clear;
use super::download_chip::Chip;
use super::favicon::PageIcons;
use super::keys;
use super::labels;
use super::list_rows::{
    ListIcon, Pinned, RowSlots, TEXT_GAP, action_slot, actions_start, add_list, bookmark_button,
    delete_button, follow_pointer, page_icon, paint_icon, paint_line, paint_url, two_line_row,
};
use super::mark::Mark;
use super::panel::{self, ROW_GAP, ROW_H, ROW_RADIUS, SIDES, Tone, center_selected};
use super::space_bar::{NEW_SPACE_ICON, add_space_bar};
use super::tab_thumbs::TabThumbs;
use super::theme::{self, ROW_FONT, palette, text_size};
use super::toolbar::ICON;
use crate::app::command::{AppCommand, HubAction};
use crate::browser::HOME_URL;
use crate::config::{FaceLabels, SpaceStyle, TabLayout};
use crate::data::clock;
use crate::data::downloads::{State, format_progress, format_size};
use crate::data::session::TabInfo;
use crate::overlay::hub::{Hub, Screen, Section};
use crate::overlay::space_bar::SpaceStop;
use egui_phosphor::{bold, fill};
use egui_sdl2::egui;

/// The panel's id, which its footer is kept under too.
const PANEL_ID: &str = "hub";

/// The clear row of History / Downloads, labelled `label`, pinned under the
/// list's `len` entries; muted unless `enabled`.
fn clear_row(
    ui: &mut egui::Ui,
    width: f32,
    hub: &Hub,
    (label, len): (&str, usize),
    enabled: bool,
    commands: &mut Vec<AppCommand>,
) {
    let selected = hub.clear_selected();
    let resp = add_clear(ui, width, label, selected, enabled);
    follow_pointer(&resp, &resp, selected, len, commands);
    if resp.clicked() {
        commands.push(AppCommand::Hub(HubAction::Clear));
    }
}

/// The tabs screen's New tab row, pinned under the tabs at selection `index`:
/// its glyph and label, which names a new space on the `+`.
fn new_tab_row(
    ui: &mut egui::Ui,
    width: f32,
    hub: &Hub,
    index: usize,
    commands: &mut Vec<AppCommand>,
) {
    let selected = hub.tabs.selected() == index;
    let label = match hub.tabs.stop() {
        SpaceStop::Space(_) => NEW_TAB,
        SpaceStop::New => NEW_SPACE,
    };
    let glyph = match hub.tabs.stop() {
        SpaceStop::Space(_) => NEW_TAB_ICON,
        SpaceStop::New => NEW_SPACE_ICON,
    };
    let icon = panel::ActionIcon::Glyph(glyph);
    let resp = panel::add_action(ui, width, selected, icon, label, Tone::Plain);
    follow_pointer(&resp, &resp, selected, index, commands);
    if resp.clicked() {
        commands.push(AppCommand::Hub(HubAction::NewTab));
    }
}

/// A Hub section's icon, the same as the Quick Access row that opens it.
pub(super) fn section_icon(section: Section) -> &'static str {
    match section {
        Section::History => bold::CLOCK_COUNTER_CLOCKWISE,
        Section::Downloads => bold::DOWNLOAD_SIMPLE,
    }
}

/// A section's painted icon: the downloads' ring while it shows; `None` keeps
/// the section's glyph.
pub(super) fn section_mark(downloads: Chip, section: Section) -> Option<Mark> {
    match section {
        Section::Downloads => (downloads != Chip::Hidden).then_some(Mark::Downloads(downloads)),
        Section::History => None,
    }
}

/// What A, X and Y do on the highlighted row; `None` where a button does nothing.
pub(super) type RowVerbs = [Option<&'static str>; 3];

/// The verbs of the highlighted row in the shown list.
fn row_verbs(hub: &Hub, tabs: &[TabInfo]) -> RowVerbs {
    let bookmark = |url: &str| match hub.is_bookmarked(url) {
        true => "unbookmark",
        false => "bookmark",
    };
    match hub.screen() {
        Screen::Bookmarks => return super::bookmark_list::row_verbs(&hub.bookmarks),
        Screen::Tabs => {
            return match hub.selected_tab().and_then(|i| tabs.get(i)) {
                Some(tab) => {
                    let y = hub.can_toggle_bookmark(tab).then(|| bookmark(&tab.url));
                    [Some("switch"), Some("close"), y]
                }
                None if hub.tabs.stop() == SpaceStop::New => [Some("new space"), None, None],
                None => [Some("new tab"), None, None],
            };
        }
        Screen::Hub => {}
    }
    match hub.section() {
        Section::History if hub.clear_selected() => [Some("clear"), None, None],
        Section::History => match hub.selected_url() {
            Some(url) => [Some("open"), Some("remove"), Some(bookmark(&url))],
            None => [None; 3],
        },
        Section::Downloads if hub.clear_selected() => {
            let a = hub.downloads.has_finished().then_some("clear");
            [a, None, None]
        }
        Section::Downloads => match hub.downloads.selected_entry() {
            Some(at) => {
                let a = hub.downloads.saved_path(at).map(|_| "open");
                let x = match hub.downloads.items()[at].is_active() {
                    true => "cancel",
                    false => "remove",
                };
                let y = hub.downloads.failed_url(at).map(|_| "retry");
                [a, Some(x), y]
            }
            None => [None; 3],
        },
    }
}

/// What the Hub draws besides its own state.
pub(super) struct HubView<'a> {
    pub tabs: &'a [TabInfo],
    pub icons: &'a PageIcons,
    pub thumbs: &'a TabThumbs,
    pub tab_layout: TabLayout,
    pub space_style: SpaceStyle,
    /// The downloads in flight or just ended.
    pub downloads: Chip,
    pub face: FaceLabels,
    /// Whether a footer names what the buttons do.
    pub button_hints: bool,
}

/// Draw the shown screen: its section bar over the active section's list, and
/// with `button_hints` a footer naming what the buttons do on the highlighted
/// row. Left/Right switch section, Up/Down move, A open, X delete, B close.
pub(super) fn add_hub(
    ctx: &egui::Context,
    hub: &mut Hub,
    view: &HubView,
    commands: &mut Vec<AppCommand>,
) {
    let HubView {
        tabs,
        icons,
        downloads,
        face,
        button_hints,
        ..
    } = *view;
    let screen = ctx.content_rect();
    let closed = panel::panel(ctx, PANEL_ID, screen, |ui| {
        let room = panel::section_room(screen);
        match hub.screen() {
            Screen::Hub => {
                let clicked = panel::section_bar(
                    ui,
                    room,
                    &Section::ALL,
                    hub.section(),
                    Section::label,
                    section_icon,
                    |section| section_mark(downloads, section),
                );
                if let Some(section) = clicked {
                    commands.push(AppCommand::Hub(HubAction::SetSection(section)));
                }
            }
            Screen::Bookmarks => super::bookmark_list::add_filter_bar(ui, room, hub, commands),
            Screen::Tabs => {
                let (count, shown) = (hub.tabs.count(), hub.tabs.stop());
                if let Some(stop) = add_space_bar(ui, room, count, shown, view.space_style) {
                    commands.push(AppCommand::Hub(HubAction::ShowSpace(stop)));
                }
            }
        }
        panel::divider(ui, ui.available_width());
        let foot = match button_hints {
            true => panel::footer_room(ui, PANEL_ID),
            false => 0.0,
        };

        match (hub.screen(), hub.section(), view.tab_layout) {
            (Screen::Bookmarks, ..) => {
                super::bookmark_list::add_bookmarks(ui, screen, foot, hub, icons, commands)
            }
            (Screen::Tabs, _, TabLayout::List) => {
                hub.tabs.set_cols(1);
                add_tabs_section(ui, screen, foot, hub, tabs, icons, commands);
            }
            (Screen::Tabs, _, TabLayout::Grid) => {
                add_tab_grid(ui, screen, foot, hub, view, commands)
            }
            (Screen::Hub, Section::History, _) => {
                add_history_section(ui, screen, foot, hub, icons, commands)
            }
            (Screen::Hub, Section::Downloads, _) => {
                add_downloads_section(ui, screen, foot, hub, commands)
            }
        }

        if button_hints {
            let (_, sideways) = keys::dpad_caps();
            let [a, x, y] = row_verbs(hub, tabs);
            let caps = [[face.a], [face.x], [face.y]];
            let mut hints: Vec<keys::ButtonHint> = caps
                .iter()
                .zip([a, x, y])
                .filter_map(|(cap, verb)| Some((&cap[..], verb?)))
                .collect();
            // A grid takes Left/Right across its columns.
            let sections: &[&str] = match hub.tab_grid() {
                true => &keys::SHOULDERS,
                false => &[sideways.as_str()],
            };
            let back = [face.b];
            let section = match hub.screen() {
                Screen::Hub => "section",
                Screen::Bookmarks => "filter",
                Screen::Tabs => "space",
            };
            hints.push((sections, section));
            hints.push((&back, "back"));
            panel::footer(ui, screen, PANEL_ID, &hints);
        }
    });
    if closed {
        commands.push(AppCommand::Hub(HubAction::Close));
    }
}

/// The label of the row that opens a new tab.
const NEW_TAB: &str = "New tab";

/// The label of the row that opens a tab in a new space.
const NEW_SPACE: &str = "New space";

/// The icon of what opens a new tab.
pub(super) const NEW_TAB_ICON: &str = bold::PLUS;

/// The shown space's tabs, each with a bookmark toggle and a close button,
/// over the pinned New tab row.
fn add_tabs_section(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    foot: f32,
    hub: &Hub,
    tabs: &[TabInfo],
    icons: &PageIcons,
    commands: &mut Vec<AppCommand>,
) {
    let dim = palette().dim;
    let selected = hub.tabs.selected();
    let shown = hub.tabs.shown_tabs();
    let full_w = screen.width() - SIDES;
    add_list(ui, screen, foot, Some(Pinned::Below), |ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        let rows = shown.iter().filter_map(|&i| Some((i, tabs.get(i)?)));
        for (place, (i, tab)) in rows.enumerate() {
            let sel = selected == place;
            let resp = two_line_row(ui, full_w, sel);
            let icon = tab_icon(icons, tab);
            let home = tab.url == HOME_URL;
            // The active tab's check takes a slot beside the actions, in line with them.
            let text = actions_start(resp.rect, 2 + usize::from(tab.active));
            let slots = RowSlots::of(ui, text, icon.is_some(), !home);
            let painter = ui.painter();
            if let Some(icon) = icon {
                paint_icon(painter, slots.icon, icon, sel);
            }
            paint_line(
                painter,
                slots.title,
                &tab.title,
                theme::ink(sel, palette().text),
                egui::Align::Min,
            );
            if !home {
                paint_url(ui, slots.detail, &tab.url, sel);
            }
            if tab.active {
                let check = theme::icon(bold::CHECK)
                    .size(text_size(ICON))
                    .color(theme::ink(sel, palette().accent));
                ui.put(
                    action_slot(resp.rect, 2),
                    egui::Label::new(check).selectable(false),
                );
            }
            if sel {
                center_selected(&resp);
            }
            if resp.clicked() {
                commands.push(AppCommand::Hub(HubAction::OpenTab(i)));
            }
            // Close sits at the far right, so the toggle's slot stays when it can't act.
            let marked = hub.is_bookmarked(&tab.url);
            let bookmark_slot = action_slot(resp.rect, 1);
            if !hub.can_toggle_bookmark(tab) {
                if marked {
                    let glyph = theme::icon_fill(fill::BOOKMARK_SIMPLE)
                        .size(text_size(ICON))
                        .color(theme::ink(sel, palette().accent));
                    ui.put(bookmark_slot, egui::Label::new(glyph).selectable(false));
                }
            } else if bookmark_button(ui, bookmark_slot, marked, sel, dim).clicked() {
                commands.push(AppCommand::Hub(HubAction::ToggleBookmark(tab.url.clone())));
            }
            if delete_button(ui, action_slot(resp.rect, 0), sel, dim).clicked() {
                commands.push(AppCommand::Hub(HubAction::CloseTab(i)));
            }
            follow_pointer(&resp, &resp, sel, place, commands);
        }
    });
    new_tab_row(ui, full_w, hub, shown.len(), commands);
}

/// Narrowest a tab card gets before the grid drops a column.
const CARD_MIN_W: f32 = 180.0;
/// Space between cards, across and down.
const CARD_GAP: f32 = 12.0;
/// The close button in a card's header.
const CARD_CLOSE: f32 = 24.0;
/// The glyph a card without a picture shows, for Home.
const CARD_GLYPH: f32 = 40.0;
/// A card's corner, shared by its header's top and its picture's bottom.
const CARD_CORNER: u8 = ROW_RADIUS as u8;
/// A card header's corners, over its picture.
const HEAD_CORNERS: egui::CornerRadius = egui::CornerRadius {
    nw: CARD_CORNER,
    ne: CARD_CORNER,
    sw: 0,
    se: 0,
};
/// A card picture's corners, under its header.
const PICTURE_CORNERS: egui::CornerRadius = egui::CornerRadius {
    nw: 0,
    ne: 0,
    sw: CARD_CORNER,
    se: CARD_CORNER,
};

/// The shown space's tabs as a grid of cards over the New tab row (selection
/// index after the cards), each with a picture of its page and a close button.
fn add_tab_grid(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    foot: f32,
    hub: &mut Hub,
    view: &HubView,
    commands: &mut Vec<AppCommand>,
) {
    let full_w = screen.width() - SIDES;
    let cols = ((full_w + CARD_GAP) / (CARD_MIN_W + CARD_GAP))
        .floor()
        .max(1.0) as usize;
    hub.tabs.set_cols(cols);
    let card_w = (full_w - (cols - 1) as f32 * CARD_GAP) / cols as f32;
    // The pictures' shape, else the screen's, which the page's is near.
    let aspect = view
        .tabs
        .iter()
        .find_map(|tab| tab.thumbnail.as_ref())
        .map_or(screen.height() / screen.width(), |thumb| {
            thumb.height as f32 / thumb.width as f32
        });
    let size = egui::vec2(card_w, ROW_H + (card_w * aspect).round());
    let selected = hub.tabs.selected();
    let shown: Vec<(usize, &TabInfo)> = (hub.tabs.shown_tabs().into_iter())
        .filter_map(|i| Some((i, view.tabs.get(i)?)))
        .collect();
    add_list(ui, screen, foot, Some(Pinned::Below), |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(CARD_GAP, CARD_GAP);
        for (row, cards) in shown.chunks(cols).enumerate() {
            ui.horizontal(|ui| {
                for (col, &tab) in cards.iter().enumerate() {
                    let place = row * cols + col;
                    let card = Card {
                        tab,
                        place,
                        selected: place == selected,
                    };
                    add_tab_card(ui, size, card, view, commands);
                }
            });
        }
    });
    new_tab_row(ui, full_w, hub, shown.len(), commands);
}

/// A tab's card in the grid.
struct Card<'a> {
    /// The tab, by its index among all.
    tab: (usize, &'a TabInfo),
    /// Its place among the shown space's tabs, where the highlight counts it.
    place: usize,
    selected: bool,
}

/// One card of the tab grid: a header with its tab's icon, title and close
/// button over its picture.
fn add_tab_card(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    card: Card,
    view: &HubView,
    commands: &mut Vec<AppCommand>,
) {
    let Card {
        tab: (i, tab),
        place,
        selected,
    } = card;
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let (head, picture) = rect.split_top_bottom_at_y(rect.top() + ROW_H);
    let head_fill = match selected {
        true => ui.visuals().selection.bg_fill,
        false => palette().surface,
    };
    ui.painter()
        .rect_filled(head, theme::corner(HEAD_CORNERS), head_fill);
    // Centred in the header, as far from its right edge as from its top.
    let inset = (ROW_H - CARD_CLOSE) / 2.0;
    let close = egui::Rect::from_min_size(
        head.right_top() + egui::vec2(-inset - CARD_CLOSE, inset),
        egui::Vec2::splat(CARD_CLOSE),
    );
    paint_tab_picture(ui, picture, tab, view, selected);
    let icon = tab_icon(view.icons, tab);
    let title = head.with_max_x(close.left());
    paint_card_title(ui.painter(), title, icon, &tab.title, tab.active, selected);
    let stroke = card_stroke(selected);
    ui.painter().hline(rect.x_range(), head.bottom(), stroke);
    ui.painter().rect_stroke(
        rect,
        theme::corner(ROW_RADIUS),
        stroke,
        egui::StrokeKind::Inside,
    );
    if selected {
        center_selected(&resp);
    }
    follow_pointer(&resp, &resp, selected, place, commands);
    if resp.clicked() {
        commands.push(AppCommand::Hub(HubAction::OpenTab(i)));
    }
    let id = egui::Id::new(("tab_card_close", i));
    if close_cross(ui, close, id, selected).clicked() {
        commands.push(AppCommand::Hub(HubAction::CloseTab(i)));
    }
}

/// A card's outline and its header's underline, heavier and in the accent
/// on the selected card.
fn card_stroke(selected: bool) -> egui::Stroke {
    match selected {
        true => egui::Stroke::new(2.0, palette().accent),
        false => egui::Stroke::new(1.0, palette().border),
    }
}

/// A card header's close button: a cross on a disc shown under the pointer.
/// Stroked: an icon glyph sits on its font's line, off the button's centre.
fn close_cross(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    selected: bool,
) -> egui::Response {
    let resp = ui.interact(rect, id, egui::Sense::click());
    let color = if selected {
        theme::ink(true, palette().accent)
    } else {
        palette().text
    };
    let painter = ui.painter();
    let center = rect.center();
    if resp.hovered() {
        let fill = palette().panel;
        theme::disc(
            painter,
            center,
            rect.width() / 2.0,
            fill,
            egui::Stroke::NONE,
        );
    }
    let arm = rect.width() * CROSS_ARM;
    let stroke = egui::Stroke::new(CROSS_STROKE, color);
    for dir in [egui::vec2(arm, arm), egui::vec2(arm, -arm)] {
        painter.line_segment([center - dir, center + dir], stroke);
    }
    resp
}

/// Half a close cross's diagonal, as a share of its disc's width.
const CROSS_ARM: f32 = 0.18;
/// A close cross's line width.
const CROSS_STROKE: f32 = 2.0;

/// Paint `tab`'s picture into a card's lower `rect`: its kept frame, else a
/// stand-in for Home or its site.
fn paint_tab_picture(
    ui: &egui::Ui,
    rect: egui::Rect,
    tab: &TabInfo,
    view: &HubView,
    selected: bool,
) {
    let texture = tab
        .thumbnail
        .as_ref()
        .and_then(|thumb| view.thumbs.texture(thumb));
    match texture {
        Some(texture) => {
            egui::Image::new(texture)
                .uv(cover_uv(texture.size_vec2(), rect.size()))
                .corner_radius(theme::corner(PICTURE_CORNERS))
                .paint_at(ui, rect);
        }
        None if tab.url == HOME_URL => paint_card_glyph(ui.painter(), rect, bold::BROWSER),
        None => {
            let label = labels::brand_label(&tab.url);
            let icon = view.icons.icon(&tab.url);
            let painter = ui.painter();
            super::home::paint_site_card(
                painter,
                rect,
                theme::corner(PICTURE_CORNERS),
                &label,
                icon,
                selected,
            );
        }
    }
}

/// The part of a `texture`-sized picture that fills a `frame`-shaped box:
/// whole across or down, cut evenly at the sides or from the bottom.
fn cover_uv(texture: egui::Vec2, frame: egui::Vec2) -> egui::Rect {
    let scale = (frame.x / texture.x).max(frame.y / texture.y);
    let seen = frame / scale / texture;
    egui::Rect::from_min_size(egui::pos2((1.0 - seen.x) / 2.0, 0.0), seen)
}

/// A card's lower `rect` with no picture: `glyph` centred on the surface.
fn paint_card_glyph(painter: &egui::Painter, rect: egui::Rect, glyph: &str) {
    painter.rect_filled(rect, theme::corner(PICTURE_CORNERS), palette().surface);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(text_size(CARD_GLYPH)),
        palette().dim,
    );
}

/// A card's title row: `icon`, `title` cut to the row, and a check when the
/// tab is the `shown` one.
fn paint_card_title(
    painter: &egui::Painter,
    rect: egui::Rect,
    icon: Option<ListIcon>,
    title: &str,
    shown: bool,
    selected: bool,
) {
    let mut left = rect.left() + ROW_GAP;
    if let Some(icon) = icon {
        let side = egui::Vec2::splat(ROW_FONT);
        let at =
            egui::Rect::from_center_size(egui::pos2(left + ROW_FONT / 2.0, rect.center().y), side);
        paint_icon(painter, at, icon, selected);
        left = at.right() + TEXT_GAP;
    }
    let mut line = rect.with_min_x(left).with_max_x(rect.right() - ROW_GAP);
    if shown {
        let check = paint_line(
            painter,
            line,
            bold::CHECK,
            theme::ink(selected, palette().accent),
            egui::Align::Max,
        );
        line.max.x = check.left() - TEXT_GAP;
    }
    let color = theme::ink(selected, palette().text);
    paint_line(painter, line, title, color, egui::Align::Min);
}

/// `tab`'s icon on its card, as on its row: the site's, a globe without one,
/// the tab glyph for Home; `None` with icons off.
fn tab_icon(icons: &PageIcons, tab: &TabInfo) -> Option<ListIcon> {
    match tab.url == HOME_URL {
        true => icons
            .enabled()
            .then(|| ListIcon::Glyph(bold::BROWSER, palette().text)),
        false => page_icon(icons, &tab.url),
    }
}

/// Downloads section: most-recent first, each row showing the file name and a
/// status (progress, size + date, or the error). Delete cancels or removes the
/// entry (the file on disk is kept); a finished row opens the file.
fn add_downloads_section(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    foot: f32,
    hub: &Hub,
    commands: &mut Vec<AppCommand>,
) {
    let dim = palette().dim;
    let downloads = &hub.downloads;
    if downloads.items().is_empty() {
        ui.label(egui::RichText::new("No downloads yet.").color(dim));
        return;
    }

    let row_w = screen.width() - SIDES;
    let today = clock::local_day(clock::now_unix());
    add_list(ui, screen, foot, Some(Pinned::Below), |ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        let mut last_day = None;
        for (i, item) in downloads.items().iter().enumerate() {
            // A download in flight runs today; its time is set once it ends.
            let day = match (&item.state, item.time) {
                (State::Active, _) => Some(today),
                (_, 0) => None,
                (_, time) => Some(clock::local_day(time)),
            };
            if i == 0 || day != last_day {
                panel::head(ui, &labels::day_label(day, today));
            }
            last_day = day;
            let selected = downloads.selected() == i;
            let (name_color, status, status_color) = match &item.state {
                State::Active => (
                    palette().text,
                    format_progress(item.received, item.total),
                    dim,
                ),
                State::Done => {
                    let time = labels::time_label(item.time);
                    let status = format!("{} · {time}", format_size(item.received));
                    (palette().text, status, dim)
                }
                State::Failed(error) => (dim, error.clone(), palette().warn),
            };
            let resp = two_line_row(ui, row_w, selected);
            if item.is_active() {
                paint_progress(ui.painter(), resp.rect, item.received, item.total, selected);
            }
            let slots = RowSlots::of(ui, actions_start(resp.rect, 1), true, true);
            let painter = ui.painter();
            let glyph = ListIcon::Glyph(file_glyph(&item.filename), dim);
            paint_icon(painter, slots.icon, glyph, selected);
            paint_line(
                painter,
                slots.title,
                &item.filename,
                theme::ink(selected, name_color),
                egui::Align::Min,
            );
            paint_line(
                painter,
                slots.detail,
                &status,
                theme::ink(selected, status_color),
                egui::Align::Min,
            );
            if selected {
                center_selected(&resp);
            }
            if resp.clicked() && downloads.saved_path(i).is_some() {
                commands.push(AppCommand::Hub(HubAction::OpenDownload(i)));
            }
            if delete_button(ui, action_slot(resp.rect, 0), selected, dim).clicked() {
                commands.push(AppCommand::Hub(HubAction::RemoveAt(i)));
            }
            follow_pointer(&resp, &resp, selected, i, commands);
        }
    });
    let row = ("Clear finished", downloads.items().len());
    clear_row(ui, row_w, hub, row, downloads.has_finished(), commands);
}

/// A download row's bar along its foot: how much of `total` has arrived;
/// none while the size is unknown.
fn paint_progress(
    painter: &egui::Painter,
    row: egui::Rect,
    received: u64,
    total: u64,
    selected: bool,
) {
    if total == 0 {
        return;
    }
    let track = egui::Rect::from_min_max(
        egui::pos2(row.left() + ROW_RADIUS, row.bottom() - PROGRESS_H),
        egui::pos2(row.right() - ROW_RADIUS, row.bottom()),
    );
    let radius = theme::corner(PROGRESS_H / 2.0);
    painter.rect_filled(track, radius, palette().hairline);
    let share = received.min(total) as f32 / total as f32;
    let done = egui::Rect::from_min_size(track.min, egui::vec2(track.width() * share, PROGRESS_H));
    painter.rect_filled(done, radius, theme::ink(selected, palette().accent));
}

/// A download's progress bar height.
const PROGRESS_H: f32 = 2.0;

/// A file's icon by the kind its name's extension says it is.
fn file_glyph(filename: &str) -> &'static str {
    let extension = filename
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" => bold::FILE_ZIP,
        "pdf" => bold::FILE_PDF,
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" => bold::FILE_VIDEO,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => bold::FILE_IMAGE,
        "mp3" | "ogg" | "opus" | "flac" | "wav" | "m4a" => bold::FILE_AUDIO,
        "txt" | "md" | "log" | "json" | "toml" | "ini" | "cfg" => bold::FILE_TEXT,
        "apk" => bold::ANDROID_LOGO,
        _ => bold::FILE,
    }
}

/// History section: visited URLs (most-recent first) with their visit date,
/// over the pinned "Clear all" row.
fn add_history_section(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    foot: f32,
    hub: &Hub,
    icons: &PageIcons,
    commands: &mut Vec<AppCommand>,
) {
    let dim = palette().dim;
    let hist = hub.history();
    if hist.entries().is_empty() {
        ui.label(egui::RichText::new("No history yet.").color(dim));
        return;
    }

    let row_w = screen.width() - SIDES;
    let today = clock::local_day(clock::now_unix());
    add_list(ui, screen, foot, Some(Pinned::Below), |ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        let mut last_day = None;
        for (i, entry) in hist.entries().iter().enumerate() {
            let day = (entry.time != 0).then(|| clock::local_day(entry.time));
            if i == 0 || day != last_day {
                panel::head(ui, &labels::day_label(day, today));
            }
            last_day = day;
            let selected = hist.selected() == i;
            let resp = two_line_row(ui, row_w, selected);
            let icon = page_icon(icons, &entry.url);
            let text = actions_start(resp.rect, 2);
            let slots = RowSlots::of(ui, text, icon.is_some(), true);
            let painter = ui.painter();
            if let Some(icon) = icon {
                paint_icon(painter, slots.icon, icon, selected);
            }
            let brand;
            let title = match entry.title.is_empty() {
                true => {
                    brand = labels::brand_label(&entry.url);
                    &brand
                }
                false => &entry.title,
            };
            paint_line(
                painter,
                slots.title,
                title,
                theme::ink(selected, palette().text),
                egui::Align::Min,
            );
            let time = labels::time_label(entry.time);
            let time_color = theme::ink(selected, dim);
            let time = paint_line(painter, slots.detail, &time, time_color, egui::Align::Max);
            paint_url(
                ui,
                slots.detail.with_max_x(time.left() - TEXT_GAP),
                &entry.url,
                selected,
            );
            if selected {
                center_selected(&resp);
            }
            if resp.clicked() {
                commands.push(AppCommand::Hub(HubAction::OpenUrl(entry.url.clone())));
            }
            // Trailing actions: the bookmark toggle (same as Y), then delete.
            let marked = hub.is_bookmarked(&entry.url);
            if bookmark_button(ui, action_slot(resp.rect, 1), marked, selected, dim).clicked() {
                commands.push(AppCommand::Hub(HubAction::ToggleBookmark(
                    entry.url.clone(),
                )));
            }
            if delete_button(ui, action_slot(resp.rect, 0), selected, dim).clicked() {
                commands.push(AppCommand::Hub(HubAction::RemoveAt(i)));
            }
            follow_pointer(&resp, &resp, selected, i, commands);
        }
    });
    let row = ("Clear all", hist.entries().len());
    clear_row(ui, row_w, hub, row, true, commands);
}
