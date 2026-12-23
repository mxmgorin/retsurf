//! retsurf's bindable vocabulary and its `bindings.toml`, over [`inputbind`],
//! which holds the gesture machine, the file, capture and the editor model; this
//! supplies what it asks of a host: an [`Action`] set, the default [`Store`] and
//! a key-name resolver. The file format is in `docs/CONTROLS.md`. Keys a text
//! field claims are muted while one holds focus ([`crate::event::keyboard`]).

use crate::app::command::{AppCommand, DrawerAction, HubAction, InputCommand, SettingsAction};
use crate::browser::BrowserCommand;
use crate::config::{self, StickRole};
use crate::overlay::drawer::Drawer;
use crate::overlay::osk::OskCommand;
use inputbind::editor::{Groups, Requirement};
use inputbind::sdl::KeyNames;
use inputbind::{Action as Bindable, Bindings, PadGesture, Store};
use sdl2::keyboard::Keycode;

/// Generate [`Action`], its `bindings.toml` tokens and Controls labels, and
/// [`GROUPS`] from one table. Listing an action under a group is what makes it
/// exist: [`ALL`] flattens [`GROUPS`].
macro_rules! action_table {
    (
        $(
            $group:literal => {
                $(
                    $(#[$vmeta:meta])*
                    $variant:ident => $token:literal, $label:literal,
                )+
            }
        )+
    ) => {
        /// What a gesture does — semantic actions, mapped onto the same commands
        /// the hardcoded layout used to emit (so contextual behavior is unchanged).
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Action {
            $( $( $(#[$vmeta])* $variant, )+ )+
        }

        impl Action {
            /// The stable `bindings.toml` token.
            const fn token(self) -> &'static str {
                match self { $( $( Action::$variant => $token, )+ )+ }
            }

            /// Friendly label for the settings UI (the Controls rows).
            pub const fn label(self) -> &'static str {
                match self { $( $( Action::$variant => $label, )+ )+ }
            }
        }

        /// The Controls screen's sections, in display order (actions sort by name
        /// within each). Also the source [`ALL`] flattens; a duplicate listing is
        /// an unreachable match arm at compile time.
        pub const GROUPS: Groups<Action> = &[
            $( ($group, &[ $( Action::$variant, )+ ]), )+
        ];
    };
}

action_table! {
    "General" => {
        /// Confirm: click / select / activate. Needs both press and release edges.
        Confirm => "confirm", "Confirm",
        /// Cancel: close the open overlay, otherwise one step back.
        Cancel => "cancel", "Cancel",
        /// Open / close Quick Tabs; also closes the Hub.
        QuickTabs => "quick_tabs", "Quick Tabs",
        /// Open the settings overlay (see [`crate::overlay::settings`]).
        Settings => "settings", "Settings",
        /// Toggle the on-screen keyboard / backspace while it's open.
        Osk => "osk", "On-screen keyboard",
        /// Open / close Quick Access; also closes the Hub. Mirrored inside the
        /// mode, where the tables are bypassed, so the way in and the way out
        /// are one gesture.
        QuickAccess => "quick_access", "Quick Access",
        /// Quit immediately.
        Quit => "quit", "Quit",
    }
    "Navigation" => {
        /// Previous: Hub section to the left while the Hub is open, otherwise
        /// history back.
        Prev => "prev", "Back / prev",
        /// Next: Hub section to the right while the Hub is open, otherwise
        /// history forward.
        Next => "next", "Forward / next",
        /// Navigate the active tab to the configured home page.
        Home => "home", "Home",
        /// Type a new address (see [`AppCommand::FocusAddressBar`]).
        Address => "address", "Address bar",
        /// Toggle link-hint navigation.
        LinkHints => "link_hints", "Link hints",
        /// Overlay navigation by one step: overlay rows /
        /// sections, the OSK grid, or hint hops — whatever overlay is open. Falls
        /// through to the page when none is.
        NavUp => "nav_up", "Nav up",
        /// Overlay navigation one step down; see [`Action::NavUp`].
        NavDown => "nav_down", "Nav down",
        /// Overlay navigation one step left; see [`Action::NavUp`].
        NavLeft => "nav_left", "Nav left",
        /// Overlay navigation one step right; see [`Action::NavUp`].
        NavRight => "nav_right", "Nav right",
    }
    "Cursor & scroll" => {
        /// Move the page cursor up while held; see [`Action::motion`].
        CursorUp => "cursor_up", "Cursor up",
        CursorDown => "cursor_down", "Cursor down",
        CursorLeft => "cursor_left", "Cursor left",
        CursorRight => "cursor_right", "Cursor right",
        /// Scroll the page up while held; see [`Action::motion`].
        ScrollUp => "scroll_up", "Scroll up",
        ScrollDown => "scroll_down", "Scroll down",
        ScrollLeft => "scroll_left", "Scroll left",
        ScrollRight => "scroll_right", "Scroll right",
    }
    "Page" => {
        /// Reload the page (space while the on-screen keyboard is open).
        Reload => "reload", "Reload",
        /// Toggle reader mode on the current page.
        Reader => "reader", "Reader view",
        /// Bookmark the current page.
        Bookmark => "bookmark", "Bookmark",
        /// Step the page zoom up the ladder.
        ZoomIn => "zoom_in", "Zoom in",
        /// Step the page zoom down the ladder.
        ZoomOut => "zoom_out", "Zoom out",
        /// Return the page zoom to the config default.
        ZoomReset => "zoom_reset", "Zoom reset",
    }
    "Tabs" => {
        /// Switch to the next tab of the space (wraps around).
        TabNext => "tab_next", "Next tab",
        /// Switch to the previous tab of the space (wraps around).
        TabPrev => "tab_prev", "Previous tab",
        /// Switch to the next space's tab shown last (wraps around).
        SpaceNext => "space_next", "Next space",
        /// Switch to the previous space's tab shown last (wraps around).
        SpacePrev => "space_prev", "Previous space",
        /// Open a new tab at the home page.
        NewTab => "new_tab", "New tab",
        /// Close the focused tab; closing the last one leaves a fresh one open.
        CloseTab => "close_tab", "Close tab",
    }
}

/// Every action, flattened from [`GROUPS`] — an action missing there could
/// neither parse from `bindings.toml` nor reach the Controls screen.
const ALL: [Action; group_len()] = flatten_groups();

const fn group_len() -> usize {
    let mut n = 0;
    let mut g = 0;
    while g < GROUPS.len() {
        n += GROUPS[g].1.len();
        g += 1;
    }
    n
}

const fn flatten_groups() -> [Action; group_len()] {
    let mut out = [Action::Confirm; group_len()];
    let mut i = 0;
    let mut g = 0;
    while g < GROUPS.len() {
        let members = GROUPS[g].1;
        let mut m = 0;
        while m < members.len() {
            out[i] = members[m];
            i += 1;
            m += 1;
        }
        g += 1;
    }
    out
}

impl Bindable for Action {
    fn name(&self) -> &'static str {
        self.token()
    }

    fn parse(name: &str) -> Option<Action> {
        ALL.into_iter().find(|action| action.name() == name)
    }

    fn all() -> &'static [Action] {
        &ALL
    }

    fn display(&self) -> &'static str {
        self.label()
    }

    fn repeats(&self) -> bool {
        self.is_nav()
    }

    fn is_held(&self) -> bool {
        *self == Action::Confirm || self.motion().is_some()
    }

    fn needs_press_edge(&self) -> bool {
        self.is_held() || self.is_nav()
    }
}

