//! Rendering of the settings overlay, whose state lives in
//! [`crate::overlay::settings`]: a section bar like the Hub's over the shown
//! section's rows.

use super::OskCaret;
use super::keys;
use super::panel::{self, ROW_GAP, ROW_RADIUS, SIDES, Tone, center_selected, section_scroll};
use super::svg::SvgTexture;
use super::theme::{self, palette, text_size};
use crate::app::command::{AppCommand, SettingsAction};
use crate::config::{FaceLabels, QUERY_MARK};
use crate::data::downloads::format_size;
use crate::overlay::settings::{
    AboutLink, Door, EngineAction, EngineRow, EngineTitle, Kind, RESET_ROWS, Settings,
    SettingsSection,
};
use crate::update::{Offer, UpdateState};
use egui_phosphor::bold;
use egui_sdl2::egui;
use inputbind::Action as _;
use inputbind::editor::{Bound, Row};

/// The reset rows, in the order the Controls list counts them.
const RESETS: [&str; RESET_ROWS] = ["Restore gamepad defaults", "Restore keyboard defaults"];

/// The square step buttons trailing a numeric row.
const STEP_W: f32 = 26.0;
/// The app icon, square.
static ICON_SVG: &[u8] = include_bytes!("../../resources/retsurf.svg");
/// The About section's icon side (logical px).
const ABOUT_ICON: f32 = 56.0;
/// The shared row shape (see [`panel::row`]), taking this file's owned strings.
fn setting_row(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    label: String,
    value: String,
) -> egui::Response {
    panel::row(ui, width, selected, &label, &value)
}

/// A left/right step button for a numeric row, accent on the focused row.
fn step_button(
    ui: &mut egui::Ui,
    glyph: &str,
    selected: bool,
    dim: egui::Color32,
) -> egui::Response {
    let color = if selected { palette().accent } else { dim };
    ui.add_sized(
        [STEP_W, panel::ROW_H],
        egui::Button::new(theme::icon(glyph).color(color)).corner_radius(theme::corner(ROW_RADIUS)),
    )
}

/// The [`SettingsAction`] the About section's update row triggers for `state`, or
/// `None` while work is in progress. Shared by the renderer and the gamepad
/// path ([`super::AppUi::about_activate`]), so the two never drift.
pub(super) fn update_command(state: &UpdateState) -> Option<SettingsAction> {
    match state {
        UpdateState::Idle | UpdateState::UpToDate { .. } | UpdateState::Error(_) => {
            Some(SettingsAction::CheckUpdate)
        }
        UpdateState::Available {
            offer: Offer::Install { .. },
            ..
        } => Some(SettingsAction::InstallUpdate),
        UpdateState::Available {
            offer: Offer::Open,
            page,
            ..
        } => page.clone().map(SettingsAction::OpenLink),
        UpdateState::Installed { .. } => Some(SettingsAction::QuitForUpdate),
        UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing => None,
    }
}

/// The release page to link to when an update is available and carries one.
/// Keeps the About focus nav, the renderer and [`super::AppUi::about_activate`]
/// agreeing on whether the link row exists.
pub(super) fn release_link(state: &UpdateState) -> Option<String> {
    match state {
        UpdateState::Available {
            page: Some(page), ..
        } => Some(page.clone()),
        _ => None,
    }
}

/// How many gamepad-focusable rows the update block contributes to the About section:
/// the action row, plus a "View release notes" link row when [`release_link`] exists.
pub(super) fn update_row_count(state: &UpdateState) -> usize {
    1 + release_link(state).is_some() as usize
}

/// Trim release notes to a compact preview for the About section (the full text is one
/// tap away via the "View on GitHub" link): drop CRs, cap the length, and add an
/// ellipsis on truncation.
fn notes_preview(body: &str) -> String {
    const MAX: usize = 600;
    let body = body.replace('\r', "");
    let body = body.trim();
    if body.len() <= MAX {
        return body.to_string();
    }
    let mut end = MAX;
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", body[..end].trim_end())
}

