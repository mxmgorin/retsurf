//! Rendering of the edge strips (state lives in [`crate::overlay::quick_access`]):
//! Quick Access at the right edge and Menu at the left, each full height
//! with no backdrop dim, so the page or game beside it shows what a quick row
//! just changed. Up/Down move, A / Left/Right act on the focused row, B or a tap
//! beside the strip closes. Quick Access's header names what the rows act on;
//! with button hints on, a footer names what the buttons do on the focused row,
//! and on Menu's rail the focused icon. The brand
//! horizon sits at the strip's bottom wherever the rows leave it room. A rail
//! stands at the list's side facing the page, down to the strip's foot, and the
//! horizon ends against it: Menu's holds its places, its last run at the foot;
//! Quick Access's its sections, the shown one's name heading the list.

use crate::browser::HOME_URL;
use crate::command::{AppCommand, QuickAccessAction};
use crate::config::FaceLabels;
use crate::data::session::TabInfo;
use crate::event::bindings::Action;
use crate::overlay::quick_access::{
    AccessSection, Break, Entry, OptionsRow, QuickAccess, Row, Strip,
};
use crate::overlay::settings::Settings;
use crate::ui::brand;
use crate::ui::download_chip::Chip;
use crate::ui::favicon::PageIcons;
use crate::ui::hub;
use crate::ui::keys::{self, BUTTON_HINT_FONT};
use crate::ui::panel::{
    self, center_selected, Lead, RowIcon, Tone, Trail, DIVIDER_H, EPSILON, HEAD_FONT, HEAD_LEAD,
    ROW_GAP, ROW_H, ROW_RADIUS,
};
use crate::ui::theme::{self, palette, ROW_FONT};
use egui_phosphor::{bold, fill};
use egui_sdl2::egui;

/// The strip's width without a rail, where the screen has room for it; a
/// narrower screen gets [`MAX_SHARE`] of its width.
const STRIP_W: f32 = 280.0;

/// The most of the screen's width the strip may cover.
const MAX_SHARE: f32 = 0.5;

/// The room a tab row keeps for its close action: a square as tall as the row.
const CLOSE_ROOM: f32 = ROW_H;

/// A rail button: a square as tall as a row.
const RAIL_BUTTON: egui::Vec2 = egui::vec2(ROW_H, ROW_H);

/// Opacity of the strip's fill: enough to read rows over any page.
const STRIP_OPACITY: f32 = 0.92;

/// Sets the strip off a page as dark as its fill.
const STRIP_SHADOW: egui::Shadow = egui::Shadow {
    offset: [0, 0],
    blur: 24,
    spread: 0,
    color: egui::Color32::from_black_alpha(160),
};

/// The brand horizon's sun: a third set, and pulled toward the panel so it
/// reads as a mark rather than a picture.
const SUN: brand::Horizon = brand::Horizon {
    radius: 18.0,
    sink: 0.3,
    dim: 0.3,
};
/// The sun's center as a fraction of the strip's width from its left edge.
const SUN_AT: f32 = 0.2;
/// Clearance between the last row and the top of the sun's halo.
const HORIZON_GAP: f32 = ROW_GAP * 3.0;

/// What the strip draws besides its own state.
pub(in crate::ui) struct QuickAccessView<'a> {
    pub tabs: &'a [TabInfo],
    /// The downloads in flight or just ended.
    pub downloads: Chip,
    pub icons: &'a PageIcons,
    pub face: FaceLabels,
    /// Whether a footer names what the buttons do.
    pub button_hints: bool,
}