impl Action {
    /// Whether this is an overlay-navigation step (see [`Action::NavUp`]):
    /// these fire only while an overlay is open (otherwise the key goes to the
    /// page) and, unlike other shortcuts, auto-repeat while held.
    pub fn is_nav(self) -> bool {
        matches!(
            self,
            Action::NavUp | Action::NavDown | Action::NavLeft | Action::NavRight
        )
    }

    /// Whether this still fires while the settings overlay holds focus: its own
    /// navigation and the ways out, not what acts on the screen it covers.
    /// Exhaustive, so a new action must place itself.
    pub fn fires_in_settings(self) -> bool {
        match self {
            Action::Confirm
            | Action::Cancel
            | Action::Settings
            | Action::Osk
            | Action::Quit
            | Action::Prev
            | Action::Next
            | Action::NavUp
            | Action::NavDown
            | Action::NavLeft
            | Action::NavRight => true,
            // Held inside the gamepad, never a command.
            Action::CursorUp
            | Action::CursorDown
            | Action::CursorLeft
            | Action::CursorRight
            | Action::ScrollUp
            | Action::ScrollDown
            | Action::ScrollLeft
            | Action::ScrollRight => true,
            Action::QuickTabs
            | Action::QuickAccess
            | Action::Home
            | Action::Address
            | Action::LinkHints
            | Action::Reload
            | Action::Reader
            | Action::Bookmark
            | Action::ZoomIn
            | Action::ZoomOut
            | Action::ZoomReset
            | Action::TabNext
            | Action::TabPrev
            | Action::SpaceNext
            | Action::SpacePrev
            | Action::NewTab
            | Action::CloseTab => false,
        }
    }

