//! Rendering of the drawers; their state lives in [`crate::overlay::drawer`].
//! Nothing dims the page beside a drawer, so it shows what a row just changed.

use crate::app::command::{AppCommand, DrawerAction};
use crate::browser::HOME_URL;
use crate::config::{FaceLabels, SpaceStyle};
use crate::data::session::TabInfo;
use crate::event::bindings::Action;
use crate::overlay::drawer::{
    AccessSection, Drawer, DrawerSection, Drawers, Entry, OptionsRow, Row,
};
use crate::overlay::hub::Section;
use crate::overlay::settings::Settings;
use crate::ui::OskCaret;
use crate::ui::TAG_ICON;
use crate::ui::favicon::PageIcons;
use crate::ui::hub;
use crate::ui::keys::{self, BUTTON_HINT_FONT};
use crate::ui::list_rows::{self, FADE_H, Pinned};
use crate::ui::mark::Mark;
use crate::ui::panel::{
    self, ACTION_GAP, ActionIcon, BarItem, DIVIDER_H, EPSILON, Lead, ROW_GAP, ROW_H, ROW_RADIUS,
    RowIcon, Tone, Trail, center_selected,
};
use crate::ui::space_bar::{NEW_SPACE_ICON, add_space_bar};
use crate::ui::theme::{self, ROW_FONT, palette, text_size};
use egui_phosphor::{bold, fill};
use egui_sdl2::egui;

/// The drawer's width, where the screen has room for it; a narrower screen gets
/// [`MAX_SHARE`] of its width.
const STRIP_W: f32 = 280.0;

/// The most of the screen's width the drawer may cover.
const MAX_SHARE: f32 = 0.5;

/// The room a tab row keeps for its close action: a square as tall as the row.
const CLOSE_ROOM: f32 = ROW_H;

/// Sets the drawer off a page as dark as its fill.
const STRIP_SHADOW: egui::Shadow = egui::Shadow {
    offset: [0, 0],
    blur: 24,
    spread: 0,
    color: egui::Color32::from_black_alpha(160),
};

/// What the drawer draws besides its own state.
pub(in crate::ui) struct DrawerView<'a> {
    pub tabs: &'a [TabInfo],
    pub icons: &'a PageIcons,
    pub face: FaceLabels,
    /// Whether a footer names what the buttons do.
    pub button_hints: bool,
    pub space_style: SpaceStyle,
    /// The keyboard's selection in the row it types into, while it does.
    pub caret: Option<OskCaret>,
    /// The top of the keyboard's keys while it types into a row, which the
    /// drawer's rows end above.
    pub keys_top: Option<f32>,
    /// The page's on-screen rect, where a tap beside the drawer closes it.
    pub page: egui::Rect,
}

/// The drawer's own layer.
pub(in crate::ui) fn layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drawer"))
}

