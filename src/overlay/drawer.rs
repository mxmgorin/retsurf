//! State of the edge drawers: Quick Access, everything within reach of what is
//! shown, and Quick Tabs, the open tabs. A drawer lists tables of rows; a row
//! with nothing to do over what is shown drops out, and so does a section left
//! empty. Quick Access holds every section's rows in one list and shows one
//! section at a time. A drawer may open with its crown, actions on the shown
//! tab side by side on one line, and its head, rows that stay over whichever
//! section is shown, and ends in its tail, rows pinned under the list, and its
//! foot: actions on the whole drawer, side by side on one line under it. The
//! crown's and the head's rows come before every section's, the tail's and the
//! foot's after. Quick rows are
//! [`crate::overlay::settings`] rows flagged `quick`, applied as they step.
//! [`crate::app`] drives the drawers and [`crate::ui`] renders them.

use crate::browser::{HOME_URL, PageValue, PageValues, SpaceId, TabMode};
use crate::config::AppConfig;
use crate::event::bindings::Action;
use crate::overlay::settings::{self, Kind, Settings};
use crate::overlay::tab_list::{NEW_SPACE, NEW_TAB, has_room, shows_bar};

/// Which drawer is up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drawer {
    /// Everything within reach of the page, the game or Home, at the right edge.
    QuickAccess,
    /// The open tabs, at the left edge.
    QuickTabs,
}

impl Drawer {
    pub fn name(self) -> &'static str {
        match self {
            Drawer::QuickAccess => "Quick Access",
            Drawer::QuickTabs => "Quick Tabs",
        }
    }

    /// Its crown's rows, left to right.
    fn crown(self) -> &'static [Entry] {
        match self {
            Drawer::QuickAccess => &[],
            Drawer::QuickTabs => &[
                Entry::Run(Action::Home),
                Entry::Back,
                Entry::Forward,
                Entry::Reload,
            ],
        }
    }

    /// Its head's rows, top to bottom.
    fn head(self) -> &'static [Entry] {
        match self {
            Drawer::QuickAccess => &[],
            Drawer::QuickTabs => &[Entry::Run(Action::Address)],
        }
    }

    /// Its tail's rows, side by side.
    fn tail(self) -> &'static [Entry] {
        match self {
            Drawer::QuickAccess => &[],
            Drawer::QuickTabs => &[Entry::NewTab, Entry::NewSpace],
        }
    }

    /// Its foot's rows, left to right.
    fn foot(self) -> &'static [Entry] {
        match self {
            Drawer::QuickAccess => &[Entry::Settings, Entry::Quit],
            Drawer::QuickTabs => &[Entry::Activity, Entry::AllTabs],
        }
    }
}

/// A row of a bookmark's options.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptionsRow {
    /// Step how it opens.
    LaunchAs,
    /// Whether its site's articles open in reader view; not for a game.
    Reader,
    Rename,
    /// Its tags, shown; the row lists every tag in place of the options.
    Tags,
    /// One place earlier in the manual order.
    MoveLeft,
    /// One place later in the manual order.
    MoveRight,
    Remove,
}

/// What the keyboard types for a bookmark's options.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptionsText {
    Name,
    /// Tags to put on it, comma-separated.
    NewTag,
    /// A new spelling of the tag offered at this place in the list of tags.
    Tag(usize),
}

impl OptionsText {
    /// The row that asks for it.
    pub fn entry(self) -> Entry {
        match self {
            OptionsText::Name => Entry::Options(OptionsRow::Rename),
            OptionsText::NewTag => Entry::NewTag,
            OptionsText::Tag(at) => Entry::Tag(at),
        }
    }

    /// What its field shows while empty.
    pub fn hint(self) -> &'static str {
        match self {
            OptionsText::Name => "Name",
            OptionsText::NewTag | OptionsText::Tag(_) => "Tag name",
        }
    }
}

/// The Home tile whose rows Quick Access opens on.
pub struct HomeTile {
    pub id: String,
    /// Whether the grid is in the manual order, which alone the moves act on.
    pub manual: bool,
    /// Whether it opens as a game, which has no reader view.
    pub game: bool,
    /// The tags its list of tags offers, in row order.
    pub tags: Vec<String>,
}

/// The bookmark whose settings apply to the tab a drawer opens over.
#[derive(Clone, Copy)]
pub struct SiteHead<'a> {
    pub id: &'a str,
    /// Its shown name; empty for one since removed.
    pub name: &'a str,
    /// The global values its own stand in for.
    pub global: &'a AppConfig,
    /// How many settings it holds as its own: what Reset drops.
    pub overrides: usize,
}

/// The bookmark the options rows act on.
struct OptionsBookmark {
    id: String,
    /// The text being typed, and for what.
    naming: Option<(OptionsText, String)>,
    /// The tags its list of tags offers, in row order.
    tags: Vec<String>,
}

/// A list a row opened in place of its section's rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Nesting {
    /// The section it shows in.
    pub section: DrawerSection,
    /// The row that opened it, focused again once it closes.
    pub from: Entry,
}

/// A nested list with the rows it stands in for.
struct Nested {
    nesting: Nesting,
    /// The section's own rows, put aside while it shows.
    kept: Vec<Row>,
}

/// What a drawer opens over: a tab in its mode, or Home.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Over {
    Tab(TabMode),
    Home,
}

/// What a quick row sets: a page in the browser (or its reader view), Game
/// Mode, any tab, or Home.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modes {
    Browser,
    Game,
    /// A page and a game alike.
    Tab,
    Home,
}

impl Modes {
    /// Whether a quick row setting this shows over `over`.
    pub fn includes(self, over: Over) -> bool {
        match self {
            Modes::Browser => matches!(over, Over::Tab(mode) if mode != TabMode::Game),
            Modes::Game => over == Over::Tab(TabMode::Game),
            Modes::Tab => matches!(over, Over::Tab(_)),
            Modes::Home => over == Over::Home,
        }
    }
}

/// A section of Quick Access: the rows its list shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccessSection {
    /// What acts on the shown tab: the way in or out of Game Mode, and out of
    /// a launched bookmark.
    Tab,
    /// How the page shows and loads.
    Page,
    /// What sets Game Mode.
    Game,
    /// A Home tile's options, or the tags its bookmark may carry.
    Bookmark,
    /// How Home shows its bookmarks.
    Home,
}

/// Quick Access's sections over a page, in the section bar's order.
const OVER_PAGE: &[AccessSection] = &[AccessSection::Tab, AccessSection::Page];

/// Its sections over a game, in the section bar's order.
const OVER_GAME: &[AccessSection] = &[AccessSection::Tab, AccessSection::Game];

/// Its sections over Home, in the section bar's order, after a focused tile's.
const OVER_HOME: &[AccessSection] = &[AccessSection::Home];

impl AccessSection {
    pub fn label(self) -> &'static str {
        match self {
            AccessSection::Tab => "Tab",
            AccessSection::Page => "Page",
            AccessSection::Game => "Game",
            AccessSection::Bookmark => "Tile",
            AccessSection::Home => "Home",
        }
    }

    fn layout(self) -> Layout {
        match self {
            AccessSection::Tab => ACCESS_TAB,
            AccessSection::Page => ACCESS_PAGE,
            AccessSection::Game => ACCESS_GAME,
            AccessSection::Bookmark => &[OPTIONS],
            AccessSection::Home => ACCESS_HOME,
        }
    }
}

/// One row of the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entry {
    /// Turn Game Mode on.
    Enter,
    /// A settings row flagged `quick`, by its index in the settings table.
    Quick(usize),
    /// Run a bindable action, as its gesture would.
    Run(Action),
    /// Open the Hub on Activity: the history and the downloads.
    Activity,
    /// The input map Game Mode runs.
    InputMap,
    /// Summon the on-screen keyboard; it types into the page.
    Osk,
    /// Open the settings screen, on the section the mode suggests.
    Settings,
    /// One page back in the tab's history.
    Back,
    /// One page forward in the tab's history.
    Forward,
    /// Reload the page; over a game, on a second press.
    Reload,
    /// Turn Game Mode off.
    Exit,
    /// Stop running the tab's bookmark and go back to Home.
    Leave,
    /// Drop the shown site's setting overrides, on a second press.
    ResetSite,
    /// Close retsurf, on a second press (see [`Drawers::confirm`]).
    Quit,
    /// A row of a bookmark's options.
    Options(OptionsRow),
    /// A tag the list of tags offers, by its place there; its switch says
    /// whether the bookmark carries it.
    Tag(usize),
    /// Type tags to put on the bookmark.
    NewTag,
    /// An open tab, by its index: A shows it, X closes it.
    Tab(usize),
    /// Open a tab on Home.
    NewTab,
    /// Open the tabs screen, from a foot button with no label.
    AllTabs,
    /// Open a tab in a new space past the last.
    NewSpace,
}

/// A table row: an entry, an entry only over what a [`Modes`] includes, a
/// `quick` settings row by its quick label, the remaining `quick` rows of a
/// [`Modes`], or the tabs Quick Tabs lists.
#[derive(Clone, Copy)]
enum Slot {
    Row(Entry),
    RowOver(Modes, Entry),
    Quick(&'static str),
    QuickRows(Modes),
    Tabs,
}

/// A drawer's table: runs of slots, a rule drawn between one and the next.
type Layout = &'static [&'static [Slot]];

const ACCESS_TAB: Layout = &[&[
    // Quick Tabs' crown holds it, and Quick Tabs does not open over a game.
    Slot::RowOver(Modes::Game, Entry::Reload),
    Slot::Row(Entry::Run(Action::Bookmark)),
    Slot::Row(Entry::Osk),
    Slot::Row(Entry::Enter),
    Slot::Row(Entry::Exit),
    Slot::Row(Entry::Leave),
]];

const ACCESS_PAGE: Layout = &[&[
    Slot::Row(Entry::Run(Action::Reader)),
    Slot::Quick("Page theme"),
    Slot::Quick("Zoom"),
    Slot::Quick("Font size"),
    Slot::Quick("User agent"),
    Slot::Quick("Ad blocker"),
    Slot::Quick(settings::JS_PRESET),
    Slot::QuickRows(Modes::Browser),
]];

const ACCESS_GAME: Layout = &[&[
    Slot::Quick("Scaling"),
    Slot::Quick("Shader"),
    Slot::Quick("Shader resolution"),
    Slot::Quick("Cursor"),
    Slot::Quick(settings::JS_PRESET),
    Slot::QuickRows(Modes::Game),
    Slot::Row(Entry::InputMap),
]];

const ACCESS_HOME: Layout = &[&[Slot::QuickRows(Modes::Home), Slot::Row(Entry::Leave)]];

const QUICK_TABS: Layout = &[&[Slot::Tabs]];

/// A bookmark's options; the moves show only where the order is the manual one.
const OPTIONS: &[Slot] = &[
    Slot::Row(Entry::Options(OptionsRow::LaunchAs)),
    Slot::Row(Entry::Options(OptionsRow::Reader)),
    Slot::Row(Entry::Options(OptionsRow::Rename)),
    Slot::Row(Entry::Options(OptionsRow::Tags)),
    Slot::Row(Entry::Options(OptionsRow::MoveLeft)),
    Slot::Row(Entry::Options(OptionsRow::MoveRight)),
    Slot::Row(Entry::Options(OptionsRow::Remove)),
];