    /// The role a cursor or scroll action plays on a page and the direction it
    /// pushes, `y` positive downward; `None` for any other action.
    pub fn motion(self) -> Option<(StickRole, (f32, f32))> {
        let (cursor, scroll) = (StickRole::Cursor, StickRole::Scroll);
        Some(match self {
            Action::CursorUp => (cursor, (0.0, -1.0)),
            Action::CursorDown => (cursor, (0.0, 1.0)),
            Action::CursorLeft => (cursor, (-1.0, 0.0)),
            Action::CursorRight => (cursor, (1.0, 0.0)),
            Action::ScrollUp => (scroll, (0.0, -1.0)),
            Action::ScrollDown => (scroll, (0.0, 1.0)),
            Action::ScrollLeft => (scroll, (-1.0, 0.0)),
            Action::ScrollRight => (scroll, (1.0, 0.0)),
            _ => return None,
        })
    }

    /// For the key path, which has no gesture machine to pair the edges: a held
    /// action sends both at once.
    pub fn push_tap(self, commands: &mut Vec<AppCommand>) {
        commands.extend(self.command(true));
        if self.is_held() {
            commands.extend(self.command(false));
        }
    }

    /// The command a gesture emits. `pressed` matters only for [`Action::Confirm`]
    /// (the press/release edges of a click); everything else fires once.
    pub fn command(self, pressed: bool) -> Option<AppCommand> {
        Some(match self {
            Action::Confirm => AppCommand::Input(InputCommand::Confirm(pressed)),
            Action::Cancel => AppCommand::Input(InputCommand::Cancel),
            Action::Osk => AppCommand::Input(InputCommand::ToggleOsk),
            // Through the contextual OSK-space intent: space while the keyboard
            // is open, reload otherwise — what the hardcoded Y button did.
            Action::Reload => AppCommand::Input(InputCommand::Osk(OskCommand::Space)),
            Action::Prev => AppCommand::Input(InputCommand::Shoulder(-1)),
            Action::Next => AppCommand::Input(InputCommand::Shoulder(1)),
            Action::LinkHints => AppCommand::Input(InputCommand::Hints),
            Action::Bookmark => AppCommand::ToggleBookmark,
            Action::Home => AppCommand::Browser(BrowserCommand::Home),
            Action::Address => AppCommand::FocusAddressBar,
            Action::Reader => AppCommand::Browser(BrowserCommand::Reader),
            Action::QuickTabs => AppCommand::Drawer(DrawerAction::Toggle(Drawer::QuickTabs)),
            Action::Settings => AppCommand::Settings(SettingsAction::Open),
            Action::Quit => AppCommand::Shutdown,
            Action::QuickAccess => AppCommand::Drawer(DrawerAction::Toggle(Drawer::QuickAccess)),
            Action::TabNext => AppCommand::Input(InputCommand::CycleTab(1)),
            Action::TabPrev => AppCommand::Input(InputCommand::CycleTab(-1)),
            Action::SpaceNext => AppCommand::Input(InputCommand::CycleSpace(1)),
            Action::SpacePrev => AppCommand::Input(InputCommand::CycleSpace(-1)),
            Action::NewTab => AppCommand::Hub(HubAction::NewTab),
            Action::CloseTab => AppCommand::CloseTab,
            Action::ZoomIn => AppCommand::Input(InputCommand::Zoom(1)),
            Action::ZoomOut => AppCommand::Input(InputCommand::Zoom(-1)),
            Action::ZoomReset => AppCommand::Input(InputCommand::Zoom(0)),
            Action::NavUp => AppCommand::Input(InputCommand::Nav(0, -1)),
            Action::NavDown => AppCommand::Input(InputCommand::Nav(0, 1)),
            Action::NavLeft => AppCommand::Input(InputCommand::Nav(-1, 0)),
            Action::NavRight => AppCommand::Input(InputCommand::Nav(1, 0)),
            // Held in the gamepad's analog state, never routed.
            Action::CursorUp
            | Action::CursorDown
            | Action::CursorLeft
            | Action::CursorRight
            | Action::ScrollUp
            | Action::ScrollDown
            | Action::ScrollLeft
            | Action::ScrollRight => return None,
        })
    }
}

