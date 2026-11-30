//! Rendering of the edge strips (state lives in [`crate::overlay::quick_access`]):
//! Quick Access at the right edge and Menu at the left, each full height
//! with no backdrop dim, so the page or game beside it shows what a quick row
//! just changed. Up/Down move, A / Left/Right act on the focused row, B or a tap
//! beside the strip closes. The header names what the rows act on; with button
//! hints on, a footer names what the buttons do on the focused row. The brand
//! horizon sits at the strip's bottom wherever the rows leave it room.

use crate::browser::HOME_URL;
use crate::clock;
use crate::command::{AppCommand, QuickAccessAction};
use crate::config::FaceLabels;
use crate::data::session::TabInfo;
use crate::event::bindings::Action;
use crate::overlay::quick_access::{Break, Entry, OptionsRow, QuickAccess, Strip};
use crate::overlay::settings::Settings;
use crate::ui::brand;
use crate::ui::download_chip::Chip;
use crate::ui::favicon::PageIcons;
use crate::ui::hub;
use crate::ui::keys::{self, BUTTON_HINT_FONT};
use crate::ui::mark::Mark;
use crate::ui::panel::{
    self, center_selected, Lead, RowIcon, Tone, Trail, DIVIDER_H, EPSILON, HEAD_FONT, HEAD_LEAD,
    ROW_GAP, ROW_H,
};
use crate::ui::theme::{self, palette, ROW_FONT};
use egui_phosphor::{bold, fill};
use egui_sdl2::egui;

/// The strip's width where the screen has room for it; a narrower screen gets
/// [`MAX_SHARE`] of its width.
const STRIP_W: f32 = 280.0;

/// The most of the screen's width the strip may cover.
const MAX_SHARE: f32 = 0.5;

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
    let frame = theme::card_frame()
        .fill(theme::palette().panel_fill.gamma_multiply(STRIP_OPACITY))
        .stroke(egui::Stroke::NONE)
        .shadow(STRIP_SHADOW)
        .corner_radius(0.0);
    let margin = frame.inner_margin.sum();
    let outer = STRIP_W.min(screen.width() * MAX_SHARE);
    let width = outer - margin.x;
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
                let clock = (panel.strip() == Strip::Menu).then(|| clock_text(ui.ctx()));
                // Over a page Quick Access heads with its site's icon.
                let site = tabs
                    .iter()
                    .find(|tab| tab.active && tab.url != HOME_URL)
                    .filter(|_| panel.strip() == Strip::QuickAccess)
                    .and_then(|tab| icons.icon(&tab.url));
                add_header(
                    ui,
                    site.map(|icon| icon.row),
                    panel.title(),
                    clock.as_deref(),
                );
                ui.spacing_mut().item_spacing.y = ROW_GAP;
                let room = screen.bottom() - frame.inner_margin.bottom as f32 - ui.cursor().top();
                let rows = panel.rows().len() as f32;
                let list_h = rows * ROW_H + (rows - 1.0).max(0.0) * ROW_GAP + breaks_h(ui, panel);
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
                ui.scope(|ui| {
                    // A bar that shows unhovered: a pad has no pointer to wake it.
                    ui.spacing_mut().scroll = egui::style::ScrollStyle {
                        foreground_color: true,
                        ..egui::style::ScrollStyle::thin()
                    };
                    // The area auto-sizes, so the list scrolls only under a set bound.
                    egui::ScrollArea::vertical()
                        .auto_shrink([false; 2])
                        .max_height((room - below).max(0.0))
                        .show(ui, |ui| {
                            let row_w = ui.available_width();
                            add_rows(ui, row_w, panel, view, commands)
                        });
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
}

fn add_rows(
    ui: &mut egui::Ui,
    width: f32,
    panel: &QuickAccess,
    view: &QuickAccessView,
    commands: &mut Vec<AppCommand>,
) {
    let QuickAccessView {
        tabs,
        downloads,
        icons,
        ..
    } = *view;
    for (index, row) in panel.rows().iter().enumerate() {
        match &row.above {
            Some(Break::Rule) => panel::divider(ui, width),
            Some(Break::Head(head)) => panel::head(ui, head),
            None => {}
        }
        let entry = row.entry;
        let selected = index == panel.selected();
        let icon = match entry {
            // Home is no site: its tab keeps the tab glyph.
            Entry::Tab(at) => tabs
                .get(at)
                .filter(|tab| tab.url != HOME_URL)
                .and_then(|tab| hub::site_icon(icons, &tab.url))
                .map(RowIcon::Image),
            Entry::Run(Action::Bookmark) if panel.saved => {
                Some(RowIcon::Fill(fill::BOOKMARK_SIMPLE))
            }
            Entry::Hub if downloads != Chip::Hidden => {
                Some(RowIcon::Mark(Mark::Downloads(downloads)))
            }
            _ => None,
        };
        let icon = icon.unwrap_or(RowIcon::Glyph(glyph(entry)));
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
            },
        };
        let tone = match entry.destructive() {
            true => Tone::Danger,
            false => Tone::Plain,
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
        if selected {
            center_selected(&resp);
        }
        if let Some(dx) = step {
            commands.push(AppCommand::QuickAccess(QuickAccessAction::Adjust(dx)));
        } else if resp.clicked() {
            commands.push(AppCommand::QuickAccess(QuickAccessAction::Click(index)));
        }
    }
}