impl Entry {
    /// The row's label. No trailing ellipsis: that marks a row which asks for
    /// something before it acts.
    pub fn label(self) -> &'static str {
        match self {
            Entry::Enter => "Enter game mode",
            Entry::Quick(i) => Settings::fields()[i].quick_label(),
            Entry::Run(Action::Reader) => "Reader view",
            Entry::Run(Action::Address) => "Search or address...",
            Entry::Run(action) => action.label(),
            Entry::Activity => "Activity",
            Entry::InputMap => "Input map",
            // Not "Keyboard": a map has a `[keyboard]` table of physical keys.
            Entry::Osk => "On-screen keyboard",
            Entry::Settings => "Settings",
            Entry::Back => "Back",
            Entry::Forward => "Forward",
            Entry::Reload => "Reload",
            Entry::Exit => "Exit game mode",
            Entry::Leave => "Close",
            Entry::ResetSite => "Reset site settings",
            Entry::Quit => "Quit",
            Entry::Options(OptionsRow::LaunchAs) => "Launch as",
            Entry::Options(OptionsRow::Reader) => "Reader view",
            Entry::Options(OptionsRow::Rename) => "Rename...",
            Entry::Options(OptionsRow::Tags) => "Tags",
            Entry::Options(OptionsRow::MoveLeft) => "Move left",
            Entry::Options(OptionsRow::MoveRight) => "Move right",
            Entry::Options(OptionsRow::Remove) => "Remove",
            Entry::Tag(_) => "Tag",
            Entry::NewTag => "New tag...",
            Entry::Tab(_) => "Tab",
            Entry::NewTab => NEW_TAB,
            Entry::NewSpace => NEW_SPACE,
            Entry::AllTabs => "All tabs",
        }
    }

    /// Whether A opens a screen or a section of the row's own.
    pub fn opens(self) -> bool {
        matches!(
            self,
            Entry::InputMap | Entry::Settings | Entry::Options(OptionsRow::Tags)
        )
    }

    /// Whether the row takes away what cannot be got back.
    pub fn destructive(self) -> bool {
        matches!(
            self,
            Entry::ResetSite | Entry::Quit | Entry::Options(OptionsRow::Remove)
        )
    }

    /// What A does on the row, unarmed.
    fn press(self) -> Press {
        match self {
            Entry::Settings => Press::Settings,
            _ if self.opens() => Press::Open,
            Entry::Quick(i) if matches!(Settings::fields()[i].kind, Kind::Bool { .. }) => {
                Press::Toggle
            }
            Entry::Run(Action::Reader) | Entry::Options(OptionsRow::Reader) | Entry::Tag(_) => {
                Press::Toggle
            }
            Entry::Quick(_) | Entry::Options(OptionsRow::LaunchAs) => Press::Next,
            Entry::Options(OptionsRow::Rename) => Press::Edit,
            Entry::Run(Action::Address) | Entry::NewTag => Press::Type,
            Entry::Tab(_) => Press::Show,
            Entry::NewTab => Press::NewTab,
            Entry::AllTabs => Press::AllTabs,
            Entry::Run(Action::Home) => Press::Home,
            Entry::Back => Press::Back,
            Entry::Forward => Press::Forward,
            Entry::Reload => Press::Reload,
            Entry::Activity => Press::Activity,
            Entry::NewSpace => Press::NewSpace,
            Entry::Quit => Press::Quit,
            _ => Press::Select,
        }
    }

    /// Whether the row has anything to do `over` what is on screen, with a
    /// bookmark `launched` or not.
    fn applies(self, over: Over, launched: bool) -> bool {
        let page = matches!(over, Over::Tab(mode) if mode != TabMode::Game);
        let game = over == Over::Tab(TabMode::Game);
        match self {
            Entry::Run(Action::Home) => page,
            // The Hub would leave the game.
            Entry::Activity | Entry::AllTabs => !game,
            // Leaving the game's page would leave the game.
            Entry::Back | Entry::Forward => !game,
            Entry::Enter | Entry::Run(Action::Reader) => page,
            Entry::Osk => game,
            // A launched game's way out is its bookmark's.
            Entry::Exit => game && !launched,
            Entry::Leave => launched,
            _ => true,
        }
    }

    /// Whether Left/Right step the row's value.
    pub fn steps(self) -> bool {
        matches!(
            self,
            Entry::Quick(_)
                | Entry::InputMap
                | Entry::Run(Action::Reader)
                | Entry::Options(OptionsRow::LaunchAs | OptionsRow::Reader)
        )
    }
}

/// What A does on a row, as the drawer's footer names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// Does what the row's label says.
    Select,
    /// Opens a screen of the row's own.
    Open,
    /// Flips the row's switch.
    Toggle,
    /// Steps the row's value to the next.
    Next,
    /// Hands the keyboard the row's text.
    Edit,
    /// Hands the keyboard an empty field to type into.
    Type,
    /// Shows the row's tab.
    Show,
    /// Opens a tab; the row shows no label to say so.
    NewTab,
    /// Opens a tab in a space of its own; the row shows no label to say so.
    NewSpace,
    /// Lets go of the tab held to move.
    Drop,
    /// Shows every open tab; the row shows no label to say so.
    AllTabs,
    /// Goes to Home; the row shows no label to say so.
    Home,
    /// Goes one page back; the row shows no label to say so.
    Back,
    /// Goes one page forward; the row shows no label to say so.
    Forward,
    /// Reloads the page.
    Reload,
    /// Shows Activity; the row shows no label to say so.
    Activity,
    /// Opens the settings; the row shows no label to say so.
    Settings,
    /// Closes retsurf; the row shows no label to say so.
    Quit,
}

impl Press {
    pub fn verb(self) -> &'static str {
        match self {
            Press::Select => "select",
            Press::Open => "open",
            Press::Toggle => "toggle",
            Press::Next => "next",
            Press::Edit => "edit",
            Press::Type => "type",
            Press::Show => "switch",
            Press::NewTab => "new tab",
            Press::NewSpace => "new space",
            Press::Drop => "drop",
            Press::AllTabs => "all tabs",
            Press::Home => "home",
            // Not "back": B's verb.
            Press::Back => "go back",
            Press::Forward => "go forward",
            Press::Reload => "reload",
            Press::Activity => "activity",
            Press::Settings => "settings",
            Press::Quit => "quit",
        }
    }
}

/// A section of a drawer: one of Quick Access's, or one of Quick Tabs'
/// spaces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DrawerSection {
    Access(AccessSection),
    /// A space by its number, counted from 0.
    Space(usize),
}

/// A tab held in Quick Tabs to move, with where it was, to put it back.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    /// The tab's index now.
    pub tab: usize,
    /// Its index when picked up.
    pub index: usize,
    /// Its space when picked up.
    pub space: SpaceId,
}

/// A section's runs of entries; no section on a drawer without them.
type Listing = (Option<DrawerSection>, Vec<Vec<Entry>>);

/// What `drawer` lists `over` a tab or Home, a bookmark `launched` or not,
/// with `tabs` as Quick Tabs' open tabs, a section per space.
fn listings(drawer: Drawer, over: Over, launched: bool, tabs: &[TabRow]) -> Vec<Listing> {
    match drawer {
        Drawer::QuickTabs => {
            let spaces = tabs
                .iter()
                .map(|tab| tab.space)
                .max()
                .map_or(0, |last| last + 1);
            let space = |number: usize| {
                let tabs: Vec<usize> = (tabs.iter())
                    .filter(|tab| tab.space == number)
                    .map(|tab| tab.index)
                    .collect();
                let section = Some(DrawerSection::Space(number));
                (section, groups(QUICK_TABS, over, launched, &tabs))
            };
            (0..spaces).map(space).collect()
        }
        Drawer::QuickAccess => {
            let sections = match over {
                Over::Home => OVER_HOME,
                Over::Tab(TabMode::Game) => OVER_GAME,
                Over::Tab(_) => OVER_PAGE,
            };
            sections
                .iter()
                .map(|&section| {
                    let groups = groups(section.layout(), over, launched, &[]);
                    (Some(DrawerSection::Access(section)), groups)
                })
                .collect()
        }
    }
}

/// `layout`'s runs of entries as [`expand`] lists them, without the rows that
/// have nothing to do there.
fn groups(layout: Layout, over: Over, launched: bool, tabs: &[usize]) -> Vec<Vec<Entry>> {
    let mut groups = expand(layout, over, tabs);
    for group in &mut groups {
        group.retain(|entry| entry.applies(over, launched));
    }
    groups
}

/// `layout`'s runs of entries `over` a tab or Home, with `tabs` as its open
/// tabs.
fn expand(layout: Layout, over: Over, tabs: &[usize]) -> Vec<Vec<Entry>> {
    let quick = |i: usize| {
        let field = &Settings::fields()[i];
        field.shown() && field.quick.is_some_and(|modes| modes.includes(over))
    };
    let named = |i: usize| {
        let label = Settings::fields()[i].quick_label();
        layout
            .iter()
            .flat_map(|group| group.iter())
            .any(|slot| matches!(slot, Slot::Quick(l) if *l == label))
    };
    let slots = |group: &[Slot]| {
        let mut rows = Vec::new();
        for &slot in group {
            match slot {
                Slot::Row(entry) => rows.push(entry),
                Slot::RowOver(modes, entry) if modes.includes(over) => rows.push(entry),
                Slot::RowOver(..) => {}
                Slot::Quick(label) => rows.extend(
                    (0..Settings::fields().len())
                        .filter(|&i| quick(i) && Settings::fields()[i].quick_label() == label)
                        .map(Entry::Quick),
                ),
                Slot::QuickRows(modes) => rows.extend(
                    (0..Settings::fields().len())
                        .filter(|&i| {
                            quick(i) && Settings::fields()[i].quick == Some(modes) && !named(i)
                        })
                        .map(Entry::Quick),
                ),
                Slot::Tabs => rows.extend(tabs.iter().map(|&i| Entry::Tab(i))),
            }
        }
        rows
    };
    layout.iter().map(|group| slots(group)).collect()
}

/// `groups` as rows, a rule over each run but the first; an empty run drops out.
fn runs(groups: Vec<Vec<Entry>>) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        let rule = !rows.is_empty();
        let start = rows.len();
        rows.extend(group.into_iter().map(Row::new));
        rows[start].rule_above = rule;
    }
    rows
}

/// [`Entry::Leave`]'s label for the bookmark named `launched`.
fn leave_label(launched: Option<&str>) -> String {
    let close = Entry::Leave.label();
    match launched {
        Some(name) if !name.is_empty() => format!("{close} {name}"),
        _ => close.to_string(),
    }
}

/// The section a focused `tile` leads Quick Access with: its options.
fn tile_listing(tile: &HomeTile) -> Listing {
    let rows = options_rows(tile.manual, tile.game);
    (
        Some(DrawerSection::Access(AccessSection::Bookmark)),
        vec![rows],
    )
}

/// The list of tags' runs: a row for each of `n` tags offered, then the row
/// that types a new one.
fn tag_runs(n: usize) -> Vec<Vec<Entry>> {
    vec![(0..n).map(Entry::Tag).collect(), vec![Entry::NewTag]]
}

/// A bookmark's options rows: `manual` offers the moves, which mean nothing in
/// another order, and `game` drops the reader view, which a game cannot open in.
fn options_rows(manual: bool, game: bool) -> Vec<Entry> {
    OPTIONS
        .iter()
        .filter_map(|slot| match slot {
            Slot::Row(entry) => Some(*entry),
            Slot::RowOver(..) | Slot::Quick(_) | Slot::QuickRows(_) | Slot::Tabs => None,
        })
        .filter(|row| match row {
            Entry::Options(OptionsRow::MoveLeft | OptionsRow::MoveRight) => manual,
            Entry::Options(OptionsRow::Reader) => !game,
            _ => true,
        })
        .collect()
}

/// One row of a drawer: what it is, whether a rule parts it from the row
/// above, and what it shows.
#[derive(Clone, Debug)]
pub struct Row {
    pub entry: Entry,
    pub rule_above: bool,
    /// What it reads in place of its entry's label.
    label: Option<String>,
    /// Its value as last read (empty for a row with none).
    value: String,
    /// Its on/off state, drawn as a switch in place of the value.
    flag: Option<bool>,
    /// Whether it holds a value of the shown site's own.
    own: bool,
    /// Whether it has nothing to do over what is shown; a button keeps its
    /// place on its line.
    inert: bool,
}