/// What the pad must keep, whatever else is rebound: a handheld has no keyboard
/// or mouse, so losing these strands the user on the screen that took them away.
pub const REQUIRED: &[Requirement<Action>] = &[
    ("Confirm", &[Action::Confirm]),
    ("Cancel", &[Action::Cancel]),
    // Quick Access carries a Settings row, so either way reaches it.
    ("Opening settings", &[Action::Settings, Action::QuickAccess]),
];

/// Per-surface override tables (`[surface.<name>]`). None: the router is what
/// makes an action contextual, so a binding means the same thing everywhere.
pub const SURFACES: &[&str] = &[];

/// The stock layout. Chords are ordered and a two-shoulder squeeze is not, so
/// both orders are bound — which also defers both pads, as the old chord did.
fn default_gamepad_bindings() -> inputbind::Table {
    [
        ("a", Action::Confirm),
        ("b", Action::Cancel),
        ("x", Action::Osk),
        ("y", Action::LinkHints),
        ("l1", Action::Prev),
        ("r1", Action::Next),
        // These defer their taps to release; back/forward survive that fine.
        ("hold:l1", Action::Home),
        ("hold:r1", Action::Reload),
        // Zoom is stepped several times in a row, so it wants a tap rather than a
        // hold; the triggers are the pair free of a navigation meaning.
        ("l2", Action::ZoomOut),
        ("r2", Action::ZoomIn),
        // A two-trigger squeeze is not ordered, so both orders are bound.
        ("l2+r2", Action::ZoomReset),
        ("r2+l2", Action::ZoomReset),
        ("l3", Action::LinkHints),
        // Held inside the mode, where these tables are bypassed, so rebinding it
        // moves the way out with it; the game keeps Start's tap.
        ("start", Action::QuickAccess),
        // X's hold stays with typing.
        ("hold:x", Action::Address),
        ("hold:y", Action::Bookmark),
        // Defers: Quick Tabs opens on release.
        ("select", Action::QuickTabs),
        ("select+l1", Action::TabPrev),
        ("select+r1", Action::TabNext),
        ("select+l2", Action::SpacePrev),
        ("select+r2", Action::SpaceNext),
        ("start+l1", Action::CloseTab),
        ("start+r1", Action::NewTab),
        // A two-button squeeze is not ordered, so both orders are bound.
        ("select+start", Action::Quit),
        ("start+select", Action::Quit),
    ]
    .into_iter()
    .map(|(gesture, action)| (gesture.to_string(), action.name().to_string()))
    .collect()
}

/// The stock keyboard shortcuts: one key per action. Ctrl on the same key serves
/// the actions wanted mid-typing and alone carries the destructive ones; function
/// keys double the frequent ones.
fn default_keyboard_bindings() -> inputbind::Table {
    [
        ("f", Action::LinkHints),
        ("f7", Action::LinkHints),
        ("[", Action::Prev),
        ("]", Action::Next),
        ("h", Action::ScrollLeft),
        ("j", Action::ScrollDown),
        ("k", Action::ScrollUp),
        ("l", Action::ScrollRight),
        ("shift+up", Action::CursorUp),
        ("shift+down", Action::CursorDown),
        ("shift+left", Action::CursorLeft),
        ("shift+right", Action::CursorRight),
        ("shift+k", Action::CursorUp),
        ("shift+j", Action::CursorDown),
        ("shift+h", Action::CursorLeft),
        ("shift+l", Action::CursorRight),
        // Clicks at the cursor; plain Enter stays the page's.
        ("shift+enter", Action::Confirm),
        ("r", Action::Reload),
        ("ctrl+r", Action::Reload),
        ("f5", Action::Reload),
        ("o", Action::Address),
        ("ctrl+o", Action::Address),
        ("f6", Action::Address),
        ("t", Action::NewTab),
        ("ctrl+t", Action::NewTab),
        // Ctrl only: a plain key is one a game outside Game Mode may press.
        ("ctrl+x", Action::CloseTab),
        ("ctrl+f4", Action::CloseTab),
        ("shift+]", Action::TabNext),
        ("shift+[", Action::TabPrev),
        ("alt+]", Action::SpaceNext),
        ("alt+[", Action::SpacePrev),
        ("shift+t", Action::QuickTabs),
        ("f2", Action::QuickTabs),
        ("shift+;", Action::QuickAccess),
        // The way out of Game Mode, where the keys that type go to the game.
        ("f10", Action::QuickAccess),
        // The same on a keyboard without function keys.
        ("shift+backspace", Action::QuickAccess),
        // `b`: Home is the bookmark grid.
        ("b", Action::Home),
        ("f4", Action::Home),
        ("shift+m", Action::Bookmark),
        ("f8", Action::Bookmark),
        ("shift+r", Action::Reader),
        ("f9", Action::Reader),
        ("=", Action::ZoomIn),
        ("ctrl+=", Action::ZoomIn),
        ("-", Action::ZoomOut),
        ("ctrl+-", Action::ZoomOut),
        ("0", Action::ZoomReset),
        ("ctrl+0", Action::ZoomReset),
        (",", Action::Settings),
        ("ctrl+,", Action::Settings),
        ("ctrl+q", Action::Quit),
        ("up", Action::NavUp),
        ("down", Action::NavDown),
        ("left", Action::NavLeft),
        ("right", Action::NavRight),
    ]
    .into_iter()
    .map(|(gesture, action)| (gesture.to_string(), action.name().to_string()))
    .collect()
}

