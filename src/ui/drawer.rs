//! Rendering of the drawers; their state lives in [`crate::overlay::drawer`].
//! Nothing dims the page beside a drawer, so it shows what a row just changed.

use crate::browser::HOME_URL;
use crate::command::{AppCommand, DrawerAction};
use crate::config::FaceLabels;
use crate::data::session::TabInfo;
use crate::event::bindings::Action;
use crate::overlay::drawer::{AccessSection, Drawer, Drawers, Entry, OptionsRow, Row};
use crate::overlay::settings::Settings;
use crate::ui::block_logo;
use crate::ui::brand;
use crate::ui::download_chip::Chip;
use crate::ui::favicon::PageIcons;
use crate::ui::hub;
use crate::ui::keys::{self, BUTTON_HINT_FONT};
use crate::ui::panel::{
    self, center_selected, Lead, RowIcon, Tone, Trail, DIVIDER_H, EPSILON, ROW_GAP, ROW_H,
    ROW_RADIUS,
};
use crate::ui::theme::{self, palette, text_size, ROW_FONT};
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

/// The brand horizon's sun: a third set, and pulled toward the panel so it
/// reads as a mark rather than a picture.
const SUN: brand::Horizon = brand::Horizon {
    radius: 18.0,
    sink: 0.3,
    dim: 0.3,
};
/// The sun's center as a fraction of the drawer's width from its left edge.
const SUN_AT: f32 = 0.2;
/// Clearance between the last row and the top of the sun's halo.
const HORIZON_GAP: f32 = ROW_GAP * 3.0;

