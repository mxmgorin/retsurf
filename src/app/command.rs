//! Everything the UI, gamepad, keyboard, and mouse can
//! ask the app to do. Producers (toolbar clicks, overlay rows, gamepad buttons)
//! push these into the per-frame queue; [`crate::app`] executes them, sending
//! contextual [`InputCommand`]s through its central router.

use crate::browser::BrowserCommand;
use crate::data::bookmarks::Filter;
use crate::overlay::drawer::{Drawer, DrawerSection};
use crate::overlay::hub::Section;
use crate::overlay::osk::{OskCommand, PadInput};
use crate::overlay::settings::SettingsSection;
use crate::overlay::space_bar::SpaceStop;
use crate::overlay::unloaded;
use crate::overlay::update_notice::Choice;
use inputbind::Pad;

#[derive(Clone)]
pub enum AppCommand {
    Shutdown,
    /// Write everything kept across restarts to disk now.
    Persist,
    /// The window was resized. Carries no size on purpose: the executor re-reads
    /// the live drawable size from the window itself, which is already adjusted
    /// for the toolbar and DPI.
    Resize,
    Browser(BrowserCommand),
    Input(InputCommand),
    Hub(HubAction),
    UpdateNotice(UpdateNoticeAction),
    /// An action on the card over an unloaded page (see [`crate::overlay::unloaded`]).
    Unloaded(UnloadedAction),
    /// An action on the intro (see [`crate::overlay::intro`]).
    Intro(IntroAction),
    ToggleBookmark,
    /// Put the caret in the address bar, with the keyboard up for a pad.
    FocusAddressBar,
    /// Close the focused tab. Closing the last one leaves a fresh tab open.
    CloseTab,
    /// An action on a drawer (see [`crate::overlay::drawer`]).
    Drawer(DrawerAction),
    /// An action on its input-map screens (see [`crate::overlay::game::input_maps`]).
    GameInputMaps(GameInputMapsAction),
    /// An action on its map editor (see [`crate::overlay::game::map_edit`]).
    GameMapEdit(GameMapEditAction),
    /// An action on the modal page-prompt overlay (select pickers and JS
    /// dialogs — see [`crate::overlay::prompt`]).
    Prompt(PromptAction),
    /// An answer to the confirmation popup (see [`crate::overlay::confirm`]).
    Confirm(ConfirmAction),
    /// An action on the settings overlay (see [`crate::overlay::settings`]).
    Settings(SettingsAction),
    /// A change to Home's view.
    Home(HomeAction),
    /// Search with the engine at this index of `[browser] search_engines`.
    UseSearchEngine(usize),
}

impl AppCommand {
    /// Whether this still fires while Game Mode is on: the mode's own overlays,
    /// the way out, the loop's upkeep.
    pub fn in_game_mode(&self) -> bool {
        match self {
            AppCommand::Shutdown
            | AppCommand::Persist
            | AppCommand::Resize
            | AppCommand::Input(_)
            | AppCommand::Prompt(_)
            | AppCommand::Confirm(_)
            | AppCommand::UpdateNotice(_)
            | AppCommand::Intro(_)
            | AppCommand::Drawer(_)
            | AppCommand::GameInputMaps(_)
            | AppCommand::GameMapEdit(_) => true,
            AppCommand::Browser(_)
            | AppCommand::Hub(_)
            | AppCommand::Unloaded(_)
            | AppCommand::ToggleBookmark
            | AppCommand::FocusAddressBar
            | AppCommand::CloseTab
            | AppCommand::Settings(_)
            | AppCommand::Home(_)
            | AppCommand::UseSearchEngine(_) => false,
        }
    }