pub(in crate::ui) fn add_quick_access(
    ctx: &egui::Context,
    panel: &QuickAccess,
    view: &QuickAccessView,
    commands: &mut Vec<AppCommand>,
) {
    let QuickAccessView {
        tabs,
        icons,
        face,
        button_hints,
        ..
    } = *view;
    let screen = ctx.content_rect();
    // A shadow rather than a line: the edges on the screen's border cast it off
    // screen, so only the one facing the page shows.
    let mut frame = theme::card_frame()
        .fill(theme::palette().panel_fill.gamma_multiply(STRIP_OPACITY))
        .stroke(egui::Stroke::NONE)
        .shadow(STRIP_SHADOW)
        .corner_radius(0.0);
    let list_wanted = STRIP_W - frame.inner_margin.sum().x;
    let range = panel.list();
    let list = &panel.rows()[range.clone()];
    let section = panel.section();
    let railed = panel.rail_start() < panel.rows().len() || section.is_some();
    // The rail and the divider's gutter beside the list.
    let rail_w = match railed {
        true => RAIL_BUTTON.x + DIVIDER_H,
        false => 0.0,
    };
    if railed {
        // The rail keeps the same air from the strip's edge as from its divider.
        match panel.strip() {
            Strip::QuickAccess => frame.inner_margin.left = ROW_GAP as i8,
            Strip::Menu => frame.inner_margin.right = ROW_GAP as i8,
        }
    }
    let margin = frame.inner_margin.sum();
    let outer = (margin.x + list_wanted + rail_w).min(screen.width() * MAX_SHARE);
    let width = outer - margin.x;
    let list_w = width - rail_w;
    // Each on the side of the button that opens it.
    let left = match panel.strip() {
        Strip::QuickAccess => screen.right() - outer,
        Strip::Menu => screen.left(),
    };
    add_backdrop(ctx, screen, commands);
    let footer_id = egui::Id::new("quick_access_footer_h");
    egui::Area::new(egui::Id::new("quick_access"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(left, screen.top()))
        // A fit shift would feed back into the list's height bound below.
        .constrain(false)
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(width);
                ui.set_min_height(screen.height() - margin.y);
                let top = ui.cursor().min;
                let height = screen.bottom() - frame.inner_margin.bottom as f32 - top.y;
                // The rail faces the page: the list's right on Menu, its left
                // on Quick Access.
                let (rail_x, gutter_x, list_x) = match panel.strip() {
                    Strip::QuickAccess => (top.x, top.x + RAIL_BUTTON.x, top.x + rail_w),
                    Strip::Menu => (top.x + list_w + DIVIDER_H, top.x + list_w, top.x),
                };
                let column = egui::Rect::from_min_size(
                    egui::pos2(list_x, top.y),
                    egui::vec2(list_w, height),
                );
                // The waves end against the rail's divider.
                let (edge_left, edge_right) = (
                    column.left() - frame.inner_margin.left as f32,
                    column.right() + frame.inner_margin.right as f32,
                );
                let waves = match (railed, panel.strip()) {
                    (false, _) => egui::Rangef::new(edge_left, edge_right),
                    (true, Strip::QuickAccess) => egui::Rangef::new(gutter_x + ROW_GAP, edge_right),
                    (true, Strip::Menu) => egui::Rangef::new(edge_left, gutter_x + ROW_GAP),
                };
                ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                    // Menu goes without: the room is its rows'.
                    if panel.strip() == Strip::QuickAccess {
                        // Over a page Quick Access heads with its site's icon.
                        let site = tabs
                            .iter()
                            .find(|tab| tab.active && tab.url != HOME_URL)
                            .and_then(|tab| icons.icon(&tab.url));
                        add_header(ui, site.map(|icon| icon.row), panel.title());
                    }
                    ui.spacing_mut().item_spacing.y = ROW_GAP;
                    if let Some(section) = section {
                        panel::head(ui, section.label());
                    }
                    let list_top = ui.cursor().top();
                    let room = column.bottom() - list_top;
                    // A bar that shows unhovered: a pad has no pointer to wake it.
                    ui.spacing_mut().scroll = egui::style::ScrollStyle {
                        foreground_color: true,
                        ..egui::style::ScrollStyle::thin()
                    };
                    let list_h = runs_h(ui, list);
                    // Last frame's height: the footer is laid out after the list.
                    let footer_h = match button_hints {
                        true => ui
                            .ctx()
                            .data(|d| d.get_temp(footer_id))
                            .unwrap_or_else(|| footer_guess(ui)),
                        false => 0.0,
                    };
                    // What goes under the list, each part a row gap below the last.
                    let under = |h: f32| if h > 0.0 { ROW_GAP + h } else { 0.0 };
                    let horizon_h = HORIZON_GAP + SUN.height();
                    let horizon = list_h + under(footer_h) + under(horizon_h) <= room;
                    let below = under(footer_h) + if horizon { under(horizon_h) } else { 0.0 };
                    // Beside a scroll bar every row gives it room, so the rows keep one edge.
                    let row_w = match list_h + below > room {
                        true => list_w - ui.spacing().scroll.allocated_width(),
                        false => list_w,
                    };
                    let pinned = range.start..range.start + panel.pinned();
                    add_rows(ui, row_w, pinned.clone(), panel, view, commands);
                    let parted = list.get(pinned.len()).filter(|_| !pinned.is_empty());
                    if let Some(above) = parted.and_then(|row| row.above.as_ref()) {
                        add_break(ui, row_w, above);
                    }
                    let scroll_h = room - (ui.cursor().top() - list_top) - below;
                    // The area auto-sizes, so the list scrolls only under a set bound.
                    egui::ScrollArea::vertical()
                        .auto_shrink([false; 2])
                        .max_height(scroll_h.max(0.0))
                        .show(ui, |ui| {
                            add_rows(ui, row_w, pinned.end..range.end, panel, view, commands)
                        });
                    if button_hints {
                        let h = add_footer(ui, list_w, panel, face);
                        if (h - footer_h).abs() > EPSILON {
                            ui.ctx().data_mut(|d| d.insert_temp(footer_id, h));
                            ui.ctx().request_repaint();
                        }
                    }
                    if horizon {
                        add_horizon(ui, list_w, waves, frame.inner_margin.bottom as f32);
                    }
                });
                if railed {
                    panel::upright_divider(ui, egui::pos2(gutter_x, top.y), height);
                    let rail_rect = egui::Rect::from_min_size(
                        egui::pos2(rail_x, top.y),
                        egui::vec2(RAIL_BUTTON.x, height),
                    );
                    let layout = egui::Layout::top_down(egui::Align::Center);
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(rail_rect).layout(layout),
                        |ui| match section {
                            Some(shown) => add_section_rail(ui, panel, shown, commands),
                            None => add_rail(ui, panel, view, commands),
                        },
                    );
                }
            });
        });
}