pub(in crate::ui) fn add_drawer(
    ctx: &egui::Context,
    panel: &Drawers,
    view: &DrawerView,
    commands: &mut Vec<AppCommand>,
) {
    let DrawerView {
        face, button_hints, ..
    } = *view;
    // The keys name what the buttons do while they type.
    let button_hints = button_hints && view.keys_top.is_none();
    let screen = ctx.content_rect();
    let toward_page: i8 = match panel.drawer() {
        Drawer::QuickAccess => -1,
        Drawer::QuickTabs => 1,
    };
    // A shadow rather than a line: the edges on the screen's border cast it off
    // screen, so only the one facing the page shows.
    let shadow = match theme::style().shadows {
        theme::Shadows::Hard => egui::Shadow {
            offset: [toward_page * theme::HARD_SHADOW.offset[0], 0],
            ..theme::HARD_SHADOW
        },
        theme::Shadows::Soft => STRIP_SHADOW,
    };
    let frame = theme::card_frame()
        .fill(drawer_fill())
        .stroke(egui::Stroke::NONE)
        .shadow(shadow)
        .corner_radius(0.0);
    let range = panel.list();
    let list = &panel.rows()[range.clone()];
    let margin = frame.inner_margin.sum();
    let outer = STRIP_W.min(screen.width() * MAX_SHARE);
    let width = outer - margin.x;
    // Each on the side of the button that opens it.
    let left = match panel.drawer() {
        Drawer::QuickAccess => screen.right() - outer,
        Drawer::QuickTabs => screen.left(),
    };
    add_backdrop(ctx, view.page, commands);
    let layer = layer();
    let footer_id = egui::Id::unique("drawer_footer_h");
    egui::Area::new(layer.id)
        .order(layer.order)
        .fixed_pos(egui::pos2(left, screen.top()))
        // A fit shift would feed back into the list's height bound below.
        .constrain(false)
        .show(ctx, |ui| {
            let drawer = frame.show(ui, |ui| {
                ui.set_width(width);
                ui.set_min_height(screen.height() - margin.y);
                ui.spacing_mut().item_spacing.y = ROW_GAP;
                if panel.shows_bar() {
                    let room = panel::BarRoom::Spread(egui::Rangef::new(left, left + outer));
                    add_section_bar(ui, room, panel, view.space_style, commands);
                    panel::divider(ui, width);
                }
                let list_top = ui.cursor().top();
                let bottom = screen.bottom() - frame.inner_margin.bottom as f32;
                let bottom = view.keys_top.map_or(bottom, |top| top.min(bottom));
                let room = (bottom - list_top).max(0.0);
                let column = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, room));
                ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                    // A bar that shows unhovered: a pad has no pointer to wake it.
                    ui.spacing_mut().scroll = egui::style::ScrollStyle {
                        foreground_color: true,
                        ..egui::style::ScrollStyle::thin()
                    };
                    let (crown, head) = (panel.crown(), panel.head());
                    let (tail, foot) = (panel.tail(), panel.foot());
                    // The crown's rows share one line, a row gap's air under it as under the head.
                    let crown_h = match panel.rows().get(crown.start).filter(|_| !crown.is_empty())
                    {
                        None => 0.0,
                        Some(row) => runs_h(std::slice::from_ref(row)) + 2.0 * ROW_GAP,
                    };
                    // The foot's rows share one line, with an action gap over it.
                    let foot_h = match panel.rows().get(foot.start).filter(|_| !foot.is_empty()) {
                        None => 0.0,
                        Some(row) => ACTION_GAP + runs_h(std::slice::from_ref(row)),
                    };
                    // A row gap's air parts the head from the list under it.
                    let head_h = match head.is_empty() {
                        true => 0.0,
                        false => runs_h(&panel.rows()[head.clone()]) + 2.0 * ROW_GAP,
                    };
                    // The tail's rows share one line, under the list's fade.
                    let tail_h = match panel.rows().get(tail.start).filter(|_| !tail.is_empty()) {
                        None => 0.0,
                        Some(row) => runs_h(std::slice::from_ref(row)) + ROW_GAP,
                    };
                    let list_h = crown_h + head_h + runs_h(list) + tail_h + foot_h;
                    // Last frame's height: the footer is laid out after the list.
                    let footer_h = match button_hints {
                        true => ui
                            .ctx()
                            .data(|d| d.get_temp(footer_id))
                            .unwrap_or_else(|| footer_guess(ui)),
                        false => 0.0,
                    };
                    // The footer's room under the list, the row gap above it included.
                    let below = if footer_h > 0.0 {
                        ROW_GAP + footer_h
                    } else {
                        0.0
                    };
                    // Beside a scroll bar every row gives it room, so the rows keep one edge.
                    let row_w = match list_h + below > room {
                        true => width - ui.spacing().scroll.allocated_width(),
                        false => width,
                    };
                    if !crown.is_empty() {
                        add_crown(ui, row_w, crown, panel, view, commands);
                        ui.add_space(ROW_GAP);
                    }
                    if !head.is_empty() {
                        add_rows(ui, row_w, head, panel, view, commands);
                        ui.add_space(ROW_GAP);
                    }
                    let scroll_h = room - (ui.cursor().top() - list_top) - below - tail_h - foot_h;
                    // The area auto-sizes, so the list scrolls only under a set bound.
                    let scroll = egui::ScrollArea::vertical()
                        .auto_shrink([false; 2])
                        .max_height(scroll_h.max(0.0))
                        .show(ui, |ui| {
                            add_rows(ui, row_w, range.clone(), panel, view, commands);
                            if !tail.is_empty() {
                                ui.add_space(FADE_H);
                            }
                        });
                    if !tail.is_empty() {
                        list_rows::paint_fade(ui, scroll.inner_rect, Pinned::Below);
                        add_action_line(ui, row_w, tail, panel, view, commands, true);
                    }
                    if !foot.is_empty() {
                        ui.add_space(ACTION_GAP - ROW_GAP);
                    }
                    add_action_line(ui, row_w, foot, panel, view, commands, false);
                    if button_hints {
                        let h = add_footer(ui, width, panel, face);
                        if (h - footer_h).abs() > EPSILON {
                            ui.ctx().data_mut(|d| d.insert_temp(footer_id, h));
                            ui.ctx().request_repaint();
                        }
                    }
                });
            });
            theme::frame_box(ui.painter(), drawer.response.rect);
        });
}