/// What the drawer draws besides its own state.
pub(in crate::ui) struct DrawerView<'a> {
    pub tabs: &'a [TabInfo],
    /// The downloads in flight or just ended.
    pub downloads: Chip,
    pub icons: &'a PageIcons,
    pub face: FaceLabels,
    /// Whether a footer names what the buttons do.
    pub button_hints: bool,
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
    let fill = theme::palette().panel;
    let frame = theme::card_frame()
        .fill(fill.gamma_multiply(theme::style().drawer_opacity))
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
    add_backdrop(ctx, screen, commands);
    let footer_id = egui::Id::new("drawer_footer_h");
    egui::Area::new(egui::Id::new("drawer"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(left, screen.top()))
        // A fit shift would feed back into the list's height bound below.
        .constrain(false)
        .show(ctx, |ui| {
            let drawer = frame.show(ui, |ui| {
                ui.set_width(width);
                ui.set_min_height(screen.height() - margin.y);
                ui.spacing_mut().item_spacing.y = ROW_GAP;
                if let Some(shown) = panel.section() {
                    let sections: Vec<AccessSection> = panel.sections().collect();
                    let clicked = panel::section_bar(
                        ui,
                        panel::BarRoom::Spread(egui::Rangef::new(left, left + outer)),
                        &sections,
                        shown,
                        AccessSection::label,
                        section_glyph,
                        |_| None,
                    );
                    if let Some(section) = clicked {
                        commands.push(AppCommand::Drawer(DrawerAction::Section(section)));
                    }
                    panel::divider(ui, width);
                }
                let list_top = ui.cursor().top();
                let room = screen.bottom() - frame.inner_margin.bottom as f32 - list_top;
                let column = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, room));
                ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                    // A bar that shows unhovered: a pad has no pointer to wake it.
                    ui.spacing_mut().scroll = egui::style::ScrollStyle {
                        foreground_color: true,
                        ..egui::style::ScrollStyle::thin()
                    };
                    let list_h = runs_h(list);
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
                    let horizon_h = HORIZON_GAP + horizon_height();
                    let horizon = list_h + under(footer_h) + under(horizon_h) <= room;
                    let below = under(footer_h) + if horizon { under(horizon_h) } else { 0.0 };
                    // Beside a scroll bar every row gives it room, so the rows keep one edge.
                    let row_w = match list_h + below > room {
                        true => width - ui.spacing().scroll.allocated_width(),
                        false => width,
                    };
                    let pinned = range.start..range.start + panel.pinned();
                    add_rows(ui, row_w, pinned.clone(), panel, view, commands);
                    let parted = list.get(pinned.len()).filter(|_| !pinned.is_empty());
                    if parted.is_some_and(|row| row.rule_above) {
                        panel::divider(ui, row_w);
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
                        let h = add_footer(ui, width, panel, face);
                        if (h - footer_h).abs() > EPSILON {
                            ui.ctx().data_mut(|d| d.insert_temp(footer_id, h));
                            ui.ctx().request_repaint();
                        }
                    }
                    if horizon {
                        add_horizon(ui, width, frame.inner_margin);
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
            panel::paint_switch(ui, resp.rect, on, selected);
        }
        // A pinned row is in view already, outside the list that would scroll to it.
        if selected && index >= panel.pinned() {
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
    let DrawerView {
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
    let line =
        ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(text_size(BUTTON_HINT_FONT))));
    DIVIDER_H + ROW_GAP + line
}

/// A rule, then what A does on the focused row, Left/Right where they step a
/// value, X where it holds a site's own, L1/R1 where there are sections, and B;
/// returns the height it took.
fn add_footer(ui: &mut egui::Ui, width: f32, panel: &Drawers, face: FaceLabels) -> f32 {
    let (_, sideways) = keys::dpad_caps();
    let (a, b, x, sideways) = ([face.a], [face.b], [face.x], [sideways.as_str()]);
    let steps = panel.stepper(panel.selected());
    let mut hints: Vec<keys::ButtonHint> = vec![(&a, panel.press().verb())];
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

/// The app icon's sun setting on its waves. The waves run under `margin` to
/// the drawer's edges and foot, so they read as a horizon.
fn add_horizon(ui: &mut egui::Ui, width: f32, margin: egui::Margin) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, HORIZON_GAP + horizon_height()),
        egui::Sense::hover(),
    );
    let x_range = egui::Rangef::new(
        rect.left() - margin.left as f32,
        rect.right() + margin.right as f32,
    );
    let bottom = rect.bottom() + margin.bottom as f32;
    let clip = egui::Rect::from_x_y_ranges(x_range, rect.top()..=bottom);
    if theme::style().logo == theme::Logo::Block {
        // Inside the margin, clear of the drawer's box.
        let sun_x = rect.left() + rect.width() * SUN_AT;
        block_logo::paint_horizon(ui.painter(), rect.x_range(), rect.bottom(), sun_x);
        return;
    }
    brand::paint_horizon(
        &ui.painter_at(clip),
        x_range,
        rect.bottom() - SUN.depth(),
        bottom,
        rect.left() + rect.width() * SUN_AT,
        &SUN,
    );
}

/// The horizon's height in the look in force.
fn horizon_height() -> f32 {
    match theme::style().logo {
        theme::Logo::Block => block_logo::horizon_height(),
        theme::Logo::Art => SUN.height(),
    }
}

/// An unpainted layer under the drawer: a tap beside it closes the drawer and
/// never reaches the page.
fn add_backdrop(ctx: &egui::Context, screen: egui::Rect, commands: &mut Vec<AppCommand>) {
    egui::Area::new(egui::Id::new("drawer_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(screen.size(), egui::Sense::click());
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
        AccessSection::Page => bold::COMPASS,
        AccessSection::View => bold::SLIDERS_HORIZONTAL,
        AccessSection::Game => bold::GAME_CONTROLLER,
        AccessSection::Bookmark => bold::BOOKMARK_SIMPLE,
        AccessSection::Home => bold::HOUSE,
        AccessSection::More => bold::DOTS_THREE,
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
            "Page theme" => bold::CIRCLE_HALF,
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
        };
        panel.open_home(Some(tile), None, &AppConfig::default());
        for row in panel.rows() {
            assert_ne!(glyph(row.entry), NO_ICON, "{row:?}");
        }
    }
}