/// The rows in `range`, each parted from the one above but the first.
fn add_rows(
    ui: &mut egui::Ui,
    width: f32,
    range: std::ops::Range<usize>,
    panel: &QuickAccess,
    view: &QuickAccessView,
    commands: &mut Vec<AppCommand>,
) {
    let first = range.start;
    let rows = panel.rows().iter().enumerate();
    for (index, row) in rows.take(range.end).skip(first) {
        if let Some(above) = row.above.as_ref().filter(|_| index > first) {
            add_break(ui, width, above);
        }
        let entry = row.entry;
        let selected = index == panel.selected();
        let icon = row_icon(entry, panel, view);
        let flag = panel.flag(index);
        let value = panel.value(index);
        let trail = match flag {
            Some(_) => Trail::default(),
            None => Trail {
                value,
                after: match entry {
                    // The caret says the row opens a screen rather than acting.
                    _ if entry.opens() => Some(bold::CARET_RIGHT),
                    Entry::Tab(index) if panel.shown_tab() == Some(index) => Some(bold::CHECK),
                    _ => None,
                },
                room: match entry {
                    Entry::Tab(_) => CLOSE_ROOM,
                    _ => 0.0,
                },
            },
        };
        let tone = tone(entry);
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
        let (resp, step) = match selected && panel.stepper(index) {
            true => panel::stepper_row(ui, width, selected, lead, value, tone),
            false => (
                panel::marked_row(ui, width, selected, lead, trail, tone),
                None,
            ),
        };
        if let Some(on) = flag {
            panel::paint_switch(ui, resp.rect, on);
        }
        // A pinned row is in view already, outside the list that would scroll to it.
        if selected && index >= panel.pinned() {
            center_selected(&resp);
        }
        let closed = matches!(entry, Entry::Tab(_)) && add_close(ui, resp.rect, selected).clicked();
        if closed {
            commands.push(AppCommand::QuickAccess(QuickAccessAction::RemoveAt(index)));
        } else if let Some(dx) = step {
            commands.push(AppCommand::QuickAccess(QuickAccessAction::Adjust(dx)));
        } else if resp.clicked() {
            commands.push(AppCommand::QuickAccess(QuickAccessAction::Click(index)));
        }
    }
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
        true => palette().accent,
        false => palette().dim,
    };
    let cross = egui::RichText::new(bold::X).size(ROW_FONT).color(color);
    let button = egui::Button::new(cross)
        .corner_radius(ROW_RADIUS)
        .frame_when_inactive(false);
    ui.put(slot, button)
}

