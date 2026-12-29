//! Rendering of Game Mode's map screens (state in
//! [`crate::overlay::game::input_maps`]): the list of maps, one map's own
//! rows, and the confirmation over a removal — each over the shared panel
//! chrome, so a long list scrolls the way the Hub's and settings' do.

use crate::app::command::{AppCommand, GameInputMapsAction};
use crate::overlay::game::input_maps::{InputMaps, MapAction, NEW_MAP_LABEL, NameFor};
use crate::ui::OskCaret;
use crate::ui::list_rows::NewRow;
use crate::ui::panel::{self, Field, ListItem, Tone};
use egui_sdl2::egui;

/// What a map's name field shows while empty.
const NAME_HINT: &str = "Map name";

/// What a row shows beside its label, or in its place while typed into.
enum Value {
    Shown(String),
    Typed(String),
}

/// Draw the screens above a keyboard `osk_height` tall; a name being typed
/// shows its `caret`.
pub(in crate::ui) fn add_input_maps(
    ctx: &egui::Context,
    screens: &InputMaps,
    caret: Option<OskCaret>,
    osk_height: f32,
    commands: &mut Vec<AppCommand>,
) {
    let closed = panel::grouped_row_list(
        ctx,
        "input_maps",
        &title(screens),
        items(screens, caret),
        screens.selected(),
        osk_height,
        |index| commands.push(AppCommand::GameInputMaps(GameInputMapsAction::Click(index))),
    );
    if closed {
        commands.push(AppCommand::GameInputMaps(GameInputMapsAction::Close));
    }
}

/// The panel's title, worded for the screen that is up: the list, one map,
/// or the question over it. Nothing under it — every verb here is a row, so a
/// hint could only name them a second time.
fn title(screens: &InputMaps) -> String {
    let Some(row) = screens.open_row() else {
        // Plural of the settings row that opens it: this is the list of them.
        return "INPUT MAPS".to_string();
    };
    let name = row.name.to_uppercase();
    match screens.confirming() {
        // The question names the removal it is asking about, since the answer
        // differs: a built-in comes back, anything else is gone.
        true => format!("{} {name}?", remove_label(screens).to_uppercase()),
        false => name,
    }
}

/// What this map's removal row says; the question over it must agree.
fn remove_label(screens: &InputMaps) -> &'static str {
    screens
        .open_row()
        .and_then(|row| row.remove)
        .map_or("Remove", MapAction::label)
}

/// [`rows`] dressed for the list: the row that makes a map pinned under the
/// maps, and a removal reading as one that destroys.
fn items(screens: &InputMaps, caret: Option<OskCaret>) -> Vec<ListItem> {
    let removal = remove_label(screens);
    let list = screens.open_row().is_none() && !screens.confirming();
    let rows = rows(screens);
    let new = rows.len().checked_sub(1).filter(|_| list);
    (rows.into_iter().enumerate())
        .map(
            |(index, (label, value))| match (value, Some(index) == new) {
                (Value::Shown(_), true) => ListItem::New(NewRow::Plate(label)),
                (Value::Typed(text), true) => ListItem::New(NewRow::Field {
                    text,
                    hint: NAME_HINT.to_string(),
                    caret,
                }),
                (Value::Shown(value), false) => {
                    let tone = match label == removal {
                        true => Tone::Danger,
                        false => Tone::Plain,
                    };
                    ListItem::Toned(label, value, tone)
                }
                (Value::Typed(text), false) => ListItem::Field(Field {
                    icon: None,
                    text,
                    hint: NAME_HINT,
                    caret,
                }),
            },
        )
        .collect()
}

/// The rows of whichever screen is up.
fn rows(screens: &InputMaps) -> Vec<(String, Value)> {
    if screens.confirming() {
        return vec![
            (
                remove_label(screens).to_string(),
                Value::Shown(String::new()),
            ),
            ("Cancel".to_string(), Value::Shown(String::new())),
        ];
    }
    // While the keyboard is up, the row it was opened from carries what is
    // being typed — there is nowhere else on screen the name would show.
    let naming = screens.naming();
    let typed = |what: Option<NameFor>| {
        let typed = naming.filter(|naming| Some(naming.what) == what);
        typed.map_or(Value::Shown(String::new()), |naming| {
            Value::Typed(naming.text.clone())
        })
    };
    if screens.open_row().is_none() {
        let new = (NEW_MAP_LABEL.to_string(), typed(Some(NameFor::New)));
        return (screens.rows().iter())
            .map(|row| {
                let value = match row.in_use {
                    true => "in use",
                    false => "",
                };
                (row.name.clone(), Value::Shown(value.to_string()))
            })
            .chain(std::iter::once(new))
            .collect();
    }
    screens
        .actions()
        .into_iter()
        .map(|action| {
            let what = match action {
                MapAction::Rename => Some(NameFor::Rename),
                MapAction::Duplicate => Some(NameFor::Duplicate),
                _ => None,
            };
            (action.label().to_string(), typed(what))
        })
        .collect()
}