/// `(label, value)` for the About section's single update row, folding any status into
/// one line so the row stays one stable gamepad-focus target across states.
fn update_row_text(state: &UpdateState) -> (String, String) {
    match state {
        UpdateState::Idle => ("Check for updates".to_string(), String::new()),
        UpdateState::Checking => ("Checking for updates".to_string(), "...".to_string()),
        UpdateState::UpToDate { current } => {
            (format!("Up to date ({current})"), "Check again".to_string())
        }
        UpdateState::Available {
            version,
            offer: Offer::Install { size, .. },
            ..
        } => (format!("Install {version}"), format_size(*size)),
        UpdateState::Available {
            version,
            offer: Offer::Open,
            ..
        } => (format!("Download {version}"), "Open page".to_string()),
        UpdateState::Downloading { received, total } => {
            let value = crate::data::downloads::format_progress(*received, *total);
            ("Downloading update".to_string(), value)
        }
        UpdateState::Installing => ("Installing update".to_string(), "...".to_string()),
        UpdateState::Installed { version } => (
            format!("Update ready ({version})"),
            "Quit to apply".to_string(),
        ),
        UpdateState::Error(e) => (format!("Update failed: {e}"), "Retry".to_string()),
    }
}

/// Render the self-update block on the About section and return how many focusable
/// rows it drew (see [`update_row_count`]): the action row (focus index 0) and,
/// when an update is available, the notes and a link row (focus index 1).
fn add_update(
    ui: &mut egui::Ui,
    full_w: f32,
    sel: usize,
    update: &UpdateState,
    commands: &mut Vec<AppCommand>,
) -> usize {
    heading(ui, "Updates");

    // Row 0: the primary action (check / install / download / quit-to-apply / retry).
    let (label, value) = update_row_text(update);
    let resp = setting_row(ui, full_w, sel == 0, label, value);
    if sel == 0 {
        center_selected(&resp);
    }
    if resp.clicked()
        && let Some(action) = update_command(update)
    {
        commands.push(AppCommand::Settings(action));
    }

    // The notes are read-only, so they are not a focus target and do not shift
    // the row indices; the link row below is focus index 1.
    if let UpdateState::Available {
        notes: Some(body), ..
    } = update
    {
        ui.label(
            egui::RichText::new(notes_preview(body))
                .color(palette().dim)
                .size(text_size(12.0)),
        );
    }
    if let Some(page) = release_link(update) {
        let selected = sel == 1;
        let resp = setting_row(
            ui,
            full_w,
            selected,
            "View release notes on GitHub".to_string(),
            "Open page".to_string(),
        );
        if selected {
            center_selected(&resp);
        }
        if resp.clicked() {
            commands.push(AppCommand::Settings(SettingsAction::OpenLink(page)));
        }
    }

    update_row_count(update)
}

/// A titled block on the About section: the space above it and its accent title.
fn heading(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(title)
            .color(palette().heading)
            .strong()
            .size(text_size(13.0)),
    );
}

/// What the About section draws besides its compiled-in facts.
pub(super) struct AboutView<'a> {
    pub update: &'a UpdateState,
    /// The app icon; `None` when it does not rasterize.
    pub icon: Option<&'a egui::TextureHandle>,
}

/// What the settings overlay draws besides its own state.
pub(super) struct SettingsView<'a> {
    pub about: AboutView<'a>,
    pub input_map_name: &'a str,
    pub face: FaceLabels,
    /// Whether a footer names what the buttons do.
    pub button_hints: bool,
    /// The keyboard's selection in a row it types into, while it does.
    pub caret: Option<OskCaret>,
}

/// The app icon heading the About section, rasterized on first use.
pub(super) fn about_icon() -> SvgTexture {
    SvgTexture::new("about-icon", ICON_SVG, ABOUT_ICON, None)
}