/// What parts a row from the one above it.
fn add_break(ui: &mut egui::Ui, width: f32, above: &Break) {
    match above {
        Break::Rule => panel::divider(ui, width),
        Break::Head(head) => panel::head(ui, head),
    }
}

/// The rail's buttons top down, its last run kept at its foot; a rule parts the
/// runs above that.
fn add_rail(
    ui: &mut egui::Ui,
    panel: &QuickAccess,
    view: &QuickAccessView,
    commands: &mut Vec<AppCommand>,
) {
    let rows = panel.rows();
    let start = panel.rail_start();
    let foot = (start..rows.len())
        .rev()
        .find(|&at| rows[at].above.is_some())
        .unwrap_or(start);
    ui.spacing_mut().item_spacing.y = ROW_GAP;
    for (at, row) in rows.iter().enumerate().take(foot).skip(start) {
        if row.above.is_some() {
            panel::divider(ui, RAIL_BUTTON.x);
        }
        add_rail_button(ui, at, panel, view, commands);
    }
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
        for at in (foot..rows.len()).rev() {
            add_rail_button(ui, at, panel, view, commands);
        }
    });
}

/// Quick Access's sections as rail buttons top down, the `shown` one selected,
/// each named on hover.
fn add_section_rail(
    ui: &mut egui::Ui,
    panel: &QuickAccess,
    shown: AccessSection,
    commands: &mut Vec<AppCommand>,
) {
    ui.spacing_mut().item_spacing.y = ROW_GAP;
    for section in panel.sections() {
        let icon = RowIcon::Glyph(section_glyph(section));
        let selected = section == shown;
        let resp = panel::icon_button(ui, RAIL_BUTTON, selected, icon, Tone::Plain, None)
            .on_hover_text(section.label());
        if resp.clicked() {
            commands.push(AppCommand::QuickAccess(QuickAccessAction::Section(section)));
        }
    }
}

/// Row `at` as a rail button, named on hover; pressed once on its way to a
/// second press, it fills with the warning colour.
fn add_rail_button(
    ui: &mut egui::Ui,
    at: usize,
    panel: &QuickAccess,
    view: &QuickAccessView,
    commands: &mut Vec<AppCommand>,
) {
    let entry = panel.rows()[at].entry;
    let icon = row_icon(entry, panel, view);
    let selected = at == panel.selected();
    let (tone, fill) = match panel.armed_at(at) {
        true => (Tone::Plain, Some(palette().warn)),
        false => (tone(entry), None),
    };
    let resp = panel::icon_button(ui, RAIL_BUTTON, selected, icon, tone, fill)
        .on_hover_text(panel.label(at));
    if resp.clicked() {
        commands.push(AppCommand::QuickAccess(QuickAccessAction::Click(at)));
    }
}