    /// Whether this still fires in a kiosk session: the page's own prompts, the
    /// way out, the loop's upkeep. Exhaustive, so a new command must place itself.
    pub fn in_kiosk(&self) -> bool {
        match self {
            AppCommand::Shutdown
            | AppCommand::Persist
            | AppCommand::Resize
            | AppCommand::Input(_)
            | AppCommand::Prompt(_) => true,
            AppCommand::Browser(_)
            | AppCommand::Hub(_)
            | AppCommand::Confirm(_)
            | AppCommand::UpdateNotice(_)
            | AppCommand::Unloaded(_)
            | AppCommand::Intro(_)
            | AppCommand::ToggleBookmark
            | AppCommand::FocusAddressBar
            | AppCommand::CloseTab
            | AppCommand::Drawer(_)
            | AppCommand::GameInputMaps(_)
            | AppCommand::GameMapEdit(_)
            | AppCommand::Settings(_)
            | AppCommand::Home(_)
            | AppCommand::UseSearchEngine(_) => false,
        }
    }

    /// Whether this is a settings action that keeps the page, so it may run
    /// over a game.
    pub fn keeps_the_page(&self) -> bool {
        match self {
            AppCommand::Settings(action) => !matches!(
                action,
                SettingsAction::OpenLink(_) | SettingsAction::QuitForUpdate
            ),
            _ => false,
        }
    }
}

/// Changes to Home's view, saved to `[home]` as they are made.
#[derive(Clone)]
pub enum HomeAction {
    /// Show the filter `delta` places along the offered ones, wrapping.
    StepFilter(i32),
    /// Show the filter of this config token.
    SetFilter(String),
    /// Open Quick Access on the tile at this index of the grid.
    Options(usize),
    /// Open the tile at this index of the grid.
    Open(usize),
}

/// Actions on a drawer. `Click` carries its target row; the rest act on
/// the focused one.
#[derive(Clone)]
pub enum DrawerAction {
    /// Open a drawer, or close it when it is up.
    Toggle(Drawer),
    /// Close the drawer.
    Close,
    /// Act on the focused row.
    Activate,
    /// Focus row `index` and activate it; an unfocused stepper row is only
    /// focused.
    Click(usize),
    /// Left/Right on the focused row: step its value.
    Adjust(i32),
    /// Show a section of the drawer.
    Section(DrawerSection),
    /// X on the focused row: take away what it holds, a site's own value, an
    /// open tab or a tag.
    Remove,
    /// X on row `index`, focused first.
    RemoveAt(usize),
    /// What the keyboard submitted for the bookmark's options.
    Text(String),
    /// Y in Quick Tabs: hold the focused tab to move it, or drop the one held.
    Hold,
    /// Y on a tag: type its new spelling for every bookmark.
    RenameTag,
    /// B over a nested list: its section's own rows again.
    CloseNested,
    /// Move the held tab by this many places in its space.
    MoveHeld(i32),
    /// Carry the held tab by this many spaces.
    CarryHeld(i32),
    /// Put the held tab back where it was.
    PutBack,
}

/// Actions on Game Mode's input-map screens.
#[derive(Clone)]
pub enum GameInputMapsAction {
    Close,
    Activate,
    /// Focus row `index` and take it.
    Click(usize),
    /// A name the on-screen keyboard submitted, for a rename or a copy.
    Name(String),
}

/// Actions on the Game Mode map editor. `Click` carries its target row; the
/// rest act on the focused one.
#[derive(Clone)]
pub enum GameMapEditAction {
    Close,
    Activate,
    /// Focus row `index` and open its list.
    Click(usize),
    /// A gesture captured for the row that adds a source, as the bindings file
    /// would spell it; `keyboard` tells the two devices apart, whose spellings
    /// collide.
    Capture {
        gesture: String,
        keyboard: bool,
    },
    /// Stop listening without a source (the idle give-up).
    CaptureCancel,
    /// Unbind the focused row, which takes its line out of the file.
    Remove,
    /// Step the focused row's value left or right.
    Adjust(i32),
    /// A layer name the on-screen keyboard submitted, for a new one or a rename.
    NameLayer(String),
}