/// Render the read-only About section (pulls its facts from
/// [`crate::overlay::settings::about_info`]): the icon and build identity, the
/// data folder, the update block, the project links and the legal notices.
fn add_about(
    ui: &mut egui::Ui,
    screen: egui::Rect,
    foot: f32,
    dim: egui::Color32,
    sel: usize,
    view: &AboutView,
    commands: &mut Vec<AppCommand>,
) {
    let info = crate::overlay::settings::about_info();
    let full_w = screen.width() - SIDES;
    section_scroll(ui, screen, foot).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;

        ui.horizontal(|ui| {
            if let Some(icon) = view.icon {
                ui.add(egui::Image::new(icon).fit_to_exact_size(egui::Vec2::splat(ABOUT_ICON)));
            }
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(format!("retsurf {}", info.version))
                        .color(palette().text)
                        .strong()
                        .size(text_size(20.0)),
                );
                let build = format!(
                    "{}, {}, Servo {}",
                    info.git_hash, info.build_date, info.engine
                );
                for line in [info.tagline, &build] {
                    ui.label(egui::RichText::new(line).color(dim).size(text_size(13.0)));
                }
            });
        });

        // Self-update block: About focus rows 0..; returns its row count so the
        // links below can offset past it.
        let update_rows = add_update(ui, full_w, sel, view.update, commands);

        heading(ui, "Data folder");
        let folder = crate::overlay::settings::data_folder();
        ui.add(
            egui::Label::new(
                egui::RichText::new(folder)
                    .color(palette().text)
                    .size(text_size(13.0)),
            )
            .wrap(),
        );

        // About focus rows `update_rows..`; indices follow `AboutInfo::focusable`.
        let mut link_row = |ui: &mut egui::Ui, index: usize, link: &AboutLink| {
            let selected = sel == update_rows + index;
            let resp = setting_row(
                ui,
                full_w,
                selected,
                link.label.to_string(),
                link.value.to_string(),
            );
            if selected {
                center_selected(&resp);
            }
            if resp.clicked() {
                commands.push(AppCommand::Settings(SettingsAction::OpenLink(
                    link.url.to_string(),
                )));
            }
        };

        heading(ui, "Project");
        for (i, link) in info.links.iter().enumerate() {
            link_row(ui, i, link);
        }

        heading(ui, "Legal");
        for line in info.legal {
            ui.label(egui::RichText::new(line).color(dim).size(text_size(13.0)));
        }
        link_row(ui, info.links.len(), &info.license);
    });
}

/// Focus and act in one click, keeping the focused row scrolled into view.
fn control_row(
    ui: &mut egui::Ui,
    width: f32,
    index: usize,
    selected: usize,
    label: String,
    value: String,
    commands: &mut Vec<AppCommand>,
) {
    let focused = index == selected;
    let resp = setting_row(ui, width, focused, label, value);
    if focused {
        center_selected(&resp);
    }
    if resp.clicked() {
        commands.push(AppCommand::Settings(SettingsAction::Select(index)));
        commands.push(AppCommand::Settings(SettingsAction::Activate));
    }
}

fn gesture_summary(gestures: &[Bound]) -> String {
    if gestures.is_empty() {
        return "unbound".to_string();
    }
    gestures
        .iter()
        .map(|b| {
            if b.suppressed {
                format!("{} (off)", b.text)
            } else {
                b.text.clone()
            }
        })
        .collect::<Vec<_>>()
        .join("  ")
}

/// A line per action, and for the open one a row per gesture plus its Add row.
/// State lives in [`crate::overlay::settings::Settings`].
fn add_controls(
    ui: &mut egui::Ui,
    settings: &Settings,
    screen: egui::Rect,
    foot: f32,
    commands: &mut Vec<AppCommand>,
) {
    let rows = settings.controls_rows();
    let sel = settings.selected();
    let capturing = settings.capturing_action();
    let full_w = screen.width() - SIDES;
    section_scroll(ui, screen, foot).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        for (i, row) in rows.iter().enumerate() {
            // A group is a label; every other row goes through one click path.
            let (label, value) = match row {
                Row::Group(name) => {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(*name)
                            .color(palette().heading)
                            .strong()
                            .size(text_size(13.0)),
                    );
                    continue;
                }
                Row::Command {
                    action,
                    gestures,
                    open,
                } => {
                    // The carets the section hint uses, so the row reads as the
                    // same open/closed affordance.
                    let marker = if *open {
                        bold::CARET_DOWN
                    } else {
                        bold::CARET_RIGHT
                    };
                    (
                        format!("{marker} {}", action.display()),
                        gesture_summary(gestures),
                    )
                }
                Row::Gesture { text, source } => {
                    (format!("      {}", source.label()), text.clone())
                }
                Row::Suppressed { text, surface } => {
                    (format!("      {surface}"), format!("{text} (off)"))
                }
                Row::Add(action) => {
                    let value = if capturing == Some(*action) {
                        "press a button or key..."
                    } else {
                        ""
                    };
                    (
                        format!("      {}  New binding", bold::PLUS),
                        value.to_string(),
                    )
                }
            };
            control_row(ui, full_w, i, sel, label, value, commands);
        }
        for (offset, label) in RESETS.iter().enumerate() {
            let index = rows.len() + offset;
            control_row(
                ui,
                full_w,
                index,
                sel,
                (*label).to_string(),
                String::new(),
                commands,
            );
        }
    });
}