/// The rows in `range`, each parted from the one above but the first.
fn add_rows(
    ui: &mut egui::Ui,
    width: f32,
    range: std::ops::Range<usize>,
    panel: &Drawers,
    view: &DrawerView,
    commands: &mut Vec<AppCommand>,
) {
    let first = range.start;
    let rows = panel.rows().iter().enumerate();
    for (index, row) in rows.take(range.end).skip(first) {
        if row.rule_above && index > first {
            panel::divider(ui, width);
        }
        let entry = row.entry;
        let selected = index == panel.selected();
        if let Some((text, hint)) = panel.typed(index) {
            let resp = panel::field_row(ui, width, Some(glyph(entry)), text, hint, view.caret);
            // The list shrinks over the keys after the row is first shown.
            if panel.scrolls(index) && !ui.clip_rect().contains_rect(resp.rect) {
                resp.scroll_to_me(None);
            }
            continue;
        }
        let icon = row_icon(entry, panel, view);
        let flag = panel.flag(index);
        let value = panel.value(index);
        let pending = panel.pending(index);
        let trail = match flag {
            // A tag counts the bookmarks carrying it beside its switch.
            Some(_) if matches!(entry, Entry::Tag(_)) => Trail {
                value,
                after: None,
                room: panel::switch_width(ui) + ROW_GAP,
            },
            Some(_) => Trail::default(),
            None => Trail {
                value,
                after: match entry {
                    // The caret says the row opens a screen rather than acting.
                    _ if entry.opens() => Some(bold::CARET_RIGHT),
                    Entry::Tab(index) if panel.held().is_some_and(|held| held.tab == index) => {
                        Some(bold::HAND_GRABBING)
                    }
                    _ => pending.then_some(panel::PENDING_ICON),
                },
                room: match entry {
                    Entry::Tab(_) => CLOSE_ROOM,
                    _ => 0.0,
                },
            },
        };
        let tone = match panel.muted(index) {
            true => Tone::Muted,
            false => tone(entry),
        };
        let address = (entry == Entry::Run(Action::Address))
            .then(|| super::toolbar::display_address(panel.label(index)));
        let (label, rest) = match &address {
            Some((host, rest)) => (host.as_str(), rest.as_str()),
            None => (panel.label(index), ""),
        };
        let lead = Lead {
            icon,
            label,
            rest,
            dot: panel.own(index),
        };
        // The address reads as a field: boxed at rest, lit as any row and ringed when focused.
        let field = (address.is_some() && !selected).then(|| ui.painter().add(egui::Shape::Noop));
        let (resp, step) = match selected && panel.stepper(index) {
            true => panel::stepper_row(ui, width, selected, lead, value, tone),
            false => (
                panel::marked_row(ui, width, selected, lead, trail, tone),
                None,
            ),
        };
        if let Some(field) = field {
            ui.painter().set(field, panel::field_box(resp.rect, false));
        }
        if address.is_some() && selected {
            ui.painter().add(panel::field_ring(resp.rect));
        }
        if matches!(entry, Entry::Tab(tab) if panel.space_tab() == Some(tab)) {
            panel::paint_shown_bar(ui, resp.rect);
        }
        if let Some(on) = flag {
            panel::paint_switch(ui, resp.rect, on, selected);
            if pending {
                panel::paint_pending_switch(ui, resp.rect, selected);
            }
        }
        // A head row is in view already, outside the list that would scroll to it.
        if selected && panel.scrolls(index) {
            center_selected(&resp);
        }
        let closed = matches!(entry, Entry::Tab(_)) && add_close(ui, resp.rect, selected).clicked();
        if closed {
            commands.push(AppCommand::Drawer(DrawerAction::RemoveAt(index)));
        } else if let Some(dx) = step {
            commands.push(AppCommand::Drawer(DrawerAction::Adjust(dx)));
        } else if resp.clicked() {
            commands.push(AppCommand::Drawer(DrawerAction::Click(index)));
        }
    }
}