/// Actions on the settings overlay. `Select` carries its target row;
/// `Activate` and `Adjust` act on the focused one.
#[derive(Clone)]
pub enum SettingsAction {
    /// Open the overlay, seeding the draft from the live config.
    Open,
    /// Save the draft to disk, re-apply what can change live, and close.
    Close,
    /// Jump to a section. Relative switching comes through
    /// [`InputCommand::Shoulder`] instead.
    SetSection(SettingsSection),
    /// Focus row `index`.
    Select(usize),
    /// Act on the focused row: toggle a bool, cycle a choice, step a number, or
    /// open the on-screen keyboard on a text row.
    Activate,
    /// Step the focused field by a direction (-1 left, +1 right).
    Adjust(i32),
    /// Follow a link on the read-only About section: save & close the overlay, then
    /// navigate the focused tab to `url`.
    OpenLink(String),
    /// While capturing a binding (the binding list): the gesture just performed,
    /// to add to the focused action. `keyboard` tells a key combo from a gamepad
    /// gesture, whose strings can collide (e.g. `"a"`).
    CaptureBinding { gesture: String, keyboard: bool },
    /// Cancel binding capture without changing anything.
    CaptureCancel,
    /// The keyboard submitted a search engine's name or URL.
    EngineText(String),
    /// About section: query GitHub for a newer release.
    CheckUpdate,
    /// About section: download + verify + swap the available release in place.
    InstallUpdate,
    /// About section: quit so the launcher re-execs the freshly swapped binary.
    QuitForUpdate,
}

/// Actions on the modal page-prompt overlay. `ClickSlot` carries its target;
/// `Activate` and `Cancel` act on the focused slot.
#[derive(Clone)]
pub enum PromptAction {
    /// Activate the focused slot: choose or toggle an option, or
    /// press the focused dialog button.
    Activate,
    /// Dismiss the front control with its default response.
    Cancel,
    /// Focus and activate slot `index`.
    ClickSlot(usize),
}

/// Answers to the confirmation popup.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    /// Do what it asks.
    Accept,
    /// Leave it.
    Dismiss,
}

/// Actions on the startup update notice (see [`crate::overlay::update_notice`]).
#[derive(Clone)]
pub enum UpdateNoticeAction {
    /// Press the focused button.
    Activate,
    /// Press `choice` directly, as a click does.
    Choose(Choice),
    /// Dismiss, as Later does.
    Cancel,
}

/// Actions on the card over an unloaded page (see [`crate::overlay::unloaded`]).
#[derive(Clone)]
pub enum UnloadedAction {
    /// Press the focused button.
    Activate,
    /// Press `choice` directly, as a click does.
    Choose(unloaded::Choice),
}

/// Actions on the intro (see [`crate::overlay::intro`]).
#[derive(Clone)]
pub enum IntroAction {
    /// On to the next card; past the last, finish.
    Next,
    /// Back a card; from the first, skip.
    Back,
    /// Close for good, keeping what was set.
    Skip,
    /// Focus row `index` of the card.
    Select(usize),
    /// Step the focused row's value by `dx`.
    Adjust(i32),
    /// A face button as the pad reports it, before any swap.
    Face(Pad),
}

/// Actions on the Hub (Tabs / Bookmarks / History / Downloads).
/// Absolute variants carry their target; relative ones act on the focus.
#[derive(Clone)]
pub enum HubAction {
    /// Toggle the Hub open/closed.
    Open,
    Close,
    /// Jump to a specific section. Relative movement comes through
    /// [`InputCommand::Nav`] instead.
    SetSection(Section),
    /// Highlight row `index` of the active section.
    Select(usize),
    /// Open the highlighted entry and close the Hub.
    OpenSelected,
    /// Remove the highlighted entry.
    RemoveSelected,
    /// Clear all entries in the active section.
    Clear,
    OpenUrl(String),
    /// Open the finished download at this index of the list.
    OpenDownload(usize),
    /// Open the bookmark at this index of the store.
    OpenBookmark(usize),
    /// List the bookmarks by this filter.
    FilterBookmarks(Filter),
    /// Open the options of the bookmark at this index of the store.
    BookmarkOptions(usize),
    ToggleBookmark(String),
    /// Remove the entry at `index` in the active section.
    RemoveAt(usize),
    /// Switch to the tab at `index` and close the Hub.
    OpenTab(usize),
    /// Close the tab at `index`.
    CloseTab(usize),
    /// Show this stop of the tabs screen's space bar.
    ShowSpace(SpaceStop),
    /// Open a new tab and close the Hub.
    NewTab,
}