pub fn default_store() -> Store {
    Store {
        gamepad: default_gamepad_bindings(),
        keyboard: default_keyboard_bindings(),
        surface: Default::default(),
    }
}

fn bindings_path() -> String {
    format!("{}bindings.toml", config::data_dir())
}

/// Load `bindings.toml`, writing the defaults as a template on first run and
/// merging in the ones an older file predates (see [`merge_missing_defaults`]).
pub fn load_store() -> Store {
    let mut store = Store::load(bindings_path(), default_store);
    merge_missing_defaults(&mut store);
    store
}

/// Give back the default gestures of an action with no binding at all in that
/// device's table: the file is written only when absent, so an action added after
/// a user's first run would otherwise ship unreachable.
fn merge_missing_defaults(store: &mut Store) {
    for (table, defaults) in [
        (&mut store.gamepad, default_gamepad_bindings()),
        (&mut store.keyboard, default_keyboard_bindings()),
    ] {
        // Snapshot first, so every gesture of an unbound action comes back
        // together — the first insertion would otherwise hide the rest.
        let bound: Vec<String> = table.values().cloned().collect();
        let missing: Vec<(String, String)> = defaults
            .into_iter()
            .filter(|(gesture, action)| !table.contains_key(gesture) && !bound.contains(action))
            .collect();
        for (gesture, action) in missing {
            log::info!("bindings: `{action}` had nothing bound; restoring `{gesture}`");
            table.insert(gesture, action);
        }
    }
}

/// Write an edited store back (the settings overlay saving on close).
pub fn save(store: &Store) {
    store.save(bindings_path());
}

/// Parse a store into the runtime tables; `keys` resolves the `[keyboard]`
/// table's names to codes.
pub fn build(store: &Store, keys: &KeyNames) -> Bindings<Action> {
    Bindings::new(store, SURFACES, |name| keys.code(name))
}

/// The keyboard gestures `action` answers to in Game Mode, as the file spells
/// them — for naming a way out on screen rather than assuming one. Read on
/// demand: [`Bindings`] holds no text, and the file is 7 KB for a handful of words.
pub fn game_mode_key_gestures(action: Action) -> Vec<String> {
    let names = super::key_names();
    let mut gestures: Vec<String> = load_store()
        .keyboard
        .into_iter()
        .filter(|(text, name)| name.as_str() == action.name() && fires_in_game_mode(text, &names))
        .map(|(gesture, _)| gesture)
        .collect();
    gestures.sort_by_key(|text| naming_rank(text, &names));
    gestures
}

/// A key gesture, as the file spells it, as SDL's key and its modifiers; `None`
/// for one SDL cannot resolve.
fn resolve(text: &str, names: &KeyNames) -> Option<(Keycode, inputbind::Mods)> {
    let gesture = inputbind::KeyGesture::parse(text)?;
    let code = names.code(&gesture.name)?;
    Keycode::from_i32(code as i32).map(|kc| (kc, gesture.mods))
}