/// The drawer's section bar: Quick Access's sections, or Quick Tabs' spaces.
fn add_section_bar(
    ui: &mut egui::Ui,
    room: panel::BarRoom,
    panel: &Drawers,
    style: SpaceStyle,
    commands: &mut Vec<AppCommand>,
) {
    let clicked = match panel.drawer() {
        Drawer::QuickAccess => add_access_bar(ui, room, panel),
        Drawer::QuickTabs => add_spaces(ui, room, panel, style),
    };
    if let Some(section) = clicked {
        commands.push(AppCommand::Drawer(DrawerAction::Section(section)));
    }
}

/// Quick Access's sections by icon and label; returns the one clicked.
fn add_access_bar(
    ui: &mut egui::Ui,
    room: panel::BarRoom,
    panel: &Drawers,
) -> Option<DrawerSection> {
    let access = |section| match section {
        DrawerSection::Access(section) => Some(section),
        DrawerSection::Space(_) => None,
    };
    let sections: Vec<AccessSection> = panel.bar().filter_map(access).collect();
    let items: Vec<BarItem> = sections
        .iter()
        .map(|&section| BarItem {
            label: section.label(),
            icon: Some(section_glyph(section)),
            mark: None,
        })
        .collect();
    let shown = panel.section();
    let active = sections.iter().position(|&section| Some(section) == shown);
    let at = panel::section_bar_of(ui, room, &items, active.unwrap_or(0))?;
    Some(DrawerSection::Access(sections[at]))
}

/// Quick Tabs' spaces on the space bar, marked in `style`; returns the one clicked.
fn add_spaces(
    ui: &mut egui::Ui,
    room: panel::BarRoom,
    panel: &Drawers,
    style: SpaceStyle,
) -> Option<DrawerSection> {
    let spaces = panel
        .bar()
        .filter(|section| matches!(section, DrawerSection::Space(_)));
    let shown = match panel.shown_section() {
        Some(DrawerSection::Space(number)) => number,
        _ => 0,
    };
    let clicked = add_space_bar(ui, room, spaces.count(), shown, style)?;
    Some(DrawerSection::Space(clicked))
}

/// The rows in `range` side by side on one line, each an action: `labelled`
/// with its name beside its glyph, else its glyph alone, named on hover.
fn add_action_line(
    ui: &mut egui::Ui,
    width: f32,
    range: std::ops::Range<usize>,
    panel: &Drawers,
    view: &DrawerView,
    commands: &mut Vec<AppCommand>,
    labelled: bool,
) {
    let first = range.start;
    panel::action_bar(ui, width, range.len(), |ui, i, share| {
        add_line_action(ui, share, first + i, panel, view, commands, labelled);
    });
}

/// The row at `index` as an action `width` wide on a line of them: `labelled`
/// with its name beside its glyph, else its glyph alone, named on hover.
fn add_line_action(
    ui: &mut egui::Ui,
    width: f32,
    index: usize,
    panel: &Drawers,
    view: &DrawerView,
    commands: &mut Vec<AppCommand>,
    labelled: bool,
) {
    let entry = panel.rows()[index].entry;
    let selected = index == panel.selected();
    let icon = match entry {
        Entry::AllTabs => ActionIcon::Mark(Mark::Tabs(view.tabs.len())),
        _ => ActionIcon::Glyph(glyph(entry)),
    };
    let tone = match panel.muted(index) {
        true => Tone::Muted,
        false => tone(entry),
    };
    let label = match labelled {
        true => panel.label(index),
        false => "",
    };
    let resp = panel::add_action(ui, width, selected, icon, label, tone);
    let resp = match labelled {
        true => resp,
        false => resp.on_hover_text(panel.label(index)),
    };
    if resp.clicked() {
        commands.push(AppCommand::Drawer(DrawerAction::Click(index)));
    }
}

/// A crown button's width where the line has room: wider than tall, a thumb's
/// target on a line of glyphs.
const CROWN_BUTTON_W: f32 = 1.5 * ROW_H;

/// Whether `left` and `right` share one plate on the crown.
fn paired(left: Entry, right: Entry) -> bool {
    matches!((left, right), (Entry::Back, Entry::Forward))
}