impl Row {
    fn new(entry: Entry) -> Self {
        Self {
            entry,
            rule_above: false,
            label: None,
            value: String::new(),
            flag: None,
            own: false,
            inert: false,
        }
    }
}

/// What a drawer opens over, as its rows show it.
pub struct Opening<'a> {
    pub drawer: Drawer,
    pub over: Over,
    /// The bookmark whose settings apply, if any.
    pub site: Option<SiteHead<'a>>,
    /// Whether the tab runs that bookmark.
    pub launched: bool,
    /// What the shown page loaded with, while it is known.
    pub page: Option<&'a PageValues>,
    /// Whether the shown page is bookmarked.
    pub saved: bool,
    /// The name of the input map Game Mode runs, over a tab.
    pub input_map: Option<&'a str>,
    /// The tabs Quick Tabs lists, in the order they were opened.
    pub tabs: &'a [TabRow<'a>],
    /// The tab on screen, by index.
    pub shown_tab: Option<usize>,
    /// Whether the shown tab has pages to go back to and forward to.
    pub history: (bool, bool),
}

/// An open tab as Quick Tabs lists it.
#[derive(Clone, Copy)]
pub struct TabRow<'a> {
    pub index: usize,
    pub title: &'a str,
    /// Its space's number, counted from 0.
    pub space: usize,
    pub url: &'a str,
    /// Whether it runs a bookmark.
    pub launched: bool,
    /// Whether its space shows it: the tab shown or opened there last.
    pub current: bool,
}

/// The tab a space shows, which Quick Tabs' address row stands for while
/// that space is shown.
struct SpaceTab {
    /// Its space's number, counted from 0.
    space: usize,
    index: usize,
    /// Its address; empty where the row keeps its hint.
    address: String,
    /// Whether it has an address bar to type into.
    typeable: bool,
}

/// The tab each of `tabs`' spaces shows: the `shown` one in its own space,
/// the current one in the rest.
fn space_tabs(tabs: &[TabRow], shown: Option<usize>) -> Vec<SpaceTab> {
    let shown = shown.and_then(|at| tabs.iter().find(|tab| tab.index == at));
    tabs.iter()
        .filter(|tab| match shown {
            Some(shown) if shown.space == tab.space => tab.index == shown.index,
            _ => tab.current,
        })
        .map(|tab| SpaceTab {
            space: tab.space,
            index: tab.index,
            // Home's search field starts empty, so its row keeps the hint.
            address: match tab.url == HOME_URL {
                true => String::new(),
                false => tab.url.to_string(),
            },
            // A launched bookmark has no address bar to type into.
            typeable: !tab.launched,
        })
        .collect()
}

#[cfg(test)]
impl Opening<'static> {
    /// `drawer` over `over` with nothing else known.
    pub fn bare(drawer: Drawer, over: Over) -> Self {
        Self {
            drawer,
            over,
            site: None,
            launched: false,
            page: None,
            saved: false,
            input_map: None,
            tabs: &[],
            shown_tab: None,
            history: (false, false),
        }
    }
}

pub struct Drawers {
    pub visible: bool,
    /// Whether the shown page is bookmarked.
    pub saved: bool,
    drawer: Drawer,
    /// Every section's rows, one section after another.
    rows: Vec<Row>,
    /// How many rows the crown holds.
    crown: usize,
    /// How many rows the head holds.
    head: usize,
    /// How many rows the tail holds.
    tail: usize,
    /// How many rows the foot holds.
    foot: usize,
    /// The sections in the section bar's order, each with where its rows
    /// start; none on a drawer without them.
    sections: Vec<(DrawerSection, usize)>,
    /// The shown section's place in `sections`.
    section: usize,
    /// What the drawer is up over, whose last section is kept apart.
    over: Over,
    /// The section last shown over a page, where Quick Access opens next there.
    page_section: AccessSection,
    /// The section last shown over a game, where Quick Access opens next there.
    game_section: AccessSection,
    /// The section last shown over Home, where Quick Access opens next there
    /// without a tile.
    home_section: AccessSection,
    /// The global values a site's own stand in for, while one applies.
    global: Option<AppConfig>,
    selected: usize,
    /// The bookmark the options rows are open on.
    bookmark: Option<OptionsBookmark>,
    /// The tab each space shows, while Quick Tabs lists them.
    space_tabs: Vec<SpaceTab>,
    /// What the shown page loaded with, while it is known.
    page: Option<PageValues>,
    /// The page settings the shown page loaded with another value of than
    /// the one in force.
    stale: Vec<PageValue>,
    /// The tab held to move; it stays held as the drawer opens again on it.
    held: Option<Held>,
    /// The list a row opened in place of its section's rows.
    nested: Option<Nested>,
}

impl Drawers {
    pub fn new() -> Self {
        Self {
            visible: false,
            saved: false,
            drawer: Drawer::QuickAccess,
            rows: Vec::new(),
            crown: 0,
            head: 0,
            tail: 0,
            foot: 0,
            sections: Vec::new(),
            section: 0,
            over: Over::Home,
            page_section: AccessSection::Tab,
            game_section: AccessSection::Tab,
            home_section: AccessSection::Home,
            global: None,
            selected: 0,
            bookmark: None,
            space_tabs: Vec::new(),
            page: None,
            stale: Vec::new(),
            held: None,
            nested: None,
        }
    }

    /// Show the rows of what `opening` names, on the section last shown over
    /// such a tab, highlighting its first row.
    pub fn open(&mut self, opening: &Opening, config: &AppConfig) {
        let (drawer, over) = (opening.drawer, opening.over);
        let mut listings = listings(drawer, over, opening.launched, opening.tabs);
        let site = opening
            .site
            .filter(|_| drawer == Drawer::QuickAccess && over != Over::Home);
        if let Some(site) = site {
            // The site's reader view stands in for the tab's, in its place.
            for row in listings
                .iter_mut()
                .flat_map(|(_, groups)| groups.iter_mut().flatten())
            {
                if *row == Entry::Run(Action::Reader) {
                    *row = Entry::Options(OptionsRow::Reader);
                }
            }
            // The site's own rows join the first section that sets something.
            let settings = listings
                .iter_mut()
                .filter(|(_, groups)| groups.iter().any(|group| !group.is_empty()))
                .find(|(section, _)| *section != Some(DrawerSection::Access(AccessSection::Tab)))
                .and_then(|(_, groups)| groups.last_mut());
            if let Some(settings) = settings {
                // Over a game stepping it would rerun the tab, a second way out.
                if over != Over::Tab(TabMode::Game) {
                    settings.push(Entry::Options(OptionsRow::LaunchAs));
                }
                if site.overrides > 0 {
                    settings.push(Entry::ResetSite);
                }
            }
        }
        self.lay_out(drawer, over, opening.launched, listings);
        let (back, forward) = opening.history;
        for (entry, step) in [(Entry::Back, back), (Entry::Forward, forward)] {
            if let Some(at) = self.position(entry) {
                self.rows[at].inert |= !step;
            }
        }
        self.global = site.map(|site| site.global.clone());
        self.set_overrides(site.map_or(0, |site| site.overrides));
        let launched = site.filter(|_| opening.launched).map(|site| site.name);
        self.set_label(Entry::Leave, leave_label(launched));
        for tab in opening.tabs {
            self.set_label(Entry::Tab(tab.index), tab.title.to_string());
        }
        self.space_tabs = space_tabs(opening.tabs, opening.shown_tab);
        if let Some(shown) = opening.shown_tab {
            self.select_entry(Entry::Tab(shown));
        }
        if let Some(site) = site {
            self.bookmark = Some(OptionsBookmark {
                id: site.id.to_string(),
                naming: None,
                tags: Vec::new(),
            });
        }
        self.page = opening.page.cloned();
        self.saved = opening.saved;
        if let Some(name) = opening.input_map {
            self.set_value(Entry::InputMap, name.to_string());
        }
        self.set_flag(
            Entry::Run(Action::Reader),
            over == Over::Tab(TabMode::Reader),
        );
        self.refresh(config);
    }

    /// Show `listings` as `drawer` over `over`, a bookmark `launched` or not,
    /// between its head and its tail; a section without rows drops out. Opens
    /// on the section last shown there; no values yet.
    fn lay_out(&mut self, drawer: Drawer, over: Over, launched: bool, listings: Vec<Listing>) {
        let applies = |entry: &&Entry| entry.applies(over, launched);
        let button = |&entry: &Entry| Row {
            inert: !entry.applies(over, launched),
            ..Row::new(entry)
        };
        let mut rows: Vec<Row> = drawer.crown().iter().map(button).collect();
        let crown = rows.len();
        let head = drawer.head().iter().filter(applies);
        rows.extend(head.map(|&entry| Row::new(entry)));
        let head = rows.len() - crown;
        let mut sections = Vec::new();
        for (section, groups) in listings {
            let start = rows.len();
            rows.extend(runs(groups));
            if let Some(section) = section.filter(|_| rows.len() > start) {
                sections.push((section, start));
            }
        }
        let tail = rows.len();
        let spaces = (sections.iter())
            .filter(|(section, _)| matches!(section, DrawerSection::Space(_)))
            .count();
        let room = |entry: &&Entry| **entry != Entry::NewSpace || has_room(spaces);
        let entries = drawer.tail().iter().filter(applies).filter(room);
        rows.extend(entries.map(|&entry| Row::new(entry)));
        let foot = rows.len();
        rows.extend(drawer.foot().iter().map(button));
        if let Some(row) = rows.get_mut(foot) {
            row.rule_above = foot > 0;
        }
        self.visible = true;
        self.saved = false;
        self.drawer = drawer;
        self.over = over;
        self.bookmark = None;
        self.page = None;
        self.selected = 0;
        self.global = None;
        self.space_tabs.clear();
        self.nested = None;
        self.crown = crown;
        self.head = head;
        self.tail = foot - tail;
        self.foot = rows.len() - foot;
        self.rows = rows;
        self.sections = sections;
        self.section = 0;
        let last = DrawerSection::Access(*self.last_section());
        let at = self.bar().position(|section| section == last);
        if let Some(at) = at {
            self.show_section(at);
        }
    }

    /// Show Quick Access over Home, on `tile`'s rows when one is focused.
    pub fn open_home(
        &mut self,
        tile: Option<HomeTile>,
        launched: Option<&str>,
        config: &AppConfig,
    ) {
        let options = tile.as_ref().map(tile_listing);
        let listings = listings(Drawer::QuickAccess, Over::Home, launched.is_some(), &[]);
        self.lay_out(
            Drawer::QuickAccess,
            Over::Home,
            launched.is_some(),
            options.into_iter().chain(listings).collect(),
        );
        // The tile's rows are what the drawer opened for.
        if tile.is_some() {
            self.show_section(0);
        }
        self.set_label(Entry::Leave, leave_label(launched));
        self.refresh(config);
        if let Some(tile) = tile {
            self.bookmark = Some(OptionsBookmark {
                id: tile.id,
                naming: None,
                tags: tile.tags,
            });
        }
    }

    /// The tags the list of tags offers, in row order.
    pub fn tags(&self) -> &[String] {
        self.bookmark.as_ref().map_or(&[], |b| &b.tags)
    }

    /// The tag the list of tags offers at `at`.
    pub fn tag(&self, at: usize) -> Option<&str> {
        self.tags().get(at).map(String::as_str)
    }

    /// Show the tile's tags in place of its options, the first focused.
    pub fn show_tags(&mut self) {
        self.open_nested(tag_runs(self.tags().len()));
    }

    /// Offer `tags` in the list of tags in place of those it offers; the
    /// highlight stays at its place, within the rows left.
    pub fn set_tags(&mut self, tags: Vec<String>) {
        let Some(bookmark) = self.bookmark.as_mut() else {
            return;
        };
        bookmark.tags = tags;
        let from = Entry::Options(OptionsRow::Tags);
        if self.nested().is_some_and(|nesting| nesting.from == from) {
            self.relay_nested(tag_runs(self.tags().len()));
        }
    }