/// Whether a key gesture, as the file spells it, still reaches the browser in
/// Game Mode; `false` for one SDL cannot resolve.
fn fires_in_game_mode(text: &str, names: &KeyNames) -> bool {
    resolve(text, names).is_some_and(|(kc, mods)| super::keyboard::reaches_out_of_game(kc, mods))
}

/// A key gesture's rank as the one named on screen, lowest first: function keys,
/// which a compact keyboard lacks, rank last, then keys Game Mode keeps.
fn naming_rank(text: &str, names: &KeyNames) -> (bool, bool) {
    let function_key =
        resolve(text, names).is_some_and(|(kc, _)| super::keyboard::is_function_key(kc));
    (function_key, !fires_in_game_mode(text, names))
}

/// The keyboard gesture `action` answers to in `store` that best serves as the
/// one named on screen, as the file spells it; `None` where nothing binds it.
pub fn key_gesture(store: &Store, action: Action, names: &KeyNames) -> Option<String> {
    store
        .keyboard
        .iter()
        .filter(|(_, name)| name.as_str() == action.name())
        .min_by_key(|(gesture, _)| naming_rank(gesture, names))
        .map(|(gesture, _)| gesture.clone())
}

/// The pad gesture `action` answers to, parsed from the file. `None` where
/// nothing binds it; the first wins where two do, and a spelling the pad machine
/// cannot parse is skipped rather than taken as the answer.
pub fn pad_gesture(store: &Store, action: Action) -> Option<PadGesture> {
    pad_gestures(store, action).next()
}