/// The rows in `range` as glyph buttons, each named on hover, in groups spread
/// to the line's ends: a pair shares one plate, the others have one each.
fn add_crown(
    ui: &mut egui::Ui,
    width: f32,
    range: std::ops::Range<usize>,
    panel: &Drawers,
    view: &DrawerView,
    commands: &mut Vec<AppCommand>,
) {
    let count = range.len();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for index in range {
        let entry = panel.rows()[index].entry;
        match groups.last_mut() {
            Some(group) if paired(panel.rows()[group[group.len() - 1]].entry, entry) => {
                group.push(index)
            }
            _ => groups.push(vec![index]),
        }
    }
    let gaps = count.saturating_sub(1) as f32 * ROW_GAP;
    let button_w = CROWN_BUTTON_W.min((width - gaps) / count.max(1) as f32);
    let group_w = |len: usize| len as f32 * button_w + len.saturating_sub(1) as f32 * ROW_GAP;
    let filled: f32 = groups.iter().map(|group| group_w(group.len())).sum();
    let spread = (width - filled) / groups.len().saturating_sub(1).max(1) as f32;
    let radius = theme::corner(ROW_RADIUS);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (at, group) in groups.iter().enumerate() {
            if at > 0 {
                ui.add_space(spread.max(ROW_GAP));
            }
            let plate = ui.painter().add(egui::Shape::Noop);
            let top_left = ui.cursor().min;
            let mut lit = None;
            for (i, &index) in group.iter().enumerate() {
                if i > 0 {
                    ui.add_space(ROW_GAP);
                }
                if index == panel.selected() {
                    let at = egui::pos2(ui.cursor().left(), top_left.y);
                    lit = Some(egui::Rect::from_min_size(at, egui::vec2(button_w, ROW_H)));
                }
                add_line_action(ui, button_w, index, panel, view, commands, false);
            }
            let rect = egui::Rect::from_min_size(top_left, egui::vec2(group_w(group.len()), ROW_H));
            let mut shapes = vec![egui::Shape::rect_filled(rect, radius, palette().button)];
            // The selection shows over the drawer's own fill, as on every other button.
            shapes.extend(lit.map(|lit| egui::Shape::rect_filled(lit, radius, drawer_fill())));
            ui.painter().set(plate, egui::Shape::Vec(shapes));
        }
    });
}

/// The drawer's fill, as translucent as the style sets it.
fn drawer_fill() -> egui::Color32 {
    palette()
        .panel
        .gamma_multiply(theme::style().drawer_opacity)
}

/// A tab row's close action in the room the row keeps at its trailing end: a
/// bare cross, accent on the selected row, framed under the pointer.
fn add_close(ui: &mut egui::Ui, row: egui::Rect, selected: bool) -> egui::Response {
    let end = row.right() - ui.spacing().button_padding.x;
    let slot = egui::Rect::from_center_size(
        egui::pos2(end - CLOSE_ROOM / 2.0, row.center().y),
        egui::vec2(CLOSE_ROOM, ROW_H),
    );
    let color = match selected {
        true => theme::ink(true, palette().accent),
        false => palette().dim,
    };
    let cross = egui::RichText::new(bold::X)
        .size(text_size(ROW_FONT))
        .color(color);
    let button = egui::Button::new(cross)
        .corner_radius(theme::corner(ROW_RADIUS))
        .frame_when_inactive(false);
    ui.put(slot, button)
}

/// The glyph of the button that opens `drawer`.
pub(super) fn drawer_icon(drawer: Drawer) -> &'static str {
    match drawer {
        Drawer::QuickTabs => bold::SIDEBAR_SIMPLE,
        Drawer::QuickAccess => theme::brand_icons::SUNSET,
    }
}

/// What leads `entry`'s row.
fn row_icon<'a>(entry: Entry, panel: &Drawers, view: &DrawerView<'a>) -> RowIcon<'a> {
    let DrawerView { tabs, icons, .. } = *view;
    // Home is no site: its tab keeps the tab glyph.
    let site = |at: usize| {
        tabs.get(at)
            .filter(|tab| tab.url != HOME_URL)
            .and_then(|tab| list_rows::site_icon(icons, &tab.url))
            .map(RowIcon::Image)
    };
    let icon = match entry {
        Entry::Tab(at) => site(at),
        // The address row stands for the shown space's tab, so it wears its icon.
        Entry::Run(Action::Address) => panel.address_tab().and_then(site),
        Entry::Run(Action::Bookmark) if panel.saved => Some(RowIcon::Fill(fill::BOOKMARK_SIMPLE)),
        _ => None,
    };
    icon.unwrap_or(RowIcon::Glyph(glyph(entry)))
}