/// The search-engine list or one engine's rows, under a title naming the
/// level, a name or URL being typed under the keyboard's `caret`. State lives
/// in [`crate::overlay::settings::Settings`].
fn add_engines(
    ui: &mut egui::Ui,
    settings: &Settings,
    screen: egui::Rect,
    foot: f32,
    caret: Option<OskCaret>,
    commands: &mut Vec<AppCommand>,
) {
    let Some((title, rows)) = settings.engine_screen() else {
        return;
    };
    let title = match title {
        EngineTitle::List => "Search engines".to_string(),
        EngineTitle::Engine(name) => name,
        EngineTitle::Confirm(name) => format!("Delete {name}?"),
    };
    ui.label(
        egui::RichText::new(title)
            .color(palette().heading)
            .strong()
            .size(text_size(13.0)),
    );
    let sel = settings.selected();
    let full_w = screen.width() - SIDES;
    section_scroll(ui, screen, foot).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        for (i, row) in rows.into_iter().enumerate() {
            let new = matches!(row, EngineRow::New { .. });
            let focused = i == sel;
            let field = match &row {
                EngineRow::New {
                    url_for,
                    typed: Some(text),
                } => Some((Some(bold::PLUS), text, field_hint(url_for.is_some()))),
                EngineRow::Typed(action, text) => {
                    Some((None, text, field_hint(*action == EngineAction::Url)))
                }
                _ => None,
            };
            if let Some((icon, text, hint)) = field {
                let resp = panel::field_row(ui, full_w, icon, text, &hint, caret);
                if focused {
                    center_selected(&resp);
                }
                if new {
                    panel::divider(ui, full_w);
                }
                continue;
            }
            let (label, value, tone) = match row {
                EngineRow::New { url_for, .. } => {
                    let label = match url_for {
                        Some(name) => format!("URL of {name}"),
                        None => "New engine".to_string(),
                    };
                    (
                        format!("{}  {label}", bold::PLUS),
                        String::new(),
                        Tone::Action,
                    )
                }
                EngineRow::Engine { name, in_use } => {
                    let value = if in_use { "in use" } else { "" };
                    (name, value.to_string(), Tone::Plain)
                }
                EngineRow::Take(action, value) | EngineRow::Typed(action, value) => {
                    let tone = match action {
                        EngineAction::Delete => Tone::Danger,
                        _ => Tone::Plain,
                    };
                    (action.label().to_string(), value, tone)
                }
                EngineRow::Answer(true) => {
                    let label = EngineAction::Delete.label().to_string();
                    (label, String::new(), Tone::Danger)
                }
                EngineRow::Answer(false) => ("Cancel".to_string(), String::new(), Tone::Plain),
            };
            let resp = panel::toned_named_row(ui, full_w, focused, &label, &value, tone);
            if focused {
                center_selected(&resp);
            }
            if resp.clicked() {
                commands.push(AppCommand::Settings(SettingsAction::Select(i)));
                commands.push(AppCommand::Settings(SettingsAction::Activate));
            }
            if new {
                panel::divider(ui, full_w);
            }
        }
    });
}

/// What a search engine's name field shows while empty, or its URL's.
fn field_hint(url: bool) -> String {
    match url {
        true => format!("URL, {QUERY_MARK} for the search"),
        false => "Engine name".to_string(),
    }
}