/// The glyph of the button that opens `strip`.
pub(super) fn strip_icon(strip: Strip) -> &'static str {
    match strip {
        Strip::Menu => bold::SIDEBAR_SIMPLE,
        Strip::QuickAccess => bold::DOTS_THREE,
    }
}

/// What leads `entry`'s row or fills its rail button.
fn row_icon<'a>(entry: Entry, panel: &QuickAccess, view: &QuickAccessView<'a>) -> RowIcon<'a> {
    let QuickAccessView {
        tabs,
        downloads,
        icons,
        ..
    } = *view;
    // Home is no site: its tab keeps the tab glyph.
    let site = |at: usize| {
        tabs.get(at)
            .filter(|tab| tab.url != HOME_URL)
            .and_then(|tab| hub::site_icon(icons, &tab.url))
            .map(RowIcon::Image)
    };
    let icon = match entry {
        Entry::Tab(at) => site(at),
        // The address row stands for the shown tab, so it wears that tab's icon.
        Entry::Run(Action::Address) => panel.shown_tab().and_then(site),
        Entry::Run(Action::Bookmark) if panel.saved => Some(RowIcon::Fill(fill::BOOKMARK_SIMPLE)),
        Entry::List(section) => hub::section_mark(downloads, section).map(RowIcon::Mark),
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
    let line = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(BUTTON_HINT_FONT)));
    DIVIDER_H + ROW_GAP + line
}

/// A rule, then what A does on the focused row, Left/Right where they step a
/// value, X where it holds a site's own, L1/R1 where there are sections, and B;
/// returns the height it took.
fn add_footer(ui: &mut egui::Ui, width: f32, panel: &QuickAccess, face: FaceLabels) -> f32 {
    let (_, sideways) = keys::dpad_caps();
    let (a, b, x, sideways) = ([face.a], [face.b], [face.x], [sideways.as_str()]);
    let steps = panel.stepper(panel.selected());
    let mut hints: Vec<keys::ButtonHint> = vec![(&a, panel.press_hint())];
    if steps {
        hints.push((&sideways, "change"));
    }
    if let Some(verb) = panel.x_verb() {
        hints.push((&x, verb));
    }
    if panel.section().is_some() {
        hints.push((&keys::SHOULDERS, "section"));
    }
    hints.push((&b, "back"));
    ui.scope(|ui| {
        panel::divider(ui, width);
        keys::centered_button_hints(ui, &hints, width);
    })
    .response
    .rect
    .height()
}

/// The app icon's sun setting on its waves. The waves span `waves` and run
/// `foot` past the row to the strip's foot, so they read as a horizon.
fn add_horizon(ui: &mut egui::Ui, width: f32, waves: egui::Rangef, foot: f32) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, HORIZON_GAP + SUN.height()),
        egui::Sense::hover(),
    );
    let x_range = waves;
    let bottom = rect.bottom() + foot;
    let clip = egui::Rect::from_x_y_ranges(x_range, rect.top()..=bottom);
    brand::paint_horizon(
        &ui.painter_at(clip),
        x_range,
        rect.bottom() - SUN.depth(),
        bottom,
        rect.left() + rect.width() * SUN_AT,
        &SUN,
    );
}

/// An unpainted layer under the strip: a tap beside it closes the strip and
/// never reaches the page.
fn add_backdrop(ctx: &egui::Context, screen: egui::Rect, commands: &mut Vec<AppCommand>) {
    egui::Area::new(egui::Id::new("quick_access_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(screen.size(), egui::Sense::click());
            if resp.clicked() {
                commands.push(AppCommand::QuickAccess(QuickAccessAction::Close));
            }
        });
}