/// A *contextual* input intent: one whose effect depends on what is on screen.
/// The central router decides what each does.
#[derive(Clone)]
pub enum InputCommand {
    /// Primary action: activate the keyboard key, or click the page/toolbar.
    /// Carries the press state so page clicks get matching down/up events.
    Confirm(bool),
    /// Cancel: close the on-screen keyboard if open, else go back.
    Cancel,
    /// Toggle the on-screen keyboard, or backspace while it's open.
    ToggleOsk,
    /// Shoulder by direction (-1 left, +1 right): switch the Hub's section
    /// while it's open, otherwise navigate the page back / forward.
    Shoulder(i32),
    /// Trigger (L2 = left, R2 = right) with its press state.
    Trigger { right: bool, pressed: bool },
    /// Page zoom by ladder step (0 resets): parked while the keyboard owns
    /// the triggers, like other browser shortcuts under a takeover overlay.
    Zoom(i32),
    /// A dedicated keyboard key. Applied only while the keyboard is open.
    Osk(OskCommand),
    /// Link-hint mode: enter it (collecting the page's clickable elements)
    /// or exit if already shown. See [`crate::overlay::hints`].
    Hints,
    /// Switch the active tab by a delta, wrapping (the `tab_next` / `tab_prev`
    /// binding actions).
    CycleTab(i32),
    /// Switch the space by a delta, wrapping (`space_next` / `space_prev`).
    CycleSpace(i32),
    /// One overlay-navigation step — keyboard arrows (`nav_*` bindings) or the
    /// stick shaped by the router's threshold + auto-repeat. Acts on whichever
    /// overlay is open (Hub / OSK / link hints); a no-op with none.
    Nav(i32, i32),
    /// A discrete D-pad press edge (-1/0/1 per axis), on top of the D-pad's own
    /// contribution to the aim vector.
    DpadPress(i32, i32),
    /// A typed letter for a keyboard-driven hint round, the counterpart of the
    /// gamepad's combo symbols. Emitted only while such a round is open.
    HintKey(char),
    /// A page click with a button the Confirm intent cannot carry: that one
    /// also activates the chrome, which knows only "the pointer".
    Click {
        button: crate::event::game::input_map::ClickButton,
        pressed: bool,
    },
    /// A pad button the keyboard claimed ahead of its binding.
    OskButton(PadInput),
    /// Per-frame analog state (see [`Analog`]).
    Analog(Analog),
}

/// Per-frame analog state, all normalized to -1..=1. `aim` merges the left
/// stick and D-pad, `stick` is the stick alone (hint mode hops on it while
/// the D-pad types combos), and `scroll` is the page-scroll vector.
#[derive(Clone, Copy, Default)]
pub struct Analog {
    pub aim: (f32, f32),
    pub stick: (f32, f32),
    /// The sticks with the cursor's role, standing in for `stick` on a page.
    pub cursor: (f32, f32),
    /// Page cursor motion applied as is, without the curve `cursor` takes.
    pub cursor_uncurved: (f32, f32),
    pub scroll: (f32, f32),
    /// The right stick's full vector.
    pub right: (f32, f32),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reserved Select must not open the Hub over a game, and no
    /// shortcut resolved under Game Mode's overlays may navigate out of one.
    #[test]
    fn game_mode_drops_the_browser_vocabulary_and_keeps_its_own() {
        for command in [
            AppCommand::Hub(HubAction::Open),
            AppCommand::Settings(SettingsAction::Open),
            AppCommand::Browser(BrowserCommand::Back),
            AppCommand::ToggleBookmark,
        ] {
            assert!(!command.in_game_mode());
        }
        // The mode's own controls, and what the loop needs whatever is on screen.
        for command in [
            AppCommand::Drawer(DrawerAction::Toggle(Drawer::QuickAccess)),
            AppCommand::Drawer(DrawerAction::Activate),
            AppCommand::Input(InputCommand::Cancel),
            AppCommand::Prompt(PromptAction::Cancel),
            AppCommand::Shutdown,
            AppCommand::Persist,
            AppCommand::Resize,
        ] {
            assert!(command.in_game_mode());
        }
    }
}