    /// Show `groups` as rows in place of the shown section's, the first
    /// focused; the focused row comes back into focus once they close. One
    /// level deep: a list open already stays.
    pub fn open_nested(&mut self, groups: Vec<Vec<Entry>>) {
        let Some(section) = self.shown_section().filter(|_| self.nested.is_none()) else {
            return;
        };
        let from = self.row();
        let kept = self.replace_rows(self.section, runs(groups));
        self.nested = Some(Nested {
            nesting: Nesting { section, from },
            kept,
        });
        self.show_section(self.section);
    }

    /// Show the nested list's section's own rows again, on the row that
    /// opened it.
    pub fn close_nested(&mut self) {
        let Some(Nested { nesting, kept }) = self.nested.take() else {
            return;
        };
        if let Some(at) = self.place_of(nesting.section) {
            self.replace_rows(at, kept);
            self.select_entry(nesting.from);
        }
    }

    /// The list a row opened, while one shows.
    pub fn nested(&self) -> Option<Nesting> {
        self.nested.as_ref().map(|nested| nested.nesting)
    }

    /// Show `groups` as the nested list's rows in place of those it shows.
    fn relay_nested(&mut self, groups: Vec<Vec<Entry>>) {
        let at = self
            .nested()
            .and_then(|nesting| self.place_of(nesting.section));
        if let Some(at) = at {
            self.replace_rows(at, runs(groups));
        }
    }

    /// `section`'s place in the section bar.
    fn place_of(&self, section: DrawerSection) -> Option<usize> {
        self.bar().position(|shown| shown == section)
    }

    /// Show `rows` as the section at `at`'s; returns those it showed. The
    /// highlight stays at its place, within the rows left.
    fn replace_rows(&mut self, at: usize, rows: Vec<Row>) -> Vec<Row> {
        let range = self.list_of(at);
        let (start, end) = (range.start, range.end);
        let added = rows.len() as isize - range.len() as isize;
        let old = self.rows.splice(range, rows).collect();
        for (_, from) in &mut self.sections[at + 1..] {
            *from = from.saturating_add_signed(added);
        }
        if self.selected >= start {
            let last = self.list_of(at).end - 1;
            self.selected = match self.selected < end {
                true => self.selected.min(last),
                false => self.selected.saturating_add_signed(added),
            };
        }
        old
    }

    /// Show `entry` as a switch in state `on`.
    pub fn set_flag(&mut self, entry: Entry, on: bool) {
        if let Some(at) = self.position(entry) {
            self.rows[at].flag = Some(on);
        }
    }

    /// Focus `entry`'s row, when the drawer has one.
    pub fn select_entry(&mut self, entry: Entry) {
        if let Some(at) = self.position(entry) {
            self.select(at);
        }
    }

    /// Show `value` beside `entry`, for a row whose state the config does not
    /// hold.
    pub fn set_value(&mut self, entry: Entry, value: String) {
        if let Some(at) = self.position(entry) {
            self.rows[at].value = value;
        }
    }

    /// Name `entry`'s row `label` in place of its entry's.
    fn set_label(&mut self, entry: Entry, label: String) {
        if let Some(at) = self.position(entry) {
            self.rows[at].label = Some(label);
        }
    }

    fn position(&self, entry: Entry) -> Option<usize> {
        self.rows.iter().position(|row| row.entry == entry)
    }

    /// Re-read the quick rows' values from `config`; values from
    /// [`Self::set_value`] stay.
    pub fn refresh(&mut self, config: &AppConfig) {
        self.stale = self
            .page
            .as_ref()
            .map_or_else(Vec::new, |page| page.stale(&PageValues::of(config)));
        for at in 0..self.rows.len() {
            let entry = self.rows[at].entry;
            let global = self.global.as_ref();
            self.rows[at].own = match entry {
                Entry::Quick(i) => global
                    .is_some_and(|g| settings::differs(&Settings::fields()[i].kind, config, g)),
                Entry::InputMap => {
                    global.is_some_and(|g| g.game_mode.input_map != config.game_mode.input_map)
                }
                _ => false,
            };
            let Entry::Quick(i) = entry else {
                continue;
            };
            let kind = &Settings::fields()[i].kind;
            let value = settings::value_of(kind, config);
            let row = &mut self.rows[at];
            row.value = value;
            if let Kind::Bool { get, .. } = kind {
                row.flag = Some(get(config));
            }
        }
    }

    /// Count `n` settings the shown site holds as its own in the Reset row.
    pub fn set_overrides(&mut self, n: usize) {
        let label = match n {
            0 => Entry::ResetSite.label().to_string(),
            1 => "Reset 1 site setting".to_string(),
            n => format!("Reset {n} site settings"),
        };
        self.set_label(Entry::ResetSite, label);
    }

    /// The tab the shown space shows: the one on screen in its own space; none
    /// on `+` or in Quick Access.
    pub fn space_tab(&self) -> Option<usize> {
        self.shown_space_tab().map(|tab| tab.index)
    }

    /// The tab the address row types into: the shown space's, when it has an
    /// address bar.
    pub fn address_tab(&self) -> Option<usize> {
        self.typeable_tab().map(|tab| tab.index)
    }

    fn shown_space_tab(&self) -> Option<&SpaceTab> {
        let Some(DrawerSection::Space(number)) = self.shown_section() else {
            return None;
        };
        self.space_tabs.iter().find(|tab| tab.space == number)
    }

    fn typeable_tab(&self) -> Option<&SpaceTab> {
        self.shown_space_tab().filter(|tab| tab.typeable)
    }

    /// Whether the row at `index` has nothing for A to act on: a button with
    /// nothing to do over what is shown, or the address row with no tab to
    /// type into.
    pub fn muted(&self, index: usize) -> bool {
        let address = Entry::Run(Action::Address);
        self.rows
            .get(index)
            .is_some_and(|row| row.inert || (row.entry == address && self.typeable_tab().is_none()))
    }