/// Every pad gesture `action` answers to, parsed from the file; a spelling the
/// pad machine cannot parse is skipped.
pub fn pad_gestures(store: &Store, action: Action) -> impl Iterator<Item = PadGesture> + '_ {
    store
        .gamepad
        .iter()
        .filter(move |(_, name)| name.as_str() == action.name())
        .filter_map(|(gesture, _)| PadGesture::parse(gesture))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_is_listed_in_exactly_one_group() {
        for action in ALL {
            let groups: Vec<&str> = GROUPS
                .iter()
                .filter(|(_, members)| members.contains(&action))
                .map(|(name, _)| *name)
                .collect();
            assert_eq!(
                groups.len(),
                1,
                "`{}` is in {groups:?}, not exactly one group",
                action.name()
            );
        }
    }

    #[test]
    fn every_action_round_trips_through_its_config_name() {
        for action in ALL {
            assert_eq!(Action::parse(action.name()), Some(action));
        }
        assert_eq!(Action::parse("fly"), None);
        // `none` is the store's unbound sentinel, never an action.
        assert_eq!(Action::parse(inputbind::UNBOUND), None);
    }

    /// The cursor and scroll actions pair their edges, route nowhere and ship
    /// unbound on the pad, whose sticks already move both.
    #[test]
    fn the_motion_actions_are_held_and_off_the_pad() {
        let motions: Vec<Action> = ALL.into_iter().filter(|a| a.motion().is_some()).collect();
        assert_eq!(motions.len(), 8);
        let store = default_store();
        for action in motions {
            assert!(
                action.is_held() && action.command(true).is_none(),
                "{action:?}"
            );
            assert!(
                !store.gamepad.values().any(|name| name == action.name()),
                "{action:?}"
            );
        }
    }

    /// A gesture the tables would drop at load must fail here, not on-device.
    #[test]
    fn the_default_gamepad_layout_survives_the_gesture_rules() {
        let store = default_store();
        // A stub resolver: only the gamepad table is under test.
        let bindings = Bindings::new(&store, SURFACES, |name| name.bytes().next().map(u32::from));
        for (text, name) in &store.gamepad {
            let gesture = inputbind::PadGesture::parse(text)
                .unwrap_or_else(|| panic!("`{text}` is not a gesture"));
            let action = Action::parse(name).unwrap_or_else(|| panic!("`{name}` is not an action"));
            let bound = match gesture {
                inputbind::PadGesture::Tap(pad) => bindings.tap(pad, None),
                inputbind::PadGesture::Hold(pad) => bindings.hold(pad),
                inputbind::PadGesture::Chord(a, b) => bindings.chord(a, b),
            };
            assert_eq!(bound, Some(action), "`{text}` was dropped at load");
        }
    }

    #[test]
    fn the_defaults_meet_every_requirement() {
        assert!(inputbind::editor::meets_every_requirement(
            &default_store().gamepad,
            REQUIRED
        ));
    }

    /// An unknown key name is only logged, so a typo would ship as a dead shortcut.
    #[test]
    fn every_default_key_gesture_resolves_through_sdl() {
        let names = crate::event::test_key_names();
        let store = default_store();
        let bindings = build(&store, names);
        for (text, name) in &store.keyboard {
            let gesture = inputbind::KeyGesture::parse(text)
                .unwrap_or_else(|| panic!("`{text}` is not a key gesture"));
            let code = names
                .code(&gesture.name)
                .unwrap_or_else(|| panic!("SDL has no key `{}` (`{text}`)", gesture.name));
            let action = Action::parse(name).unwrap_or_else(|| panic!("`{name}` is not an action"));
            assert_eq!(bindings.key(code, gesture.mods), Some(action), "`{text}`");
        }
    }

    /// Inside Game Mode the keys that type go to the game, so the way out needs
    /// a default key that does not.
    #[test]
    fn a_quick_access_key_fires_in_game_mode() {
        let names = crate::event::test_key_names();
        let store = default_store();
        let way_out = store.keyboard.iter().any(|(text, name)| {
            Action::parse(name) == Some(Action::QuickAccess) && fires_in_game_mode(text, names)
        });
        assert!(
            way_out,
            "no default quick_access key reaches out of Game Mode"
        );
    }

    /// The key named for the way out is one a keyboard without function keys has
    /// and Game Mode lets through.
    #[test]
    fn the_quick_access_key_named_works_everywhere() {
        let names = crate::event::test_key_names();
        assert_eq!(
            key_gesture(&default_store(), Action::QuickAccess, names).as_deref(),
            Some("shift+backspace")
        );
        assert_eq!(
            key_gesture(&default_store(), Action::QuickTabs, names).as_deref(),
            Some("shift+t")
        );
    }

    /// The case this exists for: a file written before `quick_access` existed. It
    /// is unreachable on both devices until the defaults are merged back.
    #[test]
    fn an_action_the_file_predates_gets_its_defaults_back() {
        let mut store = default_store();
        store.gamepad.retain(|_, name| name != "quick_access");
        store.keyboard.retain(|_, name| name != "quick_access");
        merge_missing_defaults(&mut store);
        assert_eq!(store, default_store());
    }

    /// A rebound action is not missing, so the user's choice survives — and the
    /// *other* device still gets its default, which is how one file can be half
    /// upgraded (measured on a real one, 2026-09-15).
    #[test]
    fn a_rebound_action_is_left_alone_device_by_device() {
        let mut store = default_store();
        store.keyboard.retain(|_, name| name != "quick_access");
        store
            .keyboard
            .insert("ctrl+g".into(), "quick_access".into());
        store.gamepad.retain(|_, name| name != "quick_access");
        merge_missing_defaults(&mut store);
        assert_eq!(
            store.keyboard.get("ctrl+g").map(String::as_str),
            Some("quick_access")
        );
        assert_eq!(store.keyboard.get("f10"), None);
        assert_eq!(
            store.gamepad.get("start").map(String::as_str),
            Some("quick_access")
        );
    }

    /// A gesture the file already spells is the user's, whatever it names — the
    /// merge may never take one back.
    #[test]
    fn a_taken_gesture_is_never_reclaimed() {
        let mut store = default_store();
        store.gamepad.retain(|_, name| name != "quick_access");
        store.gamepad.insert("start".into(), "reader".into());
        merge_missing_defaults(&mut store);
        assert_eq!(
            store.gamepad.get("start").map(String::as_str),
            Some("reader")
        );
    }

    /// Merging the stock file changes nothing, so it cannot churn on launch.
    #[test]
    fn merging_the_defaults_is_a_no_op() {
        let mut store = default_store();
        merge_missing_defaults(&mut store);
        assert_eq!(store, default_store());
    }

    /// A key reaches an action through its command or, for a motion, by holding
    /// it; an action with neither would do nothing from a key.
    #[test]
    fn no_default_keyboard_binding_is_a_no_op() {
        for (text, name) in &default_store().keyboard {
            let action = Action::parse(name).unwrap_or_else(|| panic!("`{name}` is not an action"));
            assert!(
                action.command(true).is_some() || action.motion().is_some(),
                "`{text}` is bound to `{name}`, which does nothing from a key"
            );
        }
    }
}