/// How `entry`'s label or icon is coloured.
fn tone(entry: Entry) -> Tone {
    match entry.destructive() {
        true => Tone::Danger,
        false => Tone::Plain,
    }
}

/// The footer's height before it is first measured: one line of hints under
/// its rule.
fn footer_guess(ui: &egui::Ui) -> f32 {
    let line =
        ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(text_size(BUTTON_HINT_FONT))));
    DIVIDER_H + ROW_GAP + line
}

/// A rule, then what A does on the focused row, Left/Right where they step a
/// value, X where it holds a site's own, Y on a tab, what steps the sections or
/// spaces, and B; with a tab held, how it moves. Returns the height it took.
fn add_footer(ui: &mut egui::Ui, width: f32, panel: &Drawers, face: FaceLabels) -> f32 {
    let (upright, sideways) = keys::dpad_caps();
    let (a, b, x, y) = ([face.a], [face.b], [face.x], [face.y]);
    let (upright, sideways) = ([upright.as_str()], [sideways.as_str()]);
    let steps = panel.stepper(panel.selected());
    let mut hints: Vec<keys::ButtonHint> = Vec::new();
    if !panel.muted(panel.selected()) {
        hints.push((&a, panel.press().verb()));
    }
    if panel.held().is_some() {
        hints.push((&upright, "move"));
        hints.push((&sideways, "space"));
        hints.push((&b, "put back"));
        return footer_hints(ui, width, &hints);
    }
    if steps {
        hints.push((&sideways, "change"));
    }
    if let Some(verb) = panel.x_verb() {
        hints.push((&x, verb));
    }
    if let Some(verb) = panel.y_verb() {
        hints.push((&y, verb));
    }
    match panel.shown_section() {
        Some(DrawerSection::Access(_)) => hints.push((&keys::SHOULDERS, "section")),
        // Left/Right cross the crown's, the tail's or the foot's line instead.
        Some(DrawerSection::Space(_)) if panel.shows_bar() => {
            let caps: &[&str] = match panel.on_shared_line() {
                true => &keys::SHOULDERS,
                false => &sideways,
            };
            hints.push((caps, "space"))
        }
        Some(DrawerSection::Space(_)) | None => {}
    }
    hints.push((&b, "back"));
    footer_hints(ui, width, &hints)
}

/// A rule over `hints`; returns the height they took.
fn footer_hints(ui: &mut egui::Ui, width: f32, hints: &[keys::ButtonHint]) -> f32 {
    ui.scope(|ui| {
        panel::divider(ui, width);
        keys::centered_button_hints(ui, hints, width);
    })
    .response
    .rect
    .height()
}

/// An unpainted layer over `page`, under the drawer: a tap on it closes the
/// drawer and never reaches the page.
fn add_backdrop(ctx: &egui::Context, page: egui::Rect, commands: &mut Vec<AppCommand>) {
    egui::Area::new(egui::Id::unique("drawer_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(page.min)
        .constrain(false)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(page.size(), egui::Sense::click());
            if resp.clicked() {
                commands.push(AppCommand::Drawer(DrawerAction::Close));
            }
        });
}

/// The height `rows` take stacked, the rules between them included.
fn runs_h(rows: &[Row]) -> f32 {
    let n = rows.len() as f32;
    let rules = rows.iter().filter(|row| row.rule_above).count() as f32;
    n * ROW_H + (n - 1.0).max(0.0) * ROW_GAP + rules * (DIVIDER_H + ROW_GAP)
}

/// What a row with no icon of its own shows; the tests keep every row off it.
const NO_ICON: &str = bold::DOT;

/// A Quick Access section's icon.
fn section_glyph(section: AccessSection) -> &'static str {
    match section {
        AccessSection::Tab => bold::BROWSER,
        AccessSection::Page => bold::SLIDERS_HORIZONTAL,
        AccessSection::Game => bold::GAME_CONTROLLER,
        AccessSection::Bookmark => bold::SQUARE_LOGO,
        AccessSection::Home => bold::HOUSE,
    }
}