    /// What X does on the focused row, if anything.
    pub fn x_verb(&self) -> Option<&'static str> {
        if self.held.is_some() {
            return None;
        }
        match self.row() {
            Entry::Tab(_) => Some("close"),
            Entry::Tag(_) => Some("remove"),
            _ if self.own(self.selected) => Some("reset"),
            _ => None,
        }
    }

    /// Whether the row at `index` holds the shown site's own value, which X
    /// sets back to the global one; the site's reader view counts while on.
    pub fn own(&self, index: usize) -> bool {
        match self.rows.get(index) {
            Some(row) if row.entry == Entry::Options(OptionsRow::Reader) => {
                self.global.is_some() && row.flag == Some(true)
            }
            Some(row) => row.own,
            None => false,
        }
    }

    /// Whether the row at `index` holds a page setting the shown page has yet
    /// to load with.
    pub fn pending(&self, index: usize) -> bool {
        let Some(Entry::Quick(i)) = self.rows.get(index).map(|row| row.entry) else {
            return false;
        };
        Settings::fields()[i]
            .on_load
            .is_some_and(|value| self.stale.contains(&value))
    }

    /// The bookmark the options rows are open on.
    pub fn bookmark_id(&self) -> Option<&str> {
        self.bookmark.as_ref().map(|b| b.id.as_str())
    }

    /// Hand the keyboard `text` to edit as `what`.
    pub fn start_naming(&mut self, what: OptionsText, text: String) {
        if let Some(bookmark) = &mut self.bookmark {
            bookmark.naming = Some((what, text));
        }
    }

    /// What the keyboard is typing for, while it is.
    pub fn naming(&self) -> Option<OptionsText> {
        self.bookmark
            .as_ref()?
            .naming
            .as_ref()
            .map(|(what, _)| *what)
    }

    pub fn naming_text_mut(&mut self) -> Option<&mut String> {
        self.bookmark
            .as_mut()?
            .naming
            .as_mut()
            .map(|(_, text)| text)
    }

    /// End the typing, with what it was for.
    pub fn take_naming(&mut self) -> Option<OptionsText> {
        self.bookmark.as_mut()?.naming.take().map(|(what, _)| what)
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.bookmark = None;
        self.held = None;
        self.nested = None;
    }

    /// Hold a tab to move it.
    pub fn hold(&mut self, held: Held) {
        self.held = Some(held);
    }

    /// The tab held to move.
    pub fn held(&self) -> Option<Held> {
        self.held
    }

    /// Note the held tab's index after a move.
    pub fn move_held(&mut self, tab: usize) {
        if let Some(held) = &mut self.held {
            held.tab = tab;
        }
    }

    /// Let go of the held tab where it is.
    pub fn release(&mut self) -> Option<Held> {
        self.held.take()
    }

    /// What Y does on the focused row: hold a tab to move it, or drop it;
    /// rename a tag.
    pub fn y_verb(&self) -> Option<&'static str> {
        match (self.held, self.row()) {
            (Some(_), _) => Some("drop"),
            (None, Entry::Tab(_)) => Some("move"),
            (None, Entry::Tag(_)) => Some("rename"),
            (None, _) => None,
        }
    }

    pub fn drawer(&self) -> Drawer {
        self.drawer
    }

    /// Move the highlight by `dy` lines down the drawer, past either end to the
    /// other. A line of buttons is entered on its main one: the foot's last,
    /// the tail's first, the crown's Back.
    pub fn move_sel(&mut self, dy: i32) {
        let (crown, tail, foot) = (self.crown(), self.tail(), self.foot());
        let back = crown.clone().find(|&at| self.rows[at].entry == Entry::Back);
        let mut lines: Vec<usize> = back.or(crown.clone().next()).into_iter().collect();
        lines.extend(self.head().chain(self.list()));
        if !tail.is_empty() {
            lines.push(tail.start);
        }
        if !foot.is_empty() {
            lines.push(foot.end - 1);
        }
        let place = |row: usize| lines.iter().position(|&at| at == row).unwrap_or(0);
        let line = match self.selected {
            at if foot.contains(&at) => lines.len() - 1,
            at if tail.contains(&at) => place(tail.start),
            at if crown.contains(&at) => 0,
            at => place(at),
        };
        if let Some(&to) = lines.get(crate::data::list::wrap(line, dy, lines.len())) {
            self.selected = to;
        }
    }

    /// The crown's, the tail's or the foot's line the highlight is on, when it
    /// holds more than one row.
    fn shared_line(&self) -> Option<std::ops::Range<usize>> {
        [self.crown(), self.tail(), self.foot()]
            .into_iter()
            .find(|line| line.contains(&self.selected) && line.len() > 1)
    }

    /// Whether Left/Right move the highlight along its line rather than step
    /// the section.
    pub fn on_shared_line(&self) -> bool {
        self.shared_line().is_some()
    }

    /// Move the highlight `dx` rows along the crown's, the tail's or the foot's
    /// line, past either end to the other; returns whether it was on such a
    /// line.
    pub fn move_across(&mut self, dx: i32) -> bool {
        let Some(line) = self.shared_line() else {
            return false;
        };
        self.selected =
            line.start + crate::data::list::wrap(self.selected - line.start, dx, line.len());
        true
    }

    /// The rows the list shows: the shown section's, else all of them; never
    /// the crown's, the head's nor the foot's.
    pub fn list(&self) -> std::ops::Range<usize> {
        self.list_of(self.section)
    }

    /// The rows of the section at `at` in the section bar, else all of them.
    fn list_of(&self, at: usize) -> std::ops::Range<usize> {
        let end = self.tail().start;
        let start = |at: usize| self.sections.get(at).map(|&(_, start)| start);
        match start(at) {
            Some(from) => from..start(at + 1).unwrap_or(end),
            None => self.head().end..end,
        }
    }

    /// Whether the section bar shows: Quick Tabs' only with more than one space.
    pub fn shows_bar(&self) -> bool {
        match self.drawer {
            Drawer::QuickAccess => !self.sections.is_empty(),
            Drawer::QuickTabs => shows_bar(self.sections.len()),
        }
    }

    /// The shown section, on a drawer with sections.
    pub fn shown_section(&self) -> Option<DrawerSection> {
        self.sections.get(self.section).map(|&(section, _)| section)
    }

    /// The drawer's sections, in the section bar's order.
    pub fn bar(&self) -> impl Iterator<Item = DrawerSection> + '_ {
        self.sections.iter().map(|&(section, _)| section)
    }

    /// The shown section of Quick Access.
    pub fn section(&self) -> Option<AccessSection> {
        match self.shown_section()? {
            DrawerSection::Access(section) => Some(section),
            DrawerSection::Space(_) => None,
        }
    }

    /// Show the section `delta` places along the section bar, past either end
    /// to the other.
    pub fn switch_section(&mut self, delta: i32) {
        let at = crate::data::list::wrap(self.section, delta, self.sections.len());
        if at != self.section {
            self.show_section(at);
            self.remember_section();
        }
    }

    /// Show `section`, when the drawer has it.
    pub fn show(&mut self, section: DrawerSection) {
        let at = self.bar().position(|shown| shown == section);
        if let Some(at) = at.filter(|&at| at != self.section) {
            self.show_section(at);
            self.remember_section();
        }
    }

    /// Show the section at `at` in the section bar, highlighting its first row.
    fn show_section(&mut self, at: usize) {
        self.section = at;
        self.selected = self.sections[at].1;
    }

    /// Open on the shown section next time over the same kind of view: a page,
    /// a game or Home.
    fn remember_section(&mut self) {
        if let Some(section) = self.section() {
            *self.last_section() = section;
        }
    }

    /// The section to open on next over a view of the current kind.
    fn last_section(&mut self) -> &mut AccessSection {
        match self.over {
            Over::Home => &mut self.home_section,
            Over::Tab(TabMode::Game) => &mut self.game_section,
            Over::Tab(_) => &mut self.page_section,
        }
    }

    /// Highlight row `index`, showing its section.
    pub fn select(&mut self, index: usize) {
        if index < self.rows.len() && index != self.selected {
            // The crown, the head, the tail and the foot show with every section.
            let pinned = [self.crown(), self.head(), self.tail(), self.foot()];
            let section = match pinned.iter().any(|rows| rows.contains(&index)) {
                true => None,
                false => self.sections.iter().rposition(|&(_, from)| from <= index),
            };
            if let Some(at) = section.filter(|&at| at != self.section) {
                self.show_section(at);
                self.remember_section();
            }
            self.selected = index;
        }
    }

    /// The crown's rows, which stay put over the head.
    pub fn crown(&self) -> std::ops::Range<usize> {
        0..self.crown
    }

    /// The head's rows, which stay put over the list.
    pub fn head(&self) -> std::ops::Range<usize> {
        self.crown..self.crown + self.head
    }

    /// The tail's rows, which stay put under the list, over the foot.
    pub fn tail(&self) -> std::ops::Range<usize> {
        let end = self.foot().start;
        end - self.tail..end
    }

    /// The foot's rows, which stay put under the list.
    pub fn foot(&self) -> std::ops::Range<usize> {
        self.rows.len() - self.foot..self.rows.len()
    }

    /// Whether row `index` is in the part of the list that scrolls.
    pub fn scrolls(&self, index: usize) -> bool {
        self.list().contains(&index)
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn label(&self, index: usize) -> &str {
        let Some(row) = self.rows.get(index) else {
            return "";
        };
        let address = (self.typeable_tab())
            .filter(|_| row.entry == Entry::Run(Action::Address))
            .map(|tab| tab.address.as_str())
            .filter(|address| !address.is_empty());
        let tag = match row.entry {
            Entry::Tag(at) => self.tag(at),
            _ => None,
        };
        address
            .or(tag)
            .or(row.label.as_deref())
            .unwrap_or(row.entry.label())
    }

    pub fn value(&self, index: usize) -> &str {
        self.rows.get(index).map_or("", |row| &row.value)
    }

    /// The text typed for row `index` and what its field shows while empty,
    /// while the keyboard types for it.
    pub fn typed(&self, index: usize) -> Option<(&str, &'static str)> {
        let row = self.rows.get(index)?;
        let (what, text) = self.bookmark.as_ref()?.naming.as_ref()?;
        (row.entry == what.entry()).then_some((text.as_str(), what.hint()))
    }

    /// The row's on/off state, or `None` for a row with a text value.
    pub fn flag(&self, index: usize) -> Option<bool> {
        self.rows.get(index).and_then(|row| row.flag)
    }

    /// Whether row `index` steps a value rather than flipping a switch.
    pub fn stepper(&self, index: usize) -> bool {
        self.rows
            .get(index)
            .is_some_and(|row| row.entry.steps() && row.flag.is_none())
    }

    pub fn row(&self) -> Entry {
        self.rows[self.selected].entry
    }

    /// What A does on the focused row; a held tab drops.
    pub fn press(&self) -> Press {
        match self.held {
            Some(_) => Press::Drop,
            None => self.row().press(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::MAX_SPACES;

    fn open(mode: TabMode) -> Drawers {
        let mut panel = Drawers::new();
        panel.open(
            &Opening::bare(Drawer::QuickAccess, Over::Tab(mode)),
            &AppConfig::default(),
        );
        panel
    }

    /// The rows `drawer` shows `over` what is on screen, no site's bookmark
    /// applying.
    fn entries(drawer: Drawer, over: Over, launched: bool) -> Vec<Entry> {
        let mut panel = Drawers::new();
        panel.open(
            &Opening {
                launched,
                ..Opening::bare(drawer, over)
            },
            &AppConfig::default(),
        );
        entries_of(&panel)
    }

    /// What `panel` shows, row by row.
    fn entries_of(panel: &Drawers) -> Vec<Entry> {
        panel.rows().iter().map(|row| row.entry).collect()
    }

    /// The rows a rule parts from the row above.
    fn rules_of(panel: &Drawers) -> Vec<usize> {
        let rows = panel.rows().iter().enumerate();
        rows.filter_map(|(at, row)| row.rule_above.then_some(at))
            .collect()
    }

    /// Quick Access's sections in `panel`'s bar.
    fn sections_of(panel: &Drawers) -> Vec<AccessSection> {
        let access = |section| match section {
            DrawerSection::Access(section) => Some(section),
            DrawerSection::Space(_) => None,
        };
        panel.bar().filter_map(access).collect()
    }

    /// A page's tab in `space`, not the one its space shows.
    fn tab_row(index: usize, title: &'static str, space: usize) -> TabRow<'static> {
        TabRow {
            index,
            title,
            space,
            url: "https://example.com/",
            launched: false,
            current: false,
        }
    }

    /// The labels of the shown section's rows.
    fn listed(panel: &Drawers) -> Vec<&str> {
        panel.list().map(|at| panel.label(at)).collect()
    }

    #[test]
    fn the_highlight_starts_on_the_first_row_and_wraps_in_its_section() {
        let mut panel = open(TabMode::Game);
        assert_eq!(panel.row(), Entry::Reload);
        assert_eq!(panel.label(1), "Bookmark");
        // The foot's line comes between the section's last row and its first.
        panel.move_sel(-2);
        assert_eq!(panel.row(), Entry::Exit);
        panel.move_sel(2);
        assert_eq!(panel.row(), Entry::Reload);
        let mut panel = open(TabMode::Page);
        assert_eq!(panel.row(), Entry::Run(Action::Bookmark));
        panel.move_sel(-2);
        assert_eq!(panel.row(), Entry::Enter);
    }

    /// Over a page: what acts on it and what sets it; over a game: what acts
    /// on it and what sets Game Mode. No rule parts a section, only the foot.
    #[test]
    fn each_section_lists_its_rows() {
        let shown = |mode: TabMode| {
            let mut panel = open(mode);
            assert_eq!(rules_of(&panel), [panel.foot().start], "{mode:?}");
            let sections: Vec<AccessSection> = sections_of(&panel);
            let mut lists = Vec::new();
            for section in sections {
                panel.show(DrawerSection::Access(section));
                // Shown only where the page draws through shaders.
                let rows = listed(&panel)
                    .into_iter()
                    .filter(|&label| label != "Shader");
                lists.push((section, rows.map(str::to_string).collect::<Vec<_>>()));
            }
            lists
        };
        let rows = |labels: &[&str]| labels.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        assert_eq!(
            shown(TabMode::Page),
            [
                (AccessSection::Tab, rows(&["Bookmark", "Enter game mode"])),
                (
                    AccessSection::Page,
                    rows(&[
                        "Reader view",
                        "Page theme",
                        "Zoom",
                        "Font size",
                        "User agent",
                        "Ad blocker",
                        "JS preset"
                    ])
                ),
            ]
        );
        assert_eq!(
            shown(TabMode::Game),
            [
                (
                    AccessSection::Tab,
                    rows(&["Reload", "Bookmark", "On-screen keyboard", "Exit game mode"])
                ),
                (
                    AccessSection::Game,
                    rows(&[
                        "Scaling",
                        "Shader resolution",
                        "Cursor",
                        "JS preset",
                        "Input map"
                    ])
                ),
            ]
        );
    }

    /// L1/R1 step the sections round, each shown on its first row; Up/Down
    /// keep to it. A page, a game and Home each reopen on the section last
    /// shown over one; Quick Tabs has none.
    #[test]
    fn the_last_section_shown_is_where_quick_access_reopens() {
        let config = AppConfig::default();
        let page = Opening::bare(Drawer::QuickAccess, Over::Tab(TabMode::Page));
        let game = Opening::bare(Drawer::QuickAccess, Over::Tab(TabMode::Game));
        let mut panel = Drawers::new();
        panel.open(&page, &config);
        assert_eq!(panel.section(), Some(AccessSection::Tab));
        panel.switch_section(-1);
        assert_eq!(panel.section(), Some(AccessSection::Page));
        panel.switch_section(2);
        assert_eq!(panel.section(), Some(AccessSection::Page));
        assert_eq!(panel.row(), Entry::Run(Action::Reader));
        panel.move_sel(-2);
        assert_eq!(panel.label(panel.selected()), settings::JS_PRESET);
        panel.open(&game, &config);
        assert_eq!(panel.section(), Some(AccessSection::Tab));
        panel.show(DrawerSection::Access(AccessSection::Game));
        assert_eq!(panel.label(panel.selected()), "Scaling");
        panel.show(DrawerSection::Access(AccessSection::Tab));
        panel.open(&page, &config);
        assert_eq!(panel.section(), Some(AccessSection::Page));
        assert_eq!(panel.row(), Entry::Run(Action::Reader));
        panel.open(&game, &config);
        assert_eq!(panel.section(), Some(AccessSection::Tab));
        // Focusing a row elsewhere shows its section.
        panel.select_entry(Entry::InputMap);
        assert_eq!(panel.section(), Some(AccessSection::Game));
        assert_eq!(panel.row(), Entry::InputMap);
        panel.open(
            &Opening::bare(Drawer::QuickTabs, Over::Tab(TabMode::Page)),
            &config,
        );
        panel.switch_section(1);
        assert_eq!(panel.section(), None);
        assert_eq!(panel.list(), panel.head().end..panel.tail().start);
        // Over Home a tile's rows come first whatever was shown last.
        panel.open_home(Some(tile(true, false)), None, &config);
        assert_eq!(panel.section(), Some(AccessSection::Bookmark));
        panel.show(DrawerSection::Access(AccessSection::Home));
        panel.open_home(Some(tile(true, false)), None, &config);
        assert_eq!(panel.section(), Some(AccessSection::Bookmark));
        panel.open_home(None, None, &config);
        assert_eq!(panel.section(), Some(AccessSection::Home));
    }

    #[test]
    fn each_mode_lists_its_own_rows() {
        let game = entries(Drawer::QuickAccess, Over::Tab(TabMode::Game), false);
        let browser = entries(Drawer::QuickAccess, Over::Tab(TabMode::Page), false);
        assert!(game.contains(&Entry::Exit) && !game.contains(&Entry::Enter));
        assert!(browser.contains(&Entry::Enter) && !browser.contains(&Entry::Exit));
        assert!(!browser.contains(&Entry::Osk) && !game.contains(&Entry::Back));
        // Over a page Quick Tabs' crown holds Back, Forward and Reload.
        assert!(!browser.contains(&Entry::Back) && !browser.contains(&Entry::Reload));
        assert!(game.contains(&Entry::Reload));
        let has = |rows: &[Entry], label| rows.iter().any(|row| row.label() == label);
        // Game Mode is set in it alone; the JS preset over a page too.
        assert!(has(&game, "Scaling") && !has(&browser, "Scaling"));
        assert!(has(&game, settings::JS_PRESET) && has(&browser, settings::JS_PRESET));
        assert!(has(&browser, "Page theme") && !has(&game, "Page theme"));
        // A game keeps its page, so only bookmarking it runs from its drawer.
        assert!(!game.iter().any(|row| {
            matches!(row, Entry::Activity)
                || matches!(row, Entry::Run(action) if *action != Action::Bookmark)
        }));
        // Quick Tabs lists the tabs, the places to go and the shown tab's
        // steps, nothing else.
        let quick_tabs = entries(Drawer::QuickTabs, Over::Tab(TabMode::Page), false);
        let tabs = |row: &Entry| {
            matches!(
                row,
                Entry::Tab(_)
                    | Entry::NewTab
                    | Entry::NewSpace
                    | Entry::AllTabs
                    | Entry::Activity
                    | Entry::Run(Action::Address | Action::Home)
            )
        };
        let steps = |row: &Entry| matches!(row, Entry::Back | Entry::Forward | Entry::Reload);
        assert!(quick_tabs.iter().all(|row| tabs(row) || steps(row)));
        assert!(!browser.iter().chain(&game).any(tabs));
        let bookmark = options_rows(true, false);
        assert!(bookmark.iter().all(|row| matches!(row, Entry::Options(_))));
        // An ellipsis marks a row that asks for text before it acts.
        for row in game
            .iter()
            .chain(&browser)
            .chain(&quick_tabs)
            .chain(&bookmark)
        {
            let asks = matches!(row.press(), Press::Edit | Press::Type);
            assert_eq!(row.label().ends_with("..."), asks, "{row:?}");
        }
    }

    /// Home has no page to act on: its section is its own settings, and
    /// Quick Tabs lists what it does over a page.
    #[test]
    fn home_lists_its_quick_rows() {
        let mut panel = Drawers::new();
        panel.open_home(None, None, &AppConfig::default());
        let home: Vec<Entry> = panel.list().map(|at| panel.rows()[at].entry).collect();
        assert!(home.iter().all(|row| matches!(row, Entry::Quick(_))));
        assert!(home.iter().any(|row| row.label() == "Sort"));
        assert!(!home.iter().any(|row| row.label() == "Page theme"));
        assert_eq!(
            entries(Drawer::QuickTabs, Over::Home, false),
            entries(Drawer::QuickTabs, Over::Tab(TabMode::Page), false)
        );
    }

    /// Quick Tabs' crown holds Home, Back, Forward and Reload, and its foot
    /// Activity and the tab count, at fixed places; a button with nothing to
    /// do stays in its place, muted, and A has nothing to name.
    #[test]
    fn the_crown_and_the_foot_keep_their_places() {
        let lines = |over, history| {
            let mut panel = Drawers::new();
            panel.open(
                &Opening {
                    history,
                    ..Opening::bare(Drawer::QuickTabs, over)
                },
                &AppConfig::default(),
            );
            let line = |rows: std::ops::Range<usize>| -> Vec<(Entry, bool)> {
                rows.map(|at| (panel.rows()[at].entry, panel.muted(at)))
                    .collect()
            };
            (line(panel.crown()), line(panel.foot()))
        };
        let crown = |muted: [bool; 4]| {
            let places = [
                Entry::Run(Action::Home),
                Entry::Back,
                Entry::Forward,
                Entry::Reload,
            ];
            places.into_iter().zip(muted).collect::<Vec<_>>()
        };
        let foot = vec![(Entry::Activity, false), (Entry::AllTabs, false)];
        let page = Over::Tab(TabMode::Page);
        assert_eq!(lines(page, (true, true)), (crown([false; 4]), foot.clone()));
        assert_eq!(
            lines(page, (true, false)),
            (crown([false, false, true, false]), foot.clone())
        );
        // Home is a page of the tab's history.
        assert_eq!(
            lines(Over::Home, (true, false)),
            (crown([true, false, true, false]), foot)
        );
        let presses = [
            Press::Home,
            Press::Back,
            Press::Forward,
            Press::Reload,
            Press::AllTabs,
            Press::Activity,
        ];
        let verbs: Vec<&str> = presses.iter().map(|press| press.verb()).collect();
        assert_eq!(
            verbs,
            [
                "home",
                "go back",
                "go forward",
                "reload",
                "all tabs",
                "activity"
            ]
        );
    }

    #[test]
    fn the_reader_row_shows_whether_the_tab_is_in_it() {
        fn reader_row(panel: &Drawers) -> (&str, Option<bool>) {
            let at = panel
                .rows()
                .iter()
                .position(|row| row.entry == Entry::Run(Action::Reader))
                .expect("the browser rows carry the reader view");
            (panel.label(at), panel.flag(at))
        }
        assert_eq!(
            reader_row(&open(TabMode::Page)),
            ("Reader view", Some(false))
        );
        let panel = open(TabMode::Reader);
        assert_eq!(reader_row(&panel), ("Reader view", Some(true)));
        assert_eq!(entries_of(&panel), entries_of(&open(TabMode::Page)));
    }

    #[test]
    fn a_launched_bookmark_ends_the_tab_section_in_its_way_out() {
        let game = entries(Drawer::QuickAccess, Over::Tab(TabMode::Game), true);
        assert!(game.contains(&Entry::Leave) && !game.contains(&Entry::Exit));
        let mut app = Drawers::new();
        app.open(
            &Opening {
                launched: true,
                ..Opening::bare(Drawer::QuickAccess, Over::Tab(TabMode::Page))
            },
            &AppConfig::default(),
        );
        assert_eq!(app.section(), Some(AccessSection::Tab));
        assert_eq!(listed(&app).last(), Some(&Entry::Leave.label()));
        let quick_tabs = entries(Drawer::QuickTabs, Over::Tab(TabMode::Page), true);
        assert!(!quick_tabs.contains(&Entry::Leave));
    }

    /// The global values the sites below stand in for.
    static GLOBAL: std::sync::LazyLock<AppConfig> = std::sync::LazyLock::new(AppConfig::default);

    fn itch() -> SiteHead<'static> {
        SiteHead {
            id: "itch",
            name: "itch.io",
            global: &GLOBAL,
            overrides: 1,
        }
    }

    /// A row holding the site's own value is marked; Reset counts what it
    /// drops and shows only with something to drop.
    #[test]
    fn a_sites_own_values_are_marked_and_counted() {
        let global = AppConfig::default();
        let mut config = global.clone();
        config.browser.user_agent = "mobile".to_string();
        let over = Over::Tab(TabMode::Page);
        let at = |panel: &Drawers, label: &str| {
            (0..panel.rows().len())
                .find(|&i| panel.label(i) == label)
                .expect("a site's page row")
        };
        let mut panel = Drawers::new();
        let site = SiteHead {
            global: &global,
            overrides: 2,
            ..itch()
        };
        panel.open(
            &Opening {
                site: Some(site),
                ..Opening::bare(Drawer::QuickAccess, over)
            },
            &config,
        );
        assert!(panel.own(at(&panel, "User agent")));
        assert!(!panel.own(at(&panel, "Ad blocker")));
        let reset = at(&panel, "Reset 2 site settings");
        panel.set_overrides(1);
        assert_eq!(panel.label(reset), "Reset 1 site setting");
        panel.refresh(&global);
        assert!(!panel.own(at(&panel, "User agent")));
        let clean = SiteHead {
            overrides: 0,
            ..site
        };
        panel.open(
            &Opening {
                site: Some(clean),
                ..Opening::bare(Drawer::QuickAccess, over)
            },
            &global,
        );
        assert!(!entries_of(&panel).contains(&Entry::ResetSite));
        panel.open(&Opening::bare(Drawer::QuickAccess, over), &config);
        assert!(!(0..panel.rows().len()).any(|i| panel.own(i)));
    }

    /// A site leaves every row of the tab's where it was: its reader view takes
    /// the tab's place, launch (outside a game) and reset end the first
    /// section that sets something.
    #[test]
    fn a_site_keeps_the_tabs_rows_in_place() {
        let config = AppConfig::default();
        let tabs = [
            (TabMode::Page, false, AccessSection::Page),
            (TabMode::Game, true, AccessSection::Game),
        ];
        for (mode, launched, settings) in tabs {
            let over = Over::Tab(mode);
            let mut panel = Drawers::new();
            panel.open(
                &Opening {
                    launched,
                    ..Opening::bare(Drawer::QuickAccess, over)
                },
                &config,
            );
            let plain = entries_of(&panel);
            let sections: Vec<AccessSection> = sections_of(&panel);
            panel.show(DrawerSection::Access(settings));
            let end = panel.list().end;
            assert_eq!(panel.bookmark_id(), None);
            panel.open(
                &Opening {
                    site: Some(itch()),
                    launched,
                    ..Opening::bare(Drawer::QuickAccess, over)
                },
                &config,
            );
            let site_reader = |row: &Entry| match row {
                Entry::Run(Action::Reader) => Entry::Options(OptionsRow::Reader),
                row => *row,
            };
            let mut want: Vec<Entry> = plain[..end].iter().map(site_reader).collect();
            if mode != TabMode::Game {
                want.push(Entry::Options(OptionsRow::LaunchAs));
            }
            want.push(Entry::ResetSite);
            want.extend(plain[end..].iter().map(site_reader));
            assert_eq!(entries_of(&panel), want);
            assert_eq!(sections_of(&panel), sections);
            assert_eq!(panel.bookmark_id(), Some("itch"));
        }
    }

    /// A game's site shows neither how it launches nor a reader view.
    #[test]
    fn a_games_site_shows_neither_launch_nor_reader_view() {
        let mut panel = Drawers::new();
        let over = Over::Tab(TabMode::Game);
        panel.open(
            &Opening {
                site: Some(itch()),
                launched: true,
                ..Opening::bare(Drawer::QuickAccess, over)
            },
            &AppConfig::default(),
        );
        assert_eq!(panel.row(), Entry::Reload);
        assert!(!entries_of(&panel).contains(&Entry::Options(OptionsRow::LaunchAs)));
        assert!(!entries_of(&panel).contains(&Entry::Options(OptionsRow::Reader)));
        panel.open(
            &Opening {
                site: Some(itch()),
                launched: true,
                ..Opening::bare(Drawer::QuickTabs, over)
            },
            &AppConfig::default(),
        );
        assert!(
            !entries_of(&panel)
                .iter()
                .any(|r| matches!(r, Entry::Options(_)))
        );
        assert_eq!(panel.bookmark_id(), None);
    }

    /// Every quick row over a tab writes only site settings, which a site's
    /// bookmark takes.
    #[test]
    fn site_rows_set_only_site_settings() {
        let base = AppConfig::default();
        for field in Settings::fields() {
            let over_page = field
                .quick
                .is_some_and(|m| m.includes(Over::Tab(TabMode::Page)));
            let over_game = field
                .quick
                .is_some_and(|m| m.includes(Over::Tab(TabMode::Game)));
            if !(over_page || over_game) {
                continue;
            }
            for dx in [-1, 1] {
                let mut config = base.clone();
                settings::step(&field.kind, &mut config, dx);
                let changed = crate::config::overlay::changes(&config, &base);
                let site =
                    crate::config::overlay::pick(&changed, crate::config::overlay::SITE_KEYS);
                assert_eq!(changed, site, "{}", field.label);
            }
        }
    }

    /// The way out names the bookmark it closes.
    #[test]
    fn the_way_out_names_the_launched_bookmark() {
        let mut panel = Drawers::new();
        let over = Over::Tab(TabMode::Game);
        let site = SiteHead {
            id: "hexgl",
            name: "HexGL",
            ..itch()
        };
        panel.open(
            &Opening {
                site: Some(site),
                launched: true,
                ..Opening::bare(Drawer::QuickAccess, over)
            },
            &AppConfig::default(),
        );
        let leave = |panel: &Drawers| {
            let rows = entries_of(panel);
            rows.iter()
                .position(|row| *row == Entry::Leave)
                .expect("a launched bookmark has its way out")
        };
        assert_eq!(panel.label(leave(&panel)), "Close HexGL");
        let site = SiteHead { name: "", ..site };
        panel.open(
            &Opening {
                site: Some(site),
                launched: true,
                ..Opening::bare(Drawer::QuickAccess, over)
            },
            &AppConfig::default(),
        );
        assert_eq!(panel.label(leave(&panel)), "Close");
    }

    fn tile(manual: bool, game: bool) -> HomeTile {
        HomeTile {
            id: "a".into(),
            manual,
            game,
            tags: Vec::new(),
        }
    }

    /// The entries `panel`'s list shows.
    fn list_entries(panel: &Drawers) -> Vec<Entry> {
        panel.list().map(|at| panel.rows()[at].entry).collect()
    }

    /// Over Home a focused tile's rows are a section of their own, shown
    /// first, before Home's; without a tile it drops out.
    #[test]
    fn a_tile_leads_quick_access_over_home() {
        let mut panel = Drawers::new();
        panel.open_home(Some(tile(true, false)), None, &AppConfig::default());
        let options = options_rows(true, false);
        let shown: Vec<Entry> = panel.list().map(|at| panel.rows()[at].entry).collect();
        assert_eq!(shown, options);
        let sections = [AccessSection::Bookmark, AccessSection::Home];
        assert_eq!(sections_of(&panel), sections);
        assert_eq!(rules_of(&panel), [panel.foot().start]);
        panel.open_home(None, None, &AppConfig::default());
        assert_eq!(sections_of(&panel), sections[1..]);
    }

    /// The tile's tags show in place of its options: a switch per tag offered,
    /// then the row that types a new one; offering others lays them out again,
    /// moving the sections after, and the options come back on their Tags row.
    #[test]
    fn the_tags_show_in_place_of_the_options() {
        let mut panel = Drawers::new();
        let tags = |list: &[&str]| list.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        let tile = HomeTile {
            tags: tags(&["rpg", "co-op"]),
            ..tile(true, false)
        };
        panel.open_home(Some(tile), None, &AppConfig::default());
        panel.select_entry(Entry::Options(OptionsRow::Tags));
        assert_eq!(panel.press(), Press::Open);
        panel.show_tags();
        let nesting = Nesting {
            section: DrawerSection::Access(AccessSection::Bookmark),
            from: Entry::Options(OptionsRow::Tags),
        };
        assert_eq!(panel.nested(), Some(nesting));
        assert_eq!(panel.section(), Some(AccessSection::Bookmark));
        assert_eq!(
            list_entries(&panel),
            [Entry::Tag(0), Entry::Tag(1), Entry::NewTag]
        );
        assert_eq!(panel.row(), Entry::Tag(0));
        let new_tag = panel.list().end - 1;
        assert!(panel.rows()[new_tag].rule_above);
        assert_eq!(panel.label(new_tag - 1), "co-op");
        assert_eq!(panel.press(), Press::Toggle);
        assert_eq!(
            (panel.x_verb(), panel.y_verb()),
            (Some("remove"), Some("rename"))
        );
        panel.start_naming(OptionsText::Tag(1), "Co-op".into());
        assert_eq!(panel.typed(new_tag - 1), Some(("Co-op", "Tag name")));
        assert_eq!(panel.typed(new_tag), None);
        panel.take_naming();
        panel.set_tags(tags(&["rpg", "co-op", "arcade"]));
        assert_eq!(panel.tag(2), Some("arcade"));
        assert_eq!(list_entries(&panel).len(), 4);
        panel.select_entry(Entry::NewTag);
        panel.set_tags(Vec::new());
        assert_eq!(list_entries(&panel), [Entry::NewTag]);
        assert_eq!(panel.row(), Entry::NewTag);
        assert!(!panel.rows()[panel.selected()].rule_above);
        panel.switch_section(1);
        assert_eq!(panel.section(), Some(AccessSection::Home));
        assert!(!list_entries(&panel).contains(&Entry::NewTag));
        panel.close_nested();
        assert_eq!(panel.nested(), None);
        assert_eq!(list_entries(&panel), options_rows(true, false));
        assert_eq!(panel.row(), Entry::Options(OptionsRow::Tags));
    }

    #[test]
    fn the_options_move_only_in_the_manual_order() {
        let mut panel = Drawers::new();
        let moves =
            |panel: &Drawers| entries_of(panel).contains(&Entry::Options(OptionsRow::MoveLeft));
        panel.open_home(Some(tile(true, false)), None, &AppConfig::default());
        assert!(moves(&panel) && panel.bookmark_id() == Some("a"));
        panel.open_home(Some(tile(false, true)), None, &AppConfig::default());
        assert!(!moves(&panel));
        assert!(!entries_of(&panel).contains(&Entry::Options(OptionsRow::Reader)));
        let rename = panel
            .rows()
            .iter()
            .position(|row| row.entry == Entry::Options(OptionsRow::Rename))
            .expect("every options drawer renames");
        panel.start_naming(OptionsText::Name, "Typed".into());
        assert_eq!(panel.typed(rename), Some(("Typed", "Name")));
        panel.take_naming();
        assert_eq!(panel.typed(rename), None);
        panel.close();
        assert_eq!(panel.bookmark_id(), None);
    }

    /// A config bool shows as a switch, a choice keeps its text.
    #[test]
    fn on_off_rows_carry_a_flag_and_choices_do_not() {
        let panel = open(TabMode::Page);
        let flag_of = |label| {
            let at = (0..panel.rows().len()).find(|&i| panel.label(i) == label);
            panel.flag(at.expect("a browser quick row"))
        };
        assert_eq!(
            flag_of("Ad blocker"),
            Some(AppConfig::default().adblock.enabled)
        );
        assert_eq!(flag_of("User agent"), None);
        assert_eq!(flag_of("Bookmark"), None);
    }

    /// A value row is a stepper; a switch and an action are not.
    #[test]
    fn only_value_rows_are_steppers() {
        let panel = open(TabMode::Page);
        let stepper = |label| {
            let at = (0..panel.rows().len()).find(|&i| panel.label(i) == label);
            panel.stepper(at.expect("a browser quick row"))
        };
        assert!(stepper("User agent"));
        assert!(stepper("Font size"));
        assert!(stepper("Zoom"));
        assert!(!stepper("Ad blocker"));
        assert!(!stepper("Reader view"));
        assert!(!stepper("Bookmark"));
    }

    /// [`crate::event::bindings::REQUIRED`] counts on Quick Access to reach
    /// the settings wherever it opens.
    #[test]
    fn quick_access_reaches_the_settings_everywhere() {
        let overs = [
            Over::Tab(TabMode::Page),
            Over::Tab(TabMode::Reader),
            Over::Tab(TabMode::Game),
            Over::Home,
        ];
        for over in overs {
            for launched in [false, true] {
                let access = entries(Drawer::QuickAccess, over, launched);
                assert!(access.contains(&Entry::Settings), "{over:?}");
            }
        }
        let mut panel = Drawers::new();
        panel.open_home(Some(tile(false, true)), None, &AppConfig::default());
        assert!(entries_of(&panel).contains(&Entry::Settings));
    }

    /// Quick Tabs keeps its crown and its address over the tabs, and a rule
    /// parts its foot from them.
    #[test]
    fn a_rule_parts_quick_tabs() {
        let mut panel = Drawers::new();
        let tabs = [tab_row(0, "A", 0), tab_row(1, "B", 0)];
        let quick_tabs = Opening {
            tabs: &tabs,
            ..Opening::bare(Drawer::QuickTabs, Over::Tab(TabMode::Page))
        };
        panel.open(&quick_tabs, &AppConfig::default());
        let at = |entry| {
            let rows = entries_of(&panel);
            rows.iter()
                .position(|row| *row == entry)
                .expect("a page's Quick Tabs row")
        };
        assert_eq!(rules_of(&panel), [at(Entry::Activity)]);
        assert_eq!(panel.crown(), 0..at(Entry::Run(Action::Address)));
        assert_eq!(
            panel.head(),
            at(Entry::Run(Action::Address))..at(Entry::Tab(0))
        );
    }

    /// Quick Tabs pins its address row over every tab, in the order they were
    /// opened, and a new tab under them, and opens on the shown tab; A shows a
    /// tab, X closes it. Home's address row keeps its hint.
    #[test]
    fn quick_tabs_list_every_tab() {
        let titles = ["A", "B", "Shown", "C"];
        let shown = 2;
        let tabs = |url| -> Vec<TabRow> {
            let row = |(index, &title)| TabRow {
                url,
                ..tab_row(index, title, 0)
            };
            titles.iter().enumerate().map(row).collect()
        };
        let (page, home) = (tabs("https://example.com/a"), tabs(HOME_URL));
        let quick_tabs = |over, tabs| Opening {
            tabs,
            shown_tab: Some(shown),
            ..Opening::bare(Drawer::QuickTabs, over)
        };
        let listed = |panel: &Drawers| -> Vec<usize> {
            let rows = entries_of(panel);
            rows.iter()
                .filter_map(|row| match row {
                    Entry::Tab(index) => Some(*index),
                    _ => None,
                })
                .collect()
        };
        let address = Entry::Run(Action::Address);
        let mut panel = Drawers::new();
        panel.open(
            &quick_tabs(Over::Tab(TabMode::Page), &page),
            &AppConfig::default(),
        );
        assert_eq!(listed(&panel), (0..titles.len()).collect::<Vec<_>>());
        let parts = (panel.crown().len(), panel.head().len());
        assert_eq!(parts, (4, 1));
        assert_eq!((panel.tail().len(), panel.foot().len()), (2, 2));
        assert_eq!(panel.rows()[panel.tail().start].entry, Entry::NewTab);
        assert!(!panel.scrolls(entries_of(&panel).len() - 1));
        assert_eq!(panel.row(), Entry::Tab(shown));
        assert_eq!(panel.label(panel.selected()), "Shown");
        assert_eq!(
            (panel.press(), panel.x_verb()),
            (Press::Show, Some("close"))
        );
        assert_eq!(panel.space_tab(), Some(shown));
        let at = panel.head().start;
        panel.select(at);
        assert_eq!(panel.row(), address);
        assert_eq!(panel.label(at), "https://example.com/a");
        assert_eq!((panel.press(), panel.x_verb()), (Press::Type, None));
        // Up enters the crown on Back; it does not scroll, and Left/Right cross it.
        panel.move_sel(-1);
        assert_eq!(
            (panel.row(), panel.press().verb()),
            (Entry::Back, "go back")
        );
        assert!(!panel.scrolls(panel.selected()));
        assert!(panel.move_across(-1));
        assert_eq!(panel.row(), Entry::Run(Action::Home));
        // Up wraps to the foot, entered on its last, then the tail's New tab
        // over it; neither scrolls, and Left/Right cross both lines.
        panel.move_sel(-1);
        assert_eq!(
            (panel.row(), panel.press().verb()),
            (Entry::AllTabs, "all tabs")
        );
        assert!(panel.move_across(-1));
        assert_eq!(
            (panel.row(), panel.press().verb()),
            (Entry::Activity, "activity")
        );
        panel.move_sel(-1);
        assert_eq!(
            (panel.row(), panel.press().verb()),
            (Entry::NewTab, "new tab")
        );
        assert!(!panel.scrolls(panel.selected()));
        assert!(panel.move_across(1));
        assert_eq!(
            (panel.row(), panel.press().verb()),
            (Entry::NewSpace, "new space")
        );
        // Down wraps past the foot to the crown, then the address.
        panel.move_sel(2);
        assert_eq!(panel.row(), Entry::Back);
        panel.move_sel(1);
        assert_eq!(panel.row(), address);
        assert!(!panel.move_across(1));
        panel.open(&quick_tabs(Over::Home, &home), &AppConfig::default());
        assert_eq!(panel.label(at), address.label());
        assert!(!panel.muted(at));
    }

    /// Quick Tabs' address row and check mark follow the shown space: its tab
    /// on screen, else the one it shows; muted with none to type into.
    #[test]
    fn the_address_follows_the_shown_space() {
        let tabs = [
            TabRow {
                url: "https://a.org/",
                ..tab_row(0, "A", 0)
            },
            // Opened in the background since A was shown.
            TabRow {
                url: "https://b.org/",
                current: true,
                ..tab_row(1, "B", 0)
            },
            TabRow {
                url: "https://c.org/",
                current: true,
                ..tab_row(2, "C", 1)
            },
            TabRow {
                url: "https://d.org/",
                launched: true,
                current: true,
                ..tab_row(3, "D", 2)
            },
        ];
        let opening = Opening {
            tabs: &tabs,
            shown_tab: Some(0),
            ..Opening::bare(Drawer::QuickTabs, Over::Tab(TabMode::Page))
        };
        let mut panel = Drawers::new();
        panel.open(&opening, &AppConfig::default());
        let address = |panel: &Drawers| {
            let at = panel.head().start;
            let label = panel.label(at).to_string();
            (
                panel.space_tab(),
                panel.address_tab(),
                label,
                panel.muted(at),
            )
        };
        let shows = |tab: usize, label: &str| (Some(tab), Some(tab), label.to_string(), false);
        assert_eq!(address(&panel), shows(0, "https://a.org/"));
        panel.switch_section(1);
        assert_eq!(address(&panel), shows(2, "https://c.org/"));
        panel.switch_section(1);
        let hint = Entry::Run(Action::Address).label().to_string();
        assert_eq!(address(&panel), (Some(3), None, hint, true));
        panel.switch_section(1);
        assert_eq!(address(&panel), shows(0, "https://a.org/"));
    }

    /// Quick Access ends in Settings and Quit under every section, on one line
    /// as Quick Tabs' foot: a step past either end enters it on Quit,
    /// Left/Right cross it, and focusing it keeps the section shown.
    #[test]
    fn quick_access_keeps_its_foot_under_every_section() {
        let foot = |panel: &Drawers| -> Vec<Entry> {
            panel.foot().map(|at| panel.rows()[at].entry).collect()
        };
        let mut panel = Drawers::new();
        panel.open_home(Some(tile(true, false)), None, &AppConfig::default());
        assert_eq!(foot(&panel), [Entry::Settings, Entry::Quit]);
        for mode in [TabMode::Page, TabMode::Game] {
            let mut panel = open(mode);
            assert_eq!(foot(&panel), [Entry::Settings, Entry::Quit], "{mode:?}");
            assert_eq!(panel.head().len(), 0);
            for section in sections_of(&panel) {
                panel.show(DrawerSection::Access(section));
                assert!(panel.list().all(|at| !panel.foot().contains(&at)));
            }
        }
        let mut panel = open(TabMode::Page);
        panel.show(DrawerSection::Access(AccessSection::Page));
        panel.move_sel(-1);
        assert_eq!((panel.row(), panel.press().verb()), (Entry::Quit, "quit"));
        assert!(panel.move_across(1));
        assert_eq!(
            (panel.row(), panel.press().verb()),
            (Entry::Settings, "settings")
        );
        assert_eq!(panel.section(), Some(AccessSection::Page));
        assert!(!panel.scrolls(panel.selected()));
        panel.move_sel(1);
        assert_eq!(panel.row(), Entry::Run(Action::Reader));
        panel.select(panel.foot().end - 1);
        assert_eq!(panel.section(), Some(AccessSection::Page));
    }

    #[test]
    fn quick_tabs_hide_the_bar_of_one_space() {
        let mut panel = Drawers::new();
        let mut open_on = |tabs: &[TabRow]| {
            let opening = Opening {
                tabs,
                ..Opening::bare(Drawer::QuickTabs, Over::Tab(TabMode::Page))
            };
            panel.open(&opening, &AppConfig::default());
            panel.shows_bar()
        };
        assert!(!open_on(&[tab_row(0, "A", 0), tab_row(1, "B", 0)]));
        assert!(open_on(&[tab_row(0, "A", 0), tab_row(1, "B", 1)]));
        assert!(open(TabMode::Page).shows_bar());
    }

    /// New space leaves the tail once the spaces are full, and New tab's line
    /// steps the space again.
    #[test]
    fn new_space_needs_room_for_a_space() {
        let tabs: Vec<TabRow> = (0..MAX_SPACES).map(|at| tab_row(at, "T", at)).collect();
        let mut panel = Drawers::new();
        let opening = Opening {
            tabs: &tabs,
            ..Opening::bare(Drawer::QuickTabs, Over::Tab(TabMode::Page))
        };
        panel.open(&opening, &AppConfig::default());
        let tail: Vec<Entry> = panel.tail().map(|at| panel.rows()[at].entry).collect();
        assert_eq!(tail, [Entry::NewTab]);
        panel.select(panel.tail().start);
        assert!(!panel.on_shared_line() && !panel.move_across(1));
    }

    /// Quick Tabs shows a space at a time, opening on the shown tab's, over
    /// New tab and New space; L1/R1 step them round.
    #[test]
    fn quick_tabs_show_a_space_at_a_time() {
        let tabs = [tab_row(0, "A", 0), tab_row(1, "B", 0), tab_row(2, "C", 1)];
        let mut panel = Drawers::new();
        let opening = Opening {
            tabs: &tabs,
            shown_tab: Some(2),
            ..Opening::bare(Drawer::QuickTabs, Over::Tab(TabMode::Page))
        };
        panel.open(&opening, &AppConfig::default());
        let bar: Vec<DrawerSection> = panel.bar().collect();
        let spaces = [DrawerSection::Space(0), DrawerSection::Space(1)];
        assert_eq!(bar, spaces);
        let listed = |panel: &Drawers| -> Vec<Entry> {
            panel.list().map(|at| panel.rows()[at].entry).collect()
        };
        assert_eq!(panel.shown_section(), Some(spaces[1]));
        assert_eq!(
            (panel.row(), listed(&panel)),
            (Entry::Tab(2), vec![Entry::Tab(2)])
        );
        let tail: Vec<Entry> = panel.tail().map(|at| panel.rows()[at].entry).collect();
        assert_eq!(tail, [Entry::NewTab, Entry::NewSpace]);
        panel.switch_section(1);
        assert_eq!(listed(&panel), [Entry::Tab(0), Entry::Tab(1)]);
        assert_eq!((panel.row(), panel.press()), (Entry::Tab(0), Press::Show));
        // Y holds a tab to move it; elsewhere it does nothing.
        assert_eq!(panel.y_verb(), Some("move"));
        panel.select(panel.head().start);
        assert_eq!(
            (panel.row(), panel.y_verb()),
            (Entry::Run(Action::Address), None)
        );
    }

    /// What the footer says A does follows the focused row and its state.
    #[test]
    fn the_press_follows_the_focused_row() {
        let press_on = |panel: &mut Drawers, label: &str| {
            let at = (0..panel.rows().len()).find(|&i| panel.label(i) == label);
            panel.select(at.expect("a tab drawer row"));
            panel.press()
        };
        let mut panel = open(TabMode::Page);
        assert_eq!(press_on(&mut panel, "Bookmark"), Press::Select);
        assert_eq!(press_on(&mut panel, "Ad blocker"), Press::Toggle);
        assert_eq!(press_on(&mut panel, "Reader view"), Press::Toggle);
        assert_eq!(press_on(&mut panel, "User agent"), Press::Next);
        assert_eq!(press_on(&mut panel, "Font size"), Press::Next);
        let config = AppConfig::default();
        let page = Opening {
            page: Some(&PageValues {
                font_size: config.browser.page_font_size + 1,
                ..PageValues::of(&config)
            }),
            ..Opening::bare(Drawer::QuickAccess, Over::Tab(TabMode::Page))
        };
        panel.open(&page, &config);
        assert_eq!(press_on(&mut panel, "Font size"), Press::Next);
        assert!(panel.pending(panel.selected()));
        let mut panel = open(TabMode::Game);
        assert_eq!(press_on(&mut panel, "JS preset"), Press::Next);
        // The game opened under another preset than the one in force.
        let opened = PageValues {
            js_preset: format!("not-{}", config.performance.js_preset),
            ..PageValues::of(&config)
        };
        let game = Opening {
            page: Some(&opened),
            ..Opening::bare(Drawer::QuickAccess, Over::Tab(TabMode::Game))
        };
        panel.open(&game, &config);
        assert_eq!(press_on(&mut panel, "JS preset"), Press::Next);
        assert!(panel.pending(panel.selected()));
        assert_eq!(press_on(&mut panel, "Input map"), Press::Open);
        assert_eq!(press_on(&mut panel, "Reload"), Press::Reload);
    }

    /// Opening fills the rows whose values it names.
    #[test]
    fn opening_fills_what_it_names() {
        let value_of = |panel: &Drawers, entry: Entry| {
            let at = entries_of(panel).iter().position(|row| *row == entry);
            panel
                .value(at.expect("the drawer shows the row"))
                .to_string()
        };
        let mut panel = Drawers::new();
        let game = Opening {
            saved: true,
            input_map: Some("Keyboard (WASD)"),
            ..Opening::bare(Drawer::QuickAccess, Over::Tab(TabMode::Game))
        };
        panel.open(&game, &AppConfig::default());
        assert!(panel.saved);
        assert_eq!(value_of(&panel, Entry::InputMap), "Keyboard (WASD)");
    }

    /// A slot naming a quick row by its label names one, so a renamed row
    /// cannot fall in with the mode's remaining rows unnoticed.
    #[test]
    fn every_named_slot_names_a_quick_row() {
        let layouts = [
            ACCESS_TAB,
            ACCESS_PAGE,
            ACCESS_GAME,
            ACCESS_HOME,
            QUICK_TABS,
        ];
        for slot in layouts
            .iter()
            .flat_map(|layout| layout.iter().copied())
            .flatten()
        {
            if let Slot::Quick(label) = slot {
                let named = Settings::fields()
                    .iter()
                    .any(|field| field.quick.is_some() && field.quick_label() == *label);
                assert!(named, "{label}");
            }
        }
    }

    /// Regression: stepping Scaling blanked the input map's value.
    #[test]
    fn a_refresh_keeps_the_values_set_beside_it() {
        let mut panel = open(TabMode::Game);
        panel.set_value(Entry::InputMap, "Keyboard (WASD)".to_string());
        panel.refresh(&AppConfig::default());
        let at = panel
            .rows()
            .iter()
            .position(|row| row.entry == Entry::InputMap)
            .expect("the game's drawer carries the input map");
        assert_eq!(panel.value(at), "Keyboard (WASD)");
    }

    #[test]
    fn a_quick_row_shows_the_config_value() {
        let panel = open(TabMode::Game);
        let at = panel
            .rows()
            .iter()
            .position(|row| row.entry.label() == "Scaling")
            .expect("scaling is a quick row in the mode");
        assert_eq!(panel.value(at), "None");
    }
}