/// The glyph of the button that opens `strip`.
pub(super) fn strip_icon(strip: Strip) -> &'static str {
    match strip {
        Strip::Menu => bold::SIDEBAR_SIMPLE,
        Strip::QuickAccess => bold::DOTS_THREE,
    }
}

/// The footer's height before it is first measured: one line of hints under
/// its rule.
fn footer_guess(ui: &egui::Ui) -> f32 {
    let line = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(BUTTON_HINT_FONT)));
    DIVIDER_H + ROW_GAP + line
}

/// A rule, then what A does on the focused row, Left/Right where they step a
/// value, X where it holds a site's own, and B; returns the height it took.
fn add_footer(ui: &mut egui::Ui, width: f32, panel: &QuickAccess, face: FaceLabels) -> f32 {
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
/// the strip's edges, so they read as a horizon.
fn add_horizon(ui: &mut egui::Ui, width: f32, margin: egui::Margin) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, HORIZON_GAP + SUN.height()),
        egui::Sense::hover(),
    );
    let x_range = egui::Rangef::new(
        rect.left() - margin.left as f32,
        rect.right() + margin.right as f32,
    );
    let bottom = rect.bottom() + margin.bottom as f32;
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
/// strip, with `clock` at the far end.
fn add_header(
    ui: &mut egui::Ui,
    icon: Option<&egui::TextureHandle>,
    title: &str,
    clock: Option<&str>,
) {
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
        if let Some(clock) = clock {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(clock)
                        .color(palette().dim)
                        .size(ROW_FONT),
                );
            });
        }
    });
    ui.add_space(ROW_GAP * 2.0);
}

/// The local time as the header shows it; asks for a repaint when the minute
/// turns.
fn clock_text(ctx: &egui::Context) -> String {
    let now = clock::now_unix();
    let (hour, minute) = clock::local_time(now);
    let turn = clock::SECS_PER_MINUTE - now % clock::SECS_PER_MINUTE;
    ctx.request_repaint_after(std::time::Duration::from_secs(turn));
    format!("{hour:02}:{minute:02}")
}

/// The height the breaks add to the list, each with its gaps.
fn breaks_h(ui: &egui::Ui, panel: &QuickAccess) -> f32 {
    let text_h = ui.fonts_mut(|fonts| fonts.row_height(&HEAD_FONT));
    panel
        .rows()
        .iter()
        .filter_map(|row| row.above.as_ref())
        .map(|part| match part {
            Break::Rule => DIVIDER_H,
            Break::Head(_) => HEAD_LEAD + text_h,
        } + ROW_GAP)
        .sum()
}

/// What a row with no icon of its own shows; the tests keep every row off it.
const NO_ICON: &str = bold::DOT;

/// A row's icon. A quick row goes by its settings row's label, since the
/// strips share that row rather than a copy of it.
fn glyph(entry: Entry) -> &'static str {
    match entry {
        Entry::Enter => bold::GAME_CONTROLLER,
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
        Entry::Hub => bold::SQUARES_FOUR,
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