/// A row's icon. A quick row goes by its settings row's label, since the
/// drawers share that row rather than a copy of it.
fn glyph(entry: Entry) -> &'static str {
    match entry {
        Entry::Enter => bold::GAME_CONTROLLER,
        Entry::Back => bold::ARROW_LEFT,
        Entry::Forward => bold::ARROW_RIGHT,
        Entry::Reload => bold::ARROW_CLOCKWISE,
        Entry::Exit => bold::SIGN_OUT,
        Entry::Leave => bold::X,
        Entry::ResetSite => bold::ARROW_COUNTER_CLOCKWISE,
        Entry::InputMap => bold::JOYSTICK,
        Entry::Osk => bold::KEYBOARD,
        Entry::Settings => bold::GEAR,
        Entry::Quit => bold::POWER,
        Entry::Run(Action::Reader) => bold::BOOK_OPEN,
        Entry::Run(Action::Bookmark) => bold::BOOKMARK_SIMPLE,
        Entry::Run(Action::Home) => bold::HOUSE,
        Entry::Run(Action::Address) => bold::MAGNIFYING_GLASS,
        Entry::Run(_) => NO_ICON,
        Entry::Activity => hub::section_icon(Section::History),
        Entry::Options(OptionsRow::LaunchAs) => bold::APP_WINDOW,
        Entry::Options(OptionsRow::Reader) => bold::BOOK_OPEN,
        Entry::Options(OptionsRow::Rename) => bold::PENCIL_SIMPLE,
        Entry::Options(OptionsRow::Tags) | Entry::Tag(_) => TAG_ICON,
        Entry::NewTag => bold::PLUS,
        Entry::Options(OptionsRow::MoveLeft) => bold::ARROW_LEFT,
        Entry::Options(OptionsRow::MoveRight) => bold::ARROW_RIGHT,
        Entry::Options(OptionsRow::Remove) => bold::TRASH,
        Entry::Tab(_) => bold::BROWSER,
        Entry::NewTab => hub::NEW_TAB_ICON,
        Entry::NewSpace => NEW_SPACE_ICON,
        Entry::AllTabs => bold::BROWSERS,
        Entry::Quick(field) => match Settings::fields()[field].quick_label() {
            "Scaling" => bold::FRAME_CORNERS,
            "Shader" => bold::TELEVISION_SIMPLE,
            "Shader resolution" => bold::ROWS,
            "Cursor" => bold::CURSOR,
            "Page theme" => bold::CIRCLE_HALF,
            "Zoom" => bold::MAGNIFYING_GLASS_PLUS,
            "Font size" => bold::TEXT_AA,
            "Ad blocker" => bold::SHIELD_CHECK,
            "User agent" => bold::DEVICES,
            "JS preset" => bold::LIGHTNING,
            "Sort" => bold::SORT_ASCENDING,
            "Layout" => bold::SQUARES_FOUR,
            "Size" => bold::MAGNIFYING_GLASS_PLUS,
            _ => NO_ICON,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::TabMode;
    use crate::config::AppConfig;
    use crate::overlay::drawer::{HomeTile, Opening, Over, SiteHead};

    /// A row added to either drawer, or a newly flagged quick row, must pick
    /// an icon of its own.
    #[test]
    fn every_row_has_an_icon() {
        let mut panel = Drawers::new();
        let overs = [
            Over::Tab(TabMode::Page),
            Over::Tab(TabMode::Reader),
            Over::Tab(TabMode::Game),
            Over::Home,
        ];
        for drawer in [Drawer::QuickAccess, Drawer::QuickTabs] {
            for over in overs {
                let global = AppConfig::default();
                let site = SiteHead {
                    id: "a",
                    name: "A",
                    global: &global,
                    overrides: 1,
                };
                panel.open(
                    &Opening {
                        site: Some(site),
                        launched: true,
                        ..Opening::bare(drawer, over)
                    },
                    &AppConfig::default(),
                );
                for row in panel.rows() {
                    assert_ne!(glyph(row.entry), NO_ICON, "{row:?}");
                }
            }
        }
        let tile = HomeTile {
            id: "a".into(),
            manual: true,
            game: false,
            tags: vec!["rpg".into()],
        };
        panel.open_home(Some(tile), None, &AppConfig::default());
        for row in panel.rows() {
            assert_ne!(glyph(row.entry), NO_ICON, "{row:?}");
        }
    }
}