/// A settings section's icon.
fn section_icon(section: SettingsSection) -> &'static str {
    match section {
        SettingsSection::Browser => bold::GLOBE,
        SettingsSection::GameMode => bold::GAME_CONTROLLER,
        SettingsSection::Interface => bold::LAYOUT,
        SettingsSection::Controls => bold::JOYSTICK,
        SettingsSection::Content => bold::SHIELD_CHECK,
        SettingsSection::System => bold::CPU,
        SettingsSection::About => bold::INFO,
    }
}

/// The panel's id, which its footer is kept under too.
const PANEL_ID: &str = "settings";

/// Draw the settings overlay: the section bar, the active section's field
/// list, and a footer naming what the buttons do. See the module docs for the
/// controls.
pub(super) fn add_settings(
    ctx: &egui::Context,
    settings: &Settings,
    view: SettingsView,
    commands: &mut Vec<AppCommand>,
) {
    let SettingsView {
        about,
        input_map_name,
        face,
        button_hints,
        caret,
    } = view;
    let screen = ctx.content_rect();
    let dim = palette().dim;
    let closed = panel::panel(ctx, PANEL_ID, screen, |ui| {
        let active = settings.section();
        let clicked = panel::section_bar(
            ui,
            panel::section_room(screen),
            &SettingsSection::ALL,
            active,
            SettingsSection::label,
            section_icon,
            |_| None,
        );
        if let Some(section) = clicked {
            commands.push(AppCommand::Settings(SettingsAction::SetSection(section)));
        }
        panel::divider(ui, ui.available_width());
        let (upright, sideways) = keys::dpad_caps();
        let (upright, sideways) = ([upright.as_str()], [sideways.as_str()]);
        let (ok, back_cap) = ([face.a], [face.b]);
        let section: keys::ButtonHint = (&keys::SHOULDERS, "section");
        let mv: keys::ButtonHint = (&upright, "move");
        let pinned = |rest, main, back| keys::HintLine::Pinned {
            back: (&back_cap[..], back),
            rest,
            main: Some((&ok[..], main)),
        };
        let line = if settings.capturing() {
            keys::HintLine::Centred(vec![
                (&[], "Press a button or key to bind"),
                (&["Esc"], "cancel"),
            ])
        } else if settings.is_info_section() {
            pinned(vec![section, mv], "select", "back")
        } else if settings.bindings_open() {
            pinned(vec![section, mv], "open / bind / remove", "back")
        } else if settings.engines_open() {
            pinned(vec![section, mv], "select", "back")
        } else {
            let note = (&[][..], "* needs restart");
            pinned(
                vec![note, section, mv, (&sideways, "adjust")],
                "edit",
                "save & back",
            )
        };
        if let Some(note) = settings.controls_note() {
            ui.label(egui::RichText::new(note).color(palette().warn));
            ui.add_space(8.0);
        }
        // Capture's line says what to do, not which button does it.
        let shows_footer = button_hints || settings.capturing();
        let foot = match shows_footer {
            true => panel::footer_room(ui, PANEL_ID),
            false => 0.0,
        };
        let footer = |ui: &mut egui::Ui| {
            if shows_footer {
                panel::footer(ui, screen, PANEL_ID, &line);
            }
        };

        // The About section is read-only info, not a FIELDS list.
        if settings.is_info_section() {
            add_about(ui, screen, foot, dim, settings.selected(), &about, commands);
            footer(ui);
            return;
        }

        // The binding list is dynamic, not FIELDS.
        if settings.bindings_open() {
            add_controls(ui, settings, screen, foot, commands);
            footer(ui);
            return;
        }
        if settings.engines_open() {
            add_engines(ui, settings, screen, foot, caret, commands);
            footer(ui);
            return;
        }

        // Sub-headers (the field's `cat`) only where a section folds several
        // config groups together — the tab name alone wouldn't say which.
        let rows: Vec<(usize, &_)> = Settings::fields()
            .iter()
            .enumerate()
            .filter(|(_, f)| f.section == active && f.shown())
            .collect();
        let multi_cat = rows.iter().any(|(_, f)| f.cat != rows[0].1.cat);
        if let Some(intro) = active.intro() {
            ui.label(egui::RichText::new(intro).color(dim).size(text_size(13.0)));
        }

        let full_w = screen.width() - SIDES;
        let num_w = full_w - 2.0 * STEP_W - 8.0;

        section_scroll(ui, screen, foot).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            let mut last_cat = "";
            for (i, field) in rows {
                if multi_cat && field.cat != last_cat && !field.cat.is_empty() {
                    last_cat = field.cat;
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(field.cat)
                            .color(palette().heading)
                            .strong()
                            .size(text_size(13.0)),
                    );
                }

                let selected = i == settings.selected();
                let label = if field.restart {
                    format!("{} *", field.label)
                } else {
                    field.label.to_string()
                };
                let flag = settings.flag(i);
                let value = match (flag, &field.kind) {
                    (Some(_), _) => String::new(),
                    (
                        None,
                        Kind::Door {
                            door: Door::Bindings | Door::SearchEngines,
                        },
                    ) => bold::CARET_RIGHT.to_string(),
                    (
                        None,
                        Kind::Door {
                            door: Door::InputMaps,
                        },
                    ) => input_map_name.to_string(),
                    (None, _) => settings.value_str(i),
                };
                let pending = settings.pending(i);
                let value = match pending && flag.is_none() {
                    true => format!("{value} {}", panel::PENDING_ICON),
                    false => value,
                };
                let steppable = settings.is_steppable(i);

                ui.horizontal(|ui| {
                    let row_w = if steppable { num_w } else { full_w };
                    let resp = setting_row(ui, row_w, selected, label, value);
                    if let Some(on) = flag {
                        panel::paint_switch(ui, resp.rect, on, selected);
                        if pending {
                            panel::paint_pending_switch(ui, resp.rect, selected);
                        }
                    }
                    // Keep the focused row in view — no cursor to drag the bar.
                    if selected {
                        center_selected(&resp);
                    }
                    // Clicking focuses and activates (or opens the OSK).
                    if resp.clicked() {
                        commands.push(AppCommand::Settings(SettingsAction::Select(i)));
                        commands.push(AppCommand::Settings(SettingsAction::Activate));
                    }
                    if steppable {
                        if step_button(ui, bold::CARET_LEFT, selected, dim).clicked() {
                            commands.push(AppCommand::Settings(SettingsAction::Select(i)));
                            commands.push(AppCommand::Settings(SettingsAction::Adjust(-1)));
                        }
                        if step_button(ui, bold::CARET_RIGHT, selected, dim).clicked() {
                            commands.push(AppCommand::Settings(SettingsAction::Select(i)));
                            commands.push(AppCommand::Settings(SettingsAction::Adjust(1)));
                        }
                    }
                });
            }
        });
        footer(ui);
    });
    // Both close paths (B and the corner button) save the draft on the way out.
    if closed {
        commands.push(AppCommand::Settings(SettingsAction::Close));
    }
}