/// The strip's header: what its rows act on, after `icon` and cut to the
/// strip.
fn add_header(ui: &mut egui::Ui, icon: Option<&egui::TextureHandle>, title: &str) {
    let text = egui::RichText::new(title)
        .color(palette().accent)
        .size(ROW_FONT)
        .strong();
    ui.horizontal(|ui| {
        if let Some(icon) = icon {
            let side = egui::vec2(ROW_FONT, ROW_FONT);
            ui.add(egui::Image::new(icon).fit_to_exact_size(side));
        }
        ui.add(egui::Label::new(text).truncate());
    });
    ui.add_space(ROW_GAP * 2.0);
}

/// The height `rows` take stacked, the breaks between them included.
fn runs_h(ui: &egui::Ui, rows: &[Row]) -> f32 {
    let n = rows.len() as f32;
    n * ROW_H + (n - 1.0).max(0.0) * ROW_GAP + breaks_h(ui, rows)
}

/// The height the breaks add to `rows`, each with its gaps.
fn breaks_h(ui: &egui::Ui, rows: &[Row]) -> f32 {
    let text_h = ui.fonts_mut(|fonts| fonts.row_height(&HEAD_FONT));
    rows.iter()
        .filter_map(|row| row.above.as_ref())
        .map(|part| match part {
            Break::Rule => DIVIDER_H,
            Break::Head(_) => HEAD_LEAD + text_h,
        } + ROW_GAP)
        .sum()
}

/// What a row with no icon of its own shows; the tests keep every row off it.
const NO_ICON: &str = bold::DOT;

/// A Quick Access section's rail icon.
fn section_glyph(section: AccessSection) -> &'static str {
    match section {
        AccessSection::Page => bold::COMPASS,
        AccessSection::PageSettings => bold::SLIDERS_HORIZONTAL,
        AccessSection::GameMode => bold::GAME_CONTROLLER,
    }
}

/// A row's icon. A quick row goes by its settings row's label, since the
/// strips share that row rather than a copy of it.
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
        Entry::List(section) => hub::section_icon(section),
        Entry::Options(OptionsRow::LaunchAs) => bold::APP_WINDOW,
        Entry::Options(OptionsRow::Reader) => bold::BOOK_OPEN,
        Entry::Options(OptionsRow::Rename) => bold::PENCIL_SIMPLE,
        Entry::Options(OptionsRow::Tags) => bold::TAG,
        Entry::Options(OptionsRow::MoveLeft) => bold::ARROW_LEFT,
        Entry::Options(OptionsRow::MoveRight) => bold::ARROW_RIGHT,
        Entry::Options(OptionsRow::Remove) => bold::TRASH,
        Entry::Tab(_) => bold::BROWSER,
        Entry::NewTab => hub::NEW_TAB_ICON,
        Entry::Quick(field) => match Settings::fields()[field].quick_label() {
            "Scaling" => bold::FRAME_CORNERS,
            "Shader" => bold::TELEVISION_SIMPLE,
            "Shader resolution" => bold::ROWS,
            "Cursor" => bold::CURSOR,
            "Theme" => bold::CIRCLE_HALF,
            "Zoom" => bold::MAGNIFYING_GLASS_PLUS,
            "Font size" => bold::TEXT_AA,
            "Ad blocker" => bold::SHIELD_CHECK,
            "User agent" => bold::DEVICES,
            "JS engine" => bold::LIGHTNING,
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
    use crate::overlay::quick_access::{HomeTile, Opening, Over, SiteHead};

    /// A row added to either strip, or a newly flagged quick row, must pick
    /// an icon of its own.
    #[test]
    fn every_row_has_an_icon() {
        let mut panel = QuickAccess::new();
        let overs = [
            Over::Tab(TabMode::Page),
            Over::Tab(TabMode::Reader),
            Over::Tab(TabMode::Game),
            Over::Home,
        ];
        for strip in [Strip::QuickAccess, Strip::Menu] {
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
                        ..Opening::bare(strip, over)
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
            site: "a.example".into(),
            manual: true,
            game: false,
        };
        panel.open_home(Some(tile), None, &AppConfig::default());
        for row in panel.rows() {
            assert_ne!(glyph(row.entry), NO_ICON, "{row:?}");
        }
    }
}