#[cfg(test)]
mod tests {
    use super::notes_preview;

    /// A short body is returned trimmed, verbatim (no ellipsis).
    #[test]
    fn short_body_is_verbatim() {
        assert_eq!(notes_preview("  ## Fixes\n- a bug  "), "## Fixes\n- a bug");
    }

    /// Carriage returns are stripped so CRLF release notes don't render blank lines.
    #[test]
    fn strips_carriage_returns() {
        assert_eq!(notes_preview("line1\r\nline2"), "line1\nline2");
    }

    /// A body past the cap is truncated with a trailing ellipsis.
    #[test]
    fn long_body_is_truncated() {
        let out = notes_preview(&"a".repeat(1000));
        assert!(out.ends_with("..."));
        assert!(out.len() < 1000);
    }

    /// Truncation lands on a char boundary even when the cap falls mid-codepoint —
    /// the multi-byte walk-back must not panic or split a `char`.
    #[test]
    fn truncation_respects_char_boundary() {
        // 598 ASCII + 3-byte chars puts byte 600 inside a codepoint.
        let body = format!("{}{}", "a".repeat(598), "\u{65e5}".repeat(20));
        let out = notes_preview(&body);
        assert!(out.ends_with("..."));
        // Round-trips as valid UTF-8 (would have panicked on a bad split).
        assert!(out.chars().count() > 0);
    }
}
