//! The edge strips: Quick Access, the actions at the right edge, and Quick
//! Menu, the places to go at the left. Each lists tables of rows, and a row
//! drops out where it has nothing to do over what is shown (a page, a game,
//! Home), so what one hides from another is data rather than branches.
//! Over a tab Quick Access shows one section at a time: what acts on the page,
//! what sets it, and Game Mode, the way in or out first. Its rows sit one
//! section after another, a section without rows dropping out; L1/R1 or its
//! rail switch them. Where a bookmark's site settings apply, its reader view
//! stands in for the tab's and its reset row, and outside a game its launch
//! row, join the first section that sets something. Over the start
//! page the focused bookmark's rows lead, before the page's own. The header
//! names what the rows act on.
//! Menu's places sit on a rail beside its list, their rows after the list's;
//! Left/Right cross between the two and Up/Down keep to a side.
//! Quick rows are [`crate::overlay::settings`] rows flagged `quick`: the same
//! label, values and config field, stepped live here instead of on close. The
//! central router ([`crate::app`]) drives it; [`crate::ui`] renders it.

use crate::browser::TabMode;
use crate::config::AppConfig;
use crate::event::bindings::Action;
use crate::overlay::hub::Section;
use crate::overlay::settings::{self, Kind, Settings};

/// Which strip is up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strip {
    /// Actions on the page, the game or Home, at the right edge.
    QuickAccess,
    /// Places to go, at the left edge.
    Menu,
}

impl Strip {
    pub fn name(self) -> &'static str {
        match self {
            Strip::QuickAccess => "Quick Access",
            Strip::Menu => "Menu",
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
    /// Comma-separated.
    Tags,
}

impl OptionsText {
    /// The row that asks for it.
    pub fn row(self) -> OptionsRow {
        match self {
            OptionsText::Name => OptionsRow::Rename,
            OptionsText::Tags => OptionsRow::Tags,
        }
    }
}

/// The Home tile whose rows lead Quick Access.
pub struct HomeTile {
    pub id: String,
    /// Where it leads: the name alone says nothing once renamed.
    pub site: String,
    /// Whether the grid is in the manual order, which alone the moves act on.
    pub manual: bool,
    /// Whether it opens as a game, which has no reader view.
    pub game: bool,
}

/// The bookmark whose settings apply to the tab a strip opens over.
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
}

/// What a strip opens over: a tab in its mode, or Home.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Over {
    Tab(TabMode),
    Home,
}

/// What a quick row sets: a page in the browser (or its reader view), Game
/// Mode, or Home.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modes {
    Browser,
    Game,
    Home,
}

impl Modes {
    /// Whether a quick row setting this shows over `over`.
    pub fn includes(self, over: Over) -> bool {
        match self {
            Modes::Browser => matches!(over, Over::Tab(mode) if mode != TabMode::Game),
            // Over a page too, to set the mode up before entering it.
            Modes::Game => matches!(over, Over::Tab(_)),
            Modes::Home => over == Over::Home,
        }
    }
}

/// A section of Quick Access over a tab: the rows its list shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccessSection {
    /// What acts on the page, and the way out of a launched bookmark.
    Page,
    /// How the page shows; not over a game.
    PageSettings,
    /// The way in or out of Game Mode, then what sets the mode.
    GameMode,
}

impl AccessSection {
    /// Every section, in the rail's order.
    const ALL: [AccessSection; 3] = [
        AccessSection::Page,
        AccessSection::PageSettings,
        AccessSection::GameMode,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AccessSection::Page => "Page",
            AccessSection::PageSettings => "Page settings",
            AccessSection::GameMode => "Game Mode",
        }
    }

    fn layout(self) -> Layout {
        match self {
            AccessSection::Page => ACCESS_PAGE,
            AccessSection::PageSettings => ACCESS_PAGE_SETTINGS,
            AccessSection::GameMode => ACCESS_GAME_MODE,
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
    /// Open the Hub on a section.
    List(Section),
    /// The input map the game runs.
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
    /// Close retsurf, on a second press (see [`QuickAccess::confirm`]).
    Quit,
    /// A row of a bookmark's options.
    Options(OptionsRow),
    /// An open tab, by its index: A shows it, X closes it.
    Tab(usize),
    /// Open a tab on Home.
    NewTab,
}

/// A table row: an entry, a `quick` settings row by its quick label, the
/// remaining `quick` rows that set the same, or the tabs Menu lists.
#[derive(Clone, Copy)]
enum Slot {
    Row(Entry),
    Quick(&'static str),
    QuickRows(Modes),
    Tabs,
}

/// A strip's table: runs of slots, a rule drawn between one and the next.
type Layout = &'static [&'static [Slot]];

/// Quick Access's Page section.
const ACCESS_PAGE: Layout = &[&[
    Slot::Row(Entry::Back),
    Slot::Row(Entry::Forward),
    Slot::Row(Entry::Reload),
    Slot::Row(Entry::Osk),
    Slot::Row(Entry::Run(Action::Bookmark)),
    Slot::Row(Entry::Leave),
]];

/// Quick Access's Page settings section.
const ACCESS_PAGE_SETTINGS: Layout = &[&[
    Slot::Row(Entry::Run(Action::Reader)),
    Slot::Quick("Theme"),
    Slot::Quick("Zoom"),
    Slot::Quick("Font size"),
    Slot::Quick("User agent"),
    Slot::Quick("Ad blocker"),
    Slot::QuickRows(Modes::Browser),
]];

/// Quick Access's Game Mode section.
const ACCESS_GAME_MODE: Layout = &[&[
    Slot::Row(Entry::Enter),
    Slot::Row(Entry::Exit),
    Slot::Quick("Scaling"),
    Slot::Quick("Shader"),
    Slot::Quick("Shader resolution"),
    Slot::Quick("Cursor"),
    Slot::Quick(settings::JS_ENGINE),
    Slot::QuickRows(Modes::Game),
    Slot::Row(Entry::InputMap),
]];

/// Quick Access over Home: how it shows its bookmarks, then the way out of a
/// launched one.
const ACCESS_HOME: Layout = &[&[Slot::QuickRows(Modes::Home), Slot::Row(Entry::Leave)]];
/// Put before the JS engine or font size row's value while A would reopen the
/// page.
const REOPEN_HINT: &str = "Reopen: ";

/// What heads the page's own rows when a tile's rows come first, and the
/// header without one.
const HOME_HEAD: &str = "Home";

/// Menu's list in the browser: the address, then every open tab.
const MENU_BROWSER: Layout = &[&[Slot::Row(Entry::Run(Action::Address))], &[Slot::Tabs]];

/// Menu's rail in the browser: a new tab and the Hub's sections in its order,
/// then the places and the way out of retsurf.
const MENU_RAIL: Layout = &[
    &[
        Slot::Row(Entry::NewTab),
        Slot::Row(Entry::List(Section::Tabs)),
        Slot::Row(Entry::List(Section::Bookmarks)),
        Slot::Row(Entry::List(Section::History)),
        Slot::Row(Entry::List(Section::Downloads)),
    ],
    &[
        Slot::Row(Entry::Run(Action::Home)),
        Slot::Row(Entry::Settings),
        Slot::Row(Entry::Quit),
    ],
];

/// Menu over a game: only what leaves the game where it is.
const MENU_GAME: Layout = &[&[Slot::Row(Entry::Settings), Slot::Row(Entry::Quit)]];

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
            Entry::List(section) => section.label(),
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
            Entry::Options(OptionsRow::Tags) => "Tags...",
            Entry::Options(OptionsRow::MoveLeft) => "Move left",
            Entry::Options(OptionsRow::MoveRight) => "Move right",
            Entry::Options(OptionsRow::Remove) => "Remove",
            Entry::Tab(_) => "Tab",
            Entry::NewTab => "New tab",
        }
    }

    /// What the row shows once armed, for a row that acts on a second press
    /// (see [`QuickAccess::confirm`]); `None` for a row that acts at once.
    pub fn confirm_hint(self) -> Option<&'static str> {
        match self {
            Entry::Quit => Some("press again to quit"),
            Entry::Reload => Some("press again to reload"),
            Entry::ResetSite => Some("press again to reset"),
            Entry::Run(Action::Bookmark) | Entry::Options(OptionsRow::Remove) => {
                Some("press again to remove")
            }
            _ => None,
        }
    }

    /// Whether A opens a screen of the row's own.
    pub fn opens(self) -> bool {
        matches!(self, Entry::InputMap | Entry::List(_) | Entry::Settings)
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
            _ if self.opens() => Press::Open,
            Entry::Quick(i) if matches!(Settings::fields()[i].kind, Kind::Bool { .. }) => {
                Press::Toggle
            }
            Entry::Run(Action::Reader) | Entry::Options(OptionsRow::Reader) => Press::Toggle,
            Entry::Quick(_) | Entry::Options(OptionsRow::LaunchAs) => Press::Next,
            Entry::Options(OptionsRow::Rename | OptionsRow::Tags) => Press::Edit,
            Entry::Run(Action::Address) => Press::Type,
            Entry::Tab(_) => Press::Show,
            _ => Press::Select,
        }
    }

    /// Whether the row has anything to do `over` what is on screen, with a
    /// bookmark `launched` or not.
    fn applies(self, over: Over, launched: bool) -> bool {
        let page = matches!(over, Over::Tab(mode) if mode != TabMode::Game);
        let game = over == Over::Tab(TabMode::Game);
        match self {
            Entry::Run(Action::Home) => over != Over::Home,
            // A launched bookmark has no address bar to type into.
            Entry::Run(Action::Address) => !launched,
            // Leaving the game's page would leave the game.
            Entry::Back | Entry::Forward => page,
            Entry::Enter | Entry::Run(Action::Reader) => page,
            Entry::Osk | Entry::InputMap => game,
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

/// What A does on a row, as the strip's footer names it.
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
    /// Reopens the page under the value the row shows.
    Reopen,
    /// Acts on a row pressed once already.
    Confirm,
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
            Press::Reopen => "reopen",
            Press::Confirm => "confirm",
        }
    }
}

/// The tables `strip` lists `over` a tab or Home, each with the section it
/// fills; one table, in no section, on a strip without sections.
fn tables(strip: Strip, over: Over) -> Vec<(Option<AccessSection>, Layout)> {
    match (strip, over) {
        (Strip::QuickAccess, Over::Home) => vec![(None, ACCESS_HOME)],
        (Strip::QuickAccess, Over::Tab(_)) => AccessSection::ALL
            .into_iter()
            .map(|section| (Some(section), section.layout()))
            .collect(),
        (Strip::Menu, Over::Tab(TabMode::Game)) => vec![(None, MENU_GAME)],
        (Strip::Menu, _) => vec![(None, MENU_BROWSER)],
    }
}

/// The runs of entries on `strip`'s rail `over` a tab or Home; none where it
/// has no rail.
fn rail_groups(strip: Strip, over: Over) -> Vec<Vec<Entry>> {
    let layout: Layout = match (strip, over) {
        (Strip::QuickAccess, _) | (Strip::Menu, Over::Tab(TabMode::Game)) => &[],
        (Strip::Menu, _) => MENU_RAIL,
    };
    expand(layout, over, &[])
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
        let above = (!rows.is_empty()).then_some(Break::Rule);
        let start = rows.len();
        rows.extend(group.into_iter().map(Row::new));
        rows[start].above = above;
    }
    rows
}

/// What the header reads over a tab: in Quick Access its site's bookmark
/// name, else `page`, else the strip's name; in Menu the strip's name.
fn header(strip: Strip, site: Option<SiteHead>, page: &str) -> String {
    let named = site.map(|site| site.name).filter(|name| !name.is_empty());
    match strip {
        Strip::QuickAccess => named
            .or(Some(page).filter(|page| !page.is_empty()))
            .unwrap_or(strip.name()),
        Strip::Menu => strip.name(),
    }
    .to_string()
}

/// [`Entry::Leave`]'s label for the bookmark named `launched`.
fn leave_label(launched: Option<&str>) -> String {
    let close = Entry::Leave.label();
    match launched {
        Some(name) if !name.is_empty() => format!("{close} {name}"),
        _ => close.to_string(),
    }
}

/// A bookmark's options rows: `manual` offers the moves, which mean nothing in
/// another order, and `game` drops the reader view, which a game cannot open in.
fn options_rows(manual: bool, game: bool) -> Vec<Entry> {
    OPTIONS
        .iter()
        .filter_map(|slot| match slot {
            Slot::Row(entry) => Some(*entry),
            Slot::Quick(_) | Slot::QuickRows(_) | Slot::Tabs => None,
        })
        .filter(|row| match row {
            Entry::Options(OptionsRow::MoveLeft | OptionsRow::MoveRight) => manual,
            Entry::Options(OptionsRow::Reader) => !game,
            _ => true,
        })
        .collect()
}

/// What parts one run of rows from the next.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Break {
    /// A line.
    Rule,
    /// A head naming the rows under it.
    Head(String),
}

/// One row of a strip: what it is, what parts it from the row above, and
/// what it shows.
#[derive(Clone, Debug)]
pub struct Row {
    pub entry: Entry,
    pub above: Option<Break>,
    /// What it reads in place of its entry's label.
    label: Option<String>,
    /// Its value as last read (empty for a row with none).
    value: String,
    /// Its on/off state, drawn as a switch in place of the value.
    flag: Option<bool>,
    /// Whether it holds a value of the shown site's own.
    own: bool,
}

impl Row {
    fn new(entry: Entry) -> Self {
        Self {
            entry,
            above: None,
            label: None,
            value: String::new(),
            flag: None,
            own: false,
        }
    }
}

/// What a strip opens over, as its rows show it.
pub struct Opening<'a> {
    pub strip: Strip,
    pub over: Over,
    /// The bookmark whose settings apply, if any.
    pub site: Option<SiteHead<'a>>,
    /// Whether the tab runs that bookmark.
    pub launched: bool,
    /// The shown page's site, for the header.
    pub page: &'a str,
    /// The shown page's address, for Menu's address row.
    pub address: &'a str,
    /// The JS preset the page opened with, while one is known.
    pub page_js: Option<&'a str>,
    /// The font size the page opened with, while one is known.
    pub page_font_size: Option<u32>,
    /// Whether the shown page is bookmarked.
    pub saved: bool,
    /// The name of the input map the game runs, over a game.
    pub input_map: Option<&'a str>,
    /// The tabs Menu lists, the latest shown first: the first is on
    /// screen.
    pub recent_tabs: &'a [TabRow<'a>],
}

/// An open tab as Menu lists it.
#[derive(Clone, Copy)]
pub struct TabRow<'a> {
    pub index: usize,
    pub title: &'a str,
}

#[cfg(test)]
impl Opening<'static> {
    /// `strip` over `over` with nothing else known.
    pub fn bare(strip: Strip, over: Over) -> Self {
        Self {
            strip,
            over,
            site: None,
            launched: false,
            page: "",
            address: "",
            page_js: None,
            page_font_size: None,
            saved: false,
            input_map: None,
            recent_tabs: &[],
        }
    }
}

pub struct QuickAccess {
    pub visible: bool,
    /// Whether the shown page is bookmarked.
    pub saved: bool,
    strip: Strip,
    /// The list's rows, then the rail's.
    rows: Vec<Row>,
    /// Where the rail's rows start; past the last row on a strip without one.
    rail_from: usize,
    /// How many rows at the list's top stay put while the rest scroll.
    pinned: usize,
    /// The row focused on the other side of the rail, where crossing back lands.
    parked: usize,
    /// The sections in the rail's order, each with where its rows start; none
    /// on a strip without them.
    sections: Vec<(AccessSection, usize)>,
    /// The shown section's place in `sections`.
    section: usize,
    /// Whether the strip is up over a game, whose last section is kept apart.
    over_game: bool,
    /// The section last shown over a page, where Quick Access opens next there.
    page_section: AccessSection,
    /// The section last shown over a game, where Quick Access opens next there.
    game_section: AccessSection,
    /// The global values a site's own stand in for, while one applies.
    global: Option<AppConfig>,
    selected: usize,
    /// A two-press row pressed once; any move disarms it.
    armed: Option<Entry>,
    /// The bookmark the options rows are open on.
    bookmark: Option<OptionsBookmark>,
    /// What the header reads: what the rows act on.
    title: String,
    /// The tab on screen, while Menu lists it.
    shown_tab: Option<usize>,
    /// The JS preset the page opened with, while one is known.
    page_js: Option<String>,
    /// The font size the page opened with, while one is known.
    page_font_size: Option<u32>,
    /// The row whose A reopens the page, while one would.
    reopen: Option<usize>,
}

impl QuickAccess {
    pub fn new() -> Self {
        Self {
            visible: false,
            saved: false,
            strip: Strip::QuickAccess,
            rows: Vec::new(),
            rail_from: 0,
            pinned: 0,
            parked: 0,
            sections: Vec::new(),
            section: 0,
            over_game: false,
            page_section: AccessSection::Page,
            game_section: AccessSection::Page,
            global: None,
            selected: 0,
            armed: None,
            bookmark: None,
            title: String::new(),
            shown_tab: None,
            page_js: None,
            page_font_size: None,
            reopen: None,
        }
    }

    /// Show the rows of what `opening` names, on the section last shown over
    /// such a tab, highlighting its first row.
    pub fn open(&mut self, opening: &Opening, config: &AppConfig) {
        let (strip, over) = (opening.strip, opening.over);
        // The address row stands for the shown tab, which then leaves the list.
        let address = Entry::Run(Action::Address);
        let stands_in = strip == Strip::Menu && address.applies(over, opening.launched);
        let tabs: Vec<usize> = opening
            .recent_tabs
            .iter()
            .skip(usize::from(stands_in))
            .map(|tab| tab.index)
            .collect();
        let mut tables: Vec<(Option<AccessSection>, Vec<Vec<Entry>>)> = tables(strip, over)
            .into_iter()
            .map(|(section, layout)| {
                let mut groups = expand(layout, over, &tabs);
                for group in &mut groups {
                    group.retain(|entry| entry.applies(over, opening.launched));
                }
                (section, groups)
            })
            .filter(|(_, groups)| groups.iter().any(|group| !group.is_empty()))
            .collect();
        let site = opening
            .site
            .filter(|_| strip == Strip::QuickAccess && over != Over::Home);
        if let Some(site) = site {
            // The site's reader view stands in for the tab's, in its place.
            for row in tables
                .iter_mut()
                .flat_map(|(_, groups)| groups.iter_mut().flatten())
            {
                if *row == Entry::Run(Action::Reader) {
                    *row = Entry::Options(OptionsRow::Reader);
                }
            }
            let settings = tables
                .iter_mut()
                .find(|(section, _)| *section != Some(AccessSection::Page))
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
        // Menu keeps its first run, the address, in reach above its tabs.
        let pinned = match strip {
            Strip::Menu => tables
                .first()
                .and_then(|(_, groups)| groups.first())
                .map_or(0, Vec::len),
            Strip::QuickAccess => 0,
        };
        let mut rows = Vec::new();
        let mut sections = Vec::new();
        for (section, groups) in tables {
            if let Some(section) = section {
                sections.push((section, rows.len()));
            }
            rows.extend(runs(groups));
        }
        let rail_from = rows.len();
        let mut rail = rail_groups(strip, over);
        for group in &mut rail {
            group.retain(|entry| entry.applies(over, opening.launched));
        }
        rows.extend(runs(rail));
        self.show(strip, rows, rail_from);
        self.pinned = pinned;
        self.sections = sections;
        self.over_game = over == Over::Tab(TabMode::Game);
        let last = *self.last_section();
        if let Some(at) = self
            .sections
            .iter()
            .position(|&(section, _)| section == last)
        {
            self.show_section(at);
        }
        self.title = header(strip, site, opening.page);
        self.global = site.map(|site| site.global.clone());
        self.set_overrides(site.map_or(0, |site| site.overrides));
        let launched = site.filter(|_| opening.launched).map(|site| site.name);
        self.set_label(Entry::Leave, leave_label(launched));
        for tab in opening.recent_tabs {
            self.set_label(Entry::Tab(tab.index), tab.title.to_string());
        }
        self.shown_tab = opening.recent_tabs.first().map(|tab| tab.index);
        // Home's search field starts empty, so its row keeps the hint.
        if over != Over::Home && !opening.address.is_empty() {
            self.set_label(address, opening.address.to_string());
        }
        if let Some(site) = site {
            self.bookmark = Some(OptionsBookmark {
                id: site.id.to_string(),
                naming: None,
            });
        }
        self.page_js = opening.page_js.map(str::to_string);
        self.page_font_size = opening.page_font_size;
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

    /// Show `rows` as `strip`, those from `rail_from` on its rail, highlighting
    /// the first, with no values yet.
    fn show(&mut self, strip: Strip, rows: Vec<Row>, rail_from: usize) {
        self.visible = true;
        self.saved = false;
        self.strip = strip;
        self.bookmark = None;
        self.page_js = None;
        self.page_font_size = None;
        self.reopen = None;
        self.selected = 0;
        self.armed = None;
        self.global = None;
        self.shown_tab = None;
        self.rows = rows;
        self.rail_from = rail_from;
        self.pinned = 0;
        self.parked = rail_from;
        self.sections.clear();
        self.section = 0;
    }

    /// Show Quick Access over Home: `tile`'s rows under its name in
    /// the header, then the page's own rows headed as the page.
    pub fn open_home(
        &mut self,
        tile: Option<HomeTile>,
        launched: Option<&str>,
        config: &AppConfig,
    ) {
        let mut rows: Vec<Row> = Vec::new();
        if let Some(tile) = &tile {
            rows.extend(
                options_rows(tile.manual, tile.game)
                    .into_iter()
                    .map(Row::new),
            );
        }
        let own_rows = rows.len();
        let page = expand(ACCESS_HOME, Over::Home, &[]).concat();
        rows.extend(
            page.into_iter()
                .filter(|entry| entry.applies(Over::Home, launched.is_some()))
                .map(Row::new),
        );
        if let Some(first) = rows.get_mut(own_rows).filter(|_| own_rows > 0) {
            first.above = Some(Break::Head(HOME_HEAD.to_string()));
        }
        let end = rows.len();
        self.show(Strip::QuickAccess, rows, end);
        self.set_label(Entry::Leave, leave_label(launched));
        self.refresh(config);
        self.title = tile
            .as_ref()
            .map_or_else(|| HOME_HEAD.to_string(), |tile| tile.site.clone());
        if let Some(tile) = tile {
            self.bookmark = Some(OptionsBookmark {
                id: tile.id,
                naming: None,
            });
        }
    }

    /// Show `entry` as a switch in state `on`.
    pub fn set_flag(&mut self, entry: Entry, on: bool) {
        if let Some(at) = self.position(entry) {
            self.rows[at].flag = Some(on);
        }
    }

    /// Focus `entry`'s row, when the strip has one.
    pub fn select_entry(&mut self, entry: Entry) {
        if let Some(at) = self.position(entry) {
            self.select(at);
        }
    }

    /// Show `value` beside `entry`, for a row whose state the config does not
    /// hold (a page's bookmark, the tab count).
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
        self.reopen = None;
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
            let mut value = settings::value_of(kind, config);
            if self.wants_reopen(entry, config) {
                value.insert_str(0, REOPEN_HINT);
                self.reopen = Some(at);
            }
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

    /// The tab on screen, while Menu lists it.
    pub fn shown_tab(&self) -> Option<usize> {
        self.shown_tab
    }

    /// What X does on the focused row, if anything.
    pub fn x_verb(&self) -> Option<&'static str> {
        match self.row() {
            Entry::Tab(_) => Some("close"),
            Entry::Run(Action::Address) if self.shown_tab.is_some() => Some("close"),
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

    /// Whether `row` is the JS engine or font size row set to another value
    /// than the page opened with, which A then reopens it in.
    pub fn wants_reopen(&self, row: Entry, config: &AppConfig) -> bool {
        let Entry::Quick(i) = row else {
            return false;
        };
        match Settings::fields()[i].label {
            settings::JS_ENGINE => self
                .page_js
                .as_deref()
                .is_some_and(|page| page != config.performance.js_preset),
            settings::PAGE_FONT_SIZE => self
                .page_font_size
                .is_some_and(|page| page != config.browser.page_font_size),
            _ => false,
        }
    }

    /// The bookmark the options rows are open on.
    pub fn bookmark_id(&self) -> Option<&str> {
        self.bookmark.as_ref().map(|b| b.id.as_str())
    }

    /// Rename what the rows act on.
    pub fn set_title(&mut self, title: String) {
        self.title = title;
    }

    /// What the strip's header reads.
    pub fn title(&self) -> &str {
        &self.title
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
    }

    pub fn strip(&self) -> Strip {
        self.strip
    }

    /// Move the highlight by `dy` rows along the list or the rail it is on,
    /// past either end to the other: the strips are short enough that the far
    /// row is nearer the other way round.
    pub fn move_sel(&mut self, dy: i32) {
        let side = match self.on_rail() {
            true => self.rail_from..self.rows.len(),
            false => self.list(),
        };
        self.selected = side.start + crate::list::wrap(self.selected - side.start, dy, side.len());
        self.armed = None;
    }

    /// The rows the list shows: the shown section's, else all before the rail.
    pub fn list(&self) -> std::ops::Range<usize> {
        let start = |at: usize| self.sections.get(at).map(|&(_, start)| start);
        match start(self.section) {
            Some(from) => from..start(self.section + 1).unwrap_or(self.rail_from),
            None => 0..self.rail_from,
        }
    }

    /// The shown section, on a strip with sections.
    pub fn section(&self) -> Option<AccessSection> {
        self.sections.get(self.section).map(|&(section, _)| section)
    }

    /// The strip's sections, in the rail's order.
    pub fn sections(&self) -> impl Iterator<Item = AccessSection> + '_ {
        self.sections.iter().map(|&(section, _)| section)
    }

    /// Show the section `delta` places along the rail, past either end to the
    /// other.
    pub fn switch_section(&mut self, delta: i32) {
        let at = crate::list::wrap(self.section, delta, self.sections.len());
        if at != self.section {
            self.show_section(at);
        }
    }

    /// Show `section`, when the strip has it.
    pub fn set_section(&mut self, section: AccessSection) {
        let at = self.sections().position(|shown| shown == section);
        if let Some(at) = at.filter(|&at| at != self.section) {
            self.show_section(at);
        }
    }

    /// Show the section at `at` in the rail, highlighting its first row.
    fn show_section(&mut self, at: usize) {
        self.section = at;
        self.selected = self.sections[at].1;
        self.armed = None;
        *self.last_section() = self.sections[at].0;
    }

    /// Where Quick Access opens next over what it is up over.
    fn last_section(&mut self) -> &mut AccessSection {
        match self.over_game {
            true => &mut self.game_section,
            false => &mut self.page_section,
        }
    }

    /// Right moves the highlight onto the rail, Left back to the list, each
    /// onto the row last focused there.
    pub fn cross(&mut self, dx: i32) {
        let rail = self.rail_from < self.rows.len();
        if rail && (dx > 0) != self.on_rail() {
            std::mem::swap(&mut self.selected, &mut self.parked);
            self.armed = None;
        }
    }

    /// Highlight row `index`, showing its section.
    pub fn select(&mut self, index: usize) {
        if index < self.rows.len() && index != self.selected {
            if (index >= self.rail_from) != self.on_rail() {
                self.parked = self.selected;
            }
            let section = self.sections.iter().rposition(|&(_, from)| from <= index);
            if let Some(at) = section.filter(|&at| at != self.section) {
                self.show_section(at);
            }
            self.selected = index;
            self.armed = None;
        }
    }

    /// Where the rail's rows start in [`Self::rows`]; their end on a strip
    /// without one.
    pub fn rail_start(&self) -> usize {
        self.rail_from
    }

    /// What the footer says A does: on the rail the focused row's name, or what
    /// its press armed; elsewhere [`Self::press`]'s verb.
    pub fn press_hint(&self) -> &str {
        match (self.on_rail(), self.value(self.selected)) {
            (false, _) => self.press().verb(),
            (true, "") => self.label(self.selected),
            (true, armed) => armed,
        }
    }

    /// Whether row `index` was pressed once and waits for its second press.
    pub fn armed_at(&self, index: usize) -> bool {
        self.rows
            .get(index)
            .is_some_and(|row| self.armed == Some(row.entry))
    }

    /// How many rows at the list's top stay put while the rest scroll.
    pub fn pinned(&self) -> usize {
        self.pinned
    }

    /// Whether the highlight is on the rail.
    pub fn on_rail(&self) -> bool {
        (self.rail_from..self.rows.len()).contains(&self.selected)
    }

    /// A on a two-press row: arms it, or disarms it and returns `true` when
    /// it already was.
    pub fn confirm(&mut self, row: Entry) -> bool {
        let confirmed = self.armed == Some(row);
        self.armed = (!confirmed).then_some(row);
        confirmed
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn label(&self, index: usize) -> &str {
        match self.rows.get(index) {
            Some(row) => row.label.as_deref().unwrap_or(row.entry.label()),
            None => "",
        }
    }

    pub fn value(&self, index: usize) -> &str {
        let Some(row) = self.rows.get(index) else {
            return "";
        };
        if let Some(hint) = (self.armed == Some(row.entry))
            .then(|| row.entry.confirm_hint())
            .flatten()
        {
            return hint;
        }
        self.typed(row.entry).unwrap_or(&row.value)
    }

    /// What the keyboard is typing, when it types for `entry`'s row.
    fn typed(&self, entry: Entry) -> Option<&str> {
        let (what, text) = self.bookmark.as_ref()?.naming.as_ref()?;
        (entry == Entry::Options(what.row())).then_some(text.as_str())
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

    /// What A does on the focused row.
    pub fn press(&self) -> Press {
        let row = self.row();
        match row {
            _ if self.armed == Some(row) && row.confirm_hint().is_some() => Press::Confirm,
            _ if self.reopen == Some(self.selected) => Press::Reopen,
            _ => row.press(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(mode: TabMode) -> QuickAccess {
        let mut panel = QuickAccess::new();
        panel.open(
            &Opening::bare(Strip::QuickAccess, Over::Tab(mode)),
            &AppConfig::default(),
        );
        panel
    }

    /// The rows `strip` shows `over` what is on screen, no site's bookmark
    /// applying.
    fn entries(strip: Strip, over: Over, launched: bool) -> Vec<Entry> {
        let mut panel = QuickAccess::new();
        panel.open(
            &Opening {
                launched,
                ..Opening::bare(strip, over)
            },
            &AppConfig::default(),
        );
        entries_of(&panel)
    }

    /// What `panel` shows, row by row.
    fn entries_of(panel: &QuickAccess) -> Vec<Entry> {
        panel.rows().iter().map(|row| row.entry).collect()
    }

    /// What parts `panel`'s runs of rows, by the row each sits over.
    fn breaks_of(panel: &QuickAccess) -> Vec<(usize, Break)> {
        let rows = panel.rows().iter().enumerate();
        rows.filter_map(|(at, row)| Some((at, row.above.clone()?)))
            .collect()
    }

    /// The labels of the shown section's rows.
    fn listed(panel: &QuickAccess) -> Vec<&str> {
        panel.list().map(|at| panel.label(at)).collect()
    }

    #[test]
    fn the_highlight_starts_on_the_first_row_and_wraps_in_its_section() {
        let mut panel = open(TabMode::Game);
        assert_eq!(panel.row(), Entry::Reload);
        assert_eq!(panel.label(1), "On-screen keyboard");
        panel.move_sel(-1);
        assert_eq!(panel.row(), Entry::Run(Action::Bookmark));
        panel.move_sel(1);
        assert_eq!(panel.row(), Entry::Reload);
        let mut panel = open(TabMode::Page);
        assert_eq!(panel.row(), Entry::Back);
        panel.move_sel(-1);
        assert_eq!(panel.row(), Entry::Run(Action::Bookmark));
    }

    /// Over a page the sections are what acts on it, what sets it and Game
    /// Mode; over a game the page's settings drop out. No rule parts a section.
    #[test]
    fn each_section_lists_its_rows() {
        let shown = |mode: TabMode| {
            let mut panel = open(mode);
            assert!(breaks_of(&panel).is_empty(), "{mode:?}");
            let sections: Vec<AccessSection> = panel.sections().collect();
            let mut lists = Vec::new();
            for section in sections {
                panel.set_section(section);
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
                (
                    AccessSection::Page,
                    rows(&["Back", "Forward", "Reload", "Bookmark"])
                ),
                (
                    AccessSection::PageSettings,
                    rows(&[
                        "Reader view",
                        "Theme",
                        "Zoom",
                        "Font size",
                        "User agent",
                        "Ad blocker"
                    ])
                ),
                (
                    AccessSection::GameMode,
                    rows(&[
                        "Enter game mode",
                        "Scaling",
                        "Shader resolution",
                        "Cursor",
                        "JS engine"
                    ])
                ),
            ]
        );
        assert_eq!(
            shown(TabMode::Game),
            [
                (
                    AccessSection::Page,
                    rows(&["Reload", "On-screen keyboard", "Bookmark"])
                ),
                (
                    AccessSection::GameMode,
                    rows(&[
                        "Exit game mode",
                        "Scaling",
                        "Shader resolution",
                        "Cursor",
                        "JS engine",
                        "Input map"
                    ])
                ),
            ]
        );
    }

    /// L1/R1 step the sections round, each shown on its first row; Up/Down
    /// keep to it. A page and a game each reopen on the section
    /// last shown over one; Menu and Home have none.
    #[test]
    fn the_last_section_shown_is_where_quick_access_reopens() {
        let config = AppConfig::default();
        let page = Opening::bare(Strip::QuickAccess, Over::Tab(TabMode::Page));
        let game = Opening::bare(Strip::QuickAccess, Over::Tab(TabMode::Game));
        let mut panel = QuickAccess::new();
        panel.open(&page, &config);
        assert_eq!(panel.section(), Some(AccessSection::Page));
        panel.switch_section(1);
        assert_eq!(panel.section(), Some(AccessSection::PageSettings));
        assert_eq!(panel.row(), Entry::Run(Action::Reader));
        panel.switch_section(-2);
        assert_eq!(panel.row(), Entry::Enter);
        panel.move_sel(-1);
        assert_eq!(panel.label(panel.selected()), settings::JS_ENGINE);
        panel.open(&game, &config);
        assert_eq!(panel.section(), Some(AccessSection::Page));
        assert!(!panel.confirm(Entry::Reload));
        panel.set_section(AccessSection::GameMode);
        assert_eq!(panel.row(), Entry::Exit);
        panel.set_section(AccessSection::Page);
        assert!(!panel.confirm(Entry::Reload));
        panel.open(&page, &config);
        assert_eq!(panel.section(), Some(AccessSection::GameMode));
        assert_eq!(panel.row(), Entry::Enter);
        panel.open(&game, &config);
        assert_eq!(panel.section(), Some(AccessSection::Page));
        // Focusing a row elsewhere shows its section.
        panel.select_entry(Entry::InputMap);
        assert_eq!(panel.section(), Some(AccessSection::GameMode));
        assert_eq!(panel.row(), Entry::InputMap);
        panel.open(
            &Opening::bare(Strip::Menu, Over::Tab(TabMode::Page)),
            &config,
        );
        panel.switch_section(1);
        assert_eq!(panel.section(), None);
        assert_eq!(panel.list(), 0..panel.rail_start());
        panel.open_home(None, None, &config);
        assert_eq!(panel.section(), None);
    }

    #[test]
    fn each_mode_lists_its_own_rows() {
        let game = entries(Strip::QuickAccess, Over::Tab(TabMode::Game), false);
        let browser = entries(Strip::QuickAccess, Over::Tab(TabMode::Page), false);
        assert!(game.contains(&Entry::Exit) && !game.contains(&Entry::Enter));
        assert!(browser.contains(&Entry::Enter) && !browser.contains(&Entry::Exit));
        assert!(!browser.contains(&Entry::Osk) && !game.contains(&Entry::Back));
        let has = |rows: &[Entry], label| rows.iter().any(|row| row.label() == label);
        // Game Mode is set up over a page too.
        assert!(has(&game, "Scaling") && has(&browser, "Scaling"));
        assert!(has(&browser, "Theme") && !has(&game, "Theme"));
        // A game keeps its page, so only bookmarking it runs from its strip.
        assert!(!game.iter().any(|row| {
            matches!(row, Entry::List(_))
                || matches!(row, Entry::Run(action) if *action != Action::Bookmark)
        }));
        // Actions in Quick Access, places to go in Menu.
        let door = |row: &Entry| {
            matches!(
                row,
                Entry::List(_)
                    | Entry::Settings
                    | Entry::Quit
                    | Entry::Tab(_)
                    | Entry::NewTab
                    | Entry::Run(Action::Home | Action::Address)
            )
        };
        assert!(!browser.iter().any(door));
        let menu = entries(Strip::Menu, Over::Tab(TabMode::Page), false);
        assert!(menu.iter().all(door));
        let bookmark = options_rows(true, false);
        assert!(bookmark.iter().all(|row| matches!(row, Entry::Options(_))));
        assert_eq!(
            entries(Strip::Menu, Over::Tab(TabMode::Game), false),
            [Entry::Settings, Entry::Quit]
        );
        assert!(!game.contains(&Entry::Settings));
        // An ellipsis marks a row that asks for text before it acts.
        for row in game.iter().chain(&browser).chain(&menu).chain(&bookmark) {
            let asks = matches!(row.press(), Press::Edit | Press::Type);
            assert_eq!(row.label().ends_with("..."), asks, "{row:?}");
        }
    }

    /// Home has no page to act on: its strip is its own settings.
    #[test]
    fn home_lists_only_its_quick_rows() {
        let home = entries(Strip::QuickAccess, Over::Home, false);
        assert!(home.iter().all(|row| matches!(row, Entry::Quick(_))));
        assert!(home.iter().any(|row| row.label() == "Sort"));
        assert!(!home.iter().any(|row| row.label() == "Theme"));
        // Menu goes everywhere a page's does, short of where it already is.
        let mut menu = entries(Strip::Menu, Over::Tab(TabMode::Page), false);
        menu.retain(|row| *row != Entry::Run(Action::Home));
        assert_eq!(entries(Strip::Menu, Over::Home, false), menu);
    }

    #[test]
    fn the_reader_row_shows_whether_the_tab_is_in_it() {
        fn reader_row(panel: &QuickAccess) -> (&str, Option<bool>) {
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
    fn a_launched_bookmark_ends_the_page_section_in_its_way_out() {
        let game = entries(Strip::QuickAccess, Over::Tab(TabMode::Game), true);
        assert!(game.contains(&Entry::Leave) && !game.contains(&Entry::Exit));
        let mut app = QuickAccess::new();
        app.open(
            &Opening {
                launched: true,
                ..Opening::bare(Strip::QuickAccess, Over::Tab(TabMode::Page))
            },
            &AppConfig::default(),
        );
        assert_eq!(app.section(), Some(AccessSection::Page));
        assert_eq!(listed(&app).last(), Some(&Entry::Leave.label()));
        let menu = entries(Strip::Menu, Over::Tab(TabMode::Page), true);
        assert!(!menu.contains(&Entry::Leave));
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
        let at = |panel: &QuickAccess, label: &str| {
            (0..panel.rows().len())
                .find(|&i| panel.label(i) == label)
                .expect("a site's page row")
        };
        let mut panel = QuickAccess::new();
        let site = SiteHead {
            global: &global,
            overrides: 2,
            ..itch()
        };
        panel.open(
            &Opening {
                site: Some(site),
                ..Opening::bare(Strip::QuickAccess, over)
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
                ..Opening::bare(Strip::QuickAccess, over)
            },
            &global,
        );
        assert!(!entries_of(&panel).contains(&Entry::ResetSite));
        panel.open(&Opening::bare(Strip::QuickAccess, over), &config);
        assert!(!(0..panel.rows().len()).any(|i| panel.own(i)));
    }

    /// A site leaves every row of the tab's where it was: its reader view takes
    /// the tab's place, launch (outside a game) and reset end the first
    /// section that sets something.
    #[test]
    fn a_site_keeps_the_tabs_rows_in_place() {
        let config = AppConfig::default();
        let tabs = [
            (TabMode::Page, false, AccessSection::PageSettings),
            (TabMode::Game, true, AccessSection::GameMode),
        ];
        for (mode, launched, settings) in tabs {
            let over = Over::Tab(mode);
            let mut panel = QuickAccess::new();
            panel.open(
                &Opening {
                    launched,
                    page: "example.com",
                    ..Opening::bare(Strip::QuickAccess, over)
                },
                &config,
            );
            let plain = entries_of(&panel);
            let sections: Vec<AccessSection> = panel.sections().collect();
            panel.set_section(settings);
            let end = panel.list().end;
            assert_eq!(panel.title(), "example.com");
            assert_eq!(panel.bookmark_id(), None);
            panel.open(
                &Opening {
                    site: Some(itch()),
                    launched,
                    page: "example.com",
                    ..Opening::bare(Strip::QuickAccess, over)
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
            assert_eq!(panel.sections().collect::<Vec<_>>(), sections);
            assert_eq!(panel.title(), "itch.io");
            assert_eq!(panel.bookmark_id(), Some("itch"));
        }
    }

    /// A game's site shows neither how it launches nor a reader view.
    #[test]
    fn a_games_site_shows_neither_launch_nor_reader_view() {
        let mut panel = QuickAccess::new();
        let over = Over::Tab(TabMode::Game);
        panel.open(
            &Opening {
                site: Some(itch()),
                launched: true,
                ..Opening::bare(Strip::QuickAccess, over)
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
                ..Opening::bare(Strip::Menu, over)
            },
            &AppConfig::default(),
        );
        assert_eq!(panel.title(), Strip::Menu.name());
        assert!(!entries_of(&panel)
            .iter()
            .any(|r| matches!(r, Entry::Options(_))));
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
        let mut panel = QuickAccess::new();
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
                ..Opening::bare(Strip::QuickAccess, over)
            },
            &AppConfig::default(),
        );
        let leave = |panel: &QuickAccess| {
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
                ..Opening::bare(Strip::QuickAccess, over)
            },
            &AppConfig::default(),
        );
        assert_eq!(panel.label(leave(&panel)), "Close");
    }

    fn tile(manual: bool, game: bool) -> HomeTile {
        HomeTile {
            id: "a".into(),
            site: "a.example".into(),
            manual,
            game,
        }
    }

    /// Over Home a focused tile's rows lead, each section headed,
    /// and the page's rows close.
    #[test]
    fn a_tile_leads_quick_access_over_home() {
        let mut panel = QuickAccess::new();
        panel.open_home(Some(tile(true, false)), None, &AppConfig::default());
        let options = options_rows(true, false);
        assert_eq!(&entries_of(&panel)[..options.len()], &options[..]);
        assert!(entries_of(&panel)[options.len()..]
            .iter()
            .all(|row| matches!(row, Entry::Quick(_))));
        assert_eq!(
            breaks_of(&panel),
            [(options.len(), Break::Head(HOME_HEAD.to_string()))]
        );
        assert_eq!(panel.title(), "a.example");
        panel.set_title("B".into());
        assert_eq!(panel.title(), "B");
        panel.open_home(None, None, &AppConfig::default());
        assert!(breaks_of(&panel).is_empty());
        assert_eq!(panel.title(), HOME_HEAD);
        assert!(panel
            .rows()
            .iter()
            .all(|row| matches!(row.entry, Entry::Quick(_))));
    }

    #[test]
    fn the_options_move_only_in_the_manual_order() {
        let mut panel = QuickAccess::new();
        let moves =
            |panel: &QuickAccess| entries_of(panel).contains(&Entry::Options(OptionsRow::MoveLeft));
        panel.open_home(Some(tile(true, false)), None, &AppConfig::default());
        assert!(moves(&panel) && panel.bookmark_id() == Some("a"));
        panel.open_home(Some(tile(false, true)), None, &AppConfig::default());
        assert!(!moves(&panel));
        assert!(!entries_of(&panel).contains(&Entry::Options(OptionsRow::Reader)));
        let rename = panel
            .rows()
            .iter()
            .position(|row| row.entry == Entry::Options(OptionsRow::Rename))
            .expect("every options strip renames");
        panel.start_naming(OptionsText::Name, "Typed".into());
        assert_eq!(panel.value(rename), "Typed");
        panel.take_naming();
        assert_eq!(panel.value(rename), "");
        panel.close();
        assert_eq!(panel.bookmark_id(), None);
    }

    #[test]
    fn quitting_takes_a_second_press() {
        let mut panel = QuickAccess::new();
        panel.open(
            &Opening::bare(Strip::Menu, Over::Tab(TabMode::Page)),
            &AppConfig::default(),
        );
        panel.cross(1);
        panel.move_sel(-1);
        assert_eq!(panel.row(), Entry::Quit);
        assert!(!panel.confirm(Entry::Quit));
        assert_eq!(panel.value(panel.selected()), "press again to quit");
        panel.move_sel(-1);
        panel.move_sel(1);
        assert!(!panel.confirm(Entry::Quit));
        assert!(panel.confirm(Entry::Quit));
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
        assert!(!stepper("Reload"));
    }

    /// Reload arms like Quit, and arming one row never confirms another.
    #[test]
    fn reloading_takes_a_second_press_of_its_own() {
        let mut panel = open(TabMode::Game);
        assert_eq!(panel.row(), Entry::Reload);
        assert!(!panel.confirm(Entry::Reload));
        assert_eq!(panel.value(panel.selected()), "press again to reload");
        assert!(!panel.confirm(Entry::Quit));
        assert!(!panel.confirm(Entry::Reload));
        assert!(panel.confirm(Entry::Reload));
        // A row that stays up once confirmed drops its hint.
        assert_eq!(panel.value(panel.selected()), "");
        assert!(!panel.confirm(Entry::Reload));
    }

    /// Regression: removing the page's bookmark closed the panel before its
    /// second press.
    #[test]
    fn the_bookmark_row_arms_its_removal() {
        let mut panel = open(TabMode::Page);
        let row = Entry::Run(Action::Bookmark);
        panel.select_entry(row);
        assert!(!panel.confirm(row));
        assert_eq!(panel.value(panel.selected()), "press again to remove");
        assert!(panel.confirm(row));
    }

    /// [`crate::event::bindings::REQUIRED`] counts on Menu to reach the
    /// settings wherever it opens.
    #[test]
    fn menu_reaches_the_settings_everywhere() {
        let overs = [
            Over::Tab(TabMode::Page),
            Over::Tab(TabMode::Reader),
            Over::Tab(TabMode::Game),
            Over::Home,
        ];
        for over in overs {
            for launched in [false, true] {
                let menu = entries(Strip::Menu, over, launched);
                assert!(menu.contains(&Entry::Settings), "{over:?}");
            }
        }
    }

    /// A rule parts Menu's tabs from the rows over them, and the runs of its
    /// rail; over a game Menu is one run.
    #[test]
    fn a_rule_parts_menus_runs() {
        let mut panel = QuickAccess::new();
        let tabs = [
            TabRow {
                index: 0,
                title: "A",
            },
            TabRow {
                index: 1,
                title: "B",
            },
        ];
        let menu = Opening {
            recent_tabs: &tabs,
            ..Opening::bare(Strip::Menu, Over::Tab(TabMode::Page))
        };
        panel.open(&menu, &AppConfig::default());
        let at = |entry| {
            let rows = entries_of(&panel);
            rows.iter()
                .position(|row| *row == entry)
                .expect("a page's Menu row")
        };
        let rules = [Entry::Tab(1), Entry::Run(Action::Home)];
        assert_eq!(breaks_of(&panel), rules.map(|row| (at(row), Break::Rule)));
        let game = Opening::bare(Strip::Menu, Over::Tab(TabMode::Game));
        panel.open(&game, &AppConfig::default());
        assert!(breaks_of(&panel).is_empty());
    }

    /// Menu pins its address row, which stands for the shown tab, over every
    /// other tab, the latest first; A shows a tab, X closes it, the shown one on
    /// the address row. Without that row the shown tab is listed and none pinned.
    #[test]
    fn menu_lists_every_tab() {
        let titles = ["Shown", "Before", "B", "C", "D", "E"];
        let tabs: Vec<TabRow> = titles
            .iter()
            .enumerate()
            .map(|(index, &title)| TabRow { index, title })
            .collect();
        let menu = |over, launched| Opening {
            address: "https://example.com/a",
            launched,
            recent_tabs: &tabs,
            ..Opening::bare(Strip::Menu, over)
        };
        let listed = |panel: &QuickAccess| -> Vec<usize> {
            let rows = entries_of(panel);
            rows.iter()
                .filter_map(|row| match row {
                    Entry::Tab(index) => Some(*index),
                    _ => None,
                })
                .collect()
        };
        let address = Entry::Run(Action::Address);
        let mut panel = QuickAccess::new();
        panel.open(
            &menu(Over::Tab(TabMode::Page), false),
            &AppConfig::default(),
        );
        assert_eq!(listed(&panel), (1..tabs.len()).collect::<Vec<_>>());
        let at = |entry| entries_of(&panel).iter().position(|row| *row == entry);
        let before = at(Entry::Tab(1)).expect("Menu lists the latest others");
        assert_eq!((before, panel.pinned()), (1, 1));
        assert_eq!(panel.row(), address);
        assert_eq!(panel.label(0), "https://example.com/a");
        assert_eq!(
            (panel.press(), panel.x_verb()),
            (Press::Type, Some("close"))
        );
        assert_eq!(panel.label(before), "Before");
        assert_eq!(panel.shown_tab(), Some(0));
        panel.select(before);
        assert_eq!(
            (panel.press(), panel.x_verb()),
            (Press::Show, Some("close"))
        );
        panel.open(&menu(Over::Home, false), &AppConfig::default());
        assert_eq!(panel.label(0), address.label());
        panel.open(&menu(Over::Tab(TabMode::Page), true), &AppConfig::default());
        assert!(!entries_of(&panel).contains(&address));
        assert_eq!(listed(&panel), (0..tabs.len()).collect::<Vec<_>>());
        assert_eq!((panel.pinned(), panel.label(0)), (0, "Shown"));
        assert_eq!(open(TabMode::Page).pinned(), 0);
    }

    /// Menu's places sit on its rail: Right crosses onto it and Left back,
    /// each onto the row last focused there, and Up/Down keep to their side.
    /// On the rail the footer names the focused row, or what its press armed.
    #[test]
    fn the_rail_holds_menus_places() {
        let tabs = [
            TabRow {
                index: 0,
                title: "A",
            },
            TabRow {
                index: 1,
                title: "B",
            },
        ];
        let mut panel = QuickAccess::new();
        panel.open(
            &Opening {
                recent_tabs: &tabs,
                ..Opening::bare(Strip::Menu, Over::Tab(TabMode::Page))
            },
            &AppConfig::default(),
        );
        assert_eq!(
            entries_of(&panel)[panel.rail_start()..],
            [
                Entry::NewTab,
                Entry::List(Section::Tabs),
                Entry::List(Section::Bookmarks),
                Entry::List(Section::History),
                Entry::List(Section::Downloads),
                Entry::Run(Action::Home),
                Entry::Settings,
                Entry::Quit,
            ]
        );
        panel.move_sel(-1);
        assert_eq!(panel.row(), Entry::Tab(1));
        panel.cross(-1);
        assert_eq!(panel.row(), Entry::Tab(1));
        assert_eq!(panel.press_hint(), Press::Show.verb());
        panel.cross(1);
        assert_eq!(panel.row(), Entry::NewTab);
        assert_eq!(panel.press_hint(), Entry::NewTab.label());
        panel.move_sel(-1);
        panel.cross(1);
        assert_eq!(panel.row(), Entry::Quit);
        assert!(!panel.confirm(Entry::Quit));
        assert_eq!(panel.press_hint(), "press again to quit");
        assert!(panel.armed_at(panel.selected()));
        panel.cross(-1);
        assert_eq!(panel.row(), Entry::Tab(1));
        panel.cross(1);
        assert_eq!((panel.row(), panel.press_hint()), (Entry::Quit, "Quit"));
        // A click across parks the side it leaves.
        panel.cross(-1);
        panel.select(panel.rail_start() + 2);
        assert_eq!(panel.row(), Entry::List(Section::Bookmarks));
        panel.cross(-1);
        assert_eq!(panel.row(), Entry::Tab(1));
        // Quick Access's rail is its sections, which Left/Right never reach.
        let mut access = open(TabMode::Page);
        access.cross(1);
        assert_eq!(access.row(), Entry::Back);
    }

    /// The header names the page's site, else the strip; Menu always
    /// names itself.
    #[test]
    fn the_header_names_what_the_rows_act_on() {
        let mut panel = QuickAccess::new();
        let over = Over::Tab(TabMode::Page);
        let config = AppConfig::default();
        panel.open(
            &Opening {
                page: "example.com",
                ..Opening::bare(Strip::QuickAccess, over)
            },
            &config,
        );
        assert_eq!(panel.title(), "example.com");
        panel.open(&Opening::bare(Strip::QuickAccess, over), &config);
        assert_eq!(panel.title(), Strip::QuickAccess.name());
        let removed = SiteHead {
            id: "a",
            name: "",
            ..itch()
        };
        panel.open(
            &Opening {
                site: Some(removed),
                page: "example.com",
                ..Opening::bare(Strip::QuickAccess, over)
            },
            &config,
        );
        assert_eq!(panel.title(), "example.com");
        panel.open(
            &Opening {
                page: "example.com",
                ..Opening::bare(Strip::Menu, over)
            },
            &config,
        );
        assert_eq!(panel.title(), Strip::Menu.name());
    }

    /// What the footer says A does follows the focused row and its state.
    #[test]
    fn the_press_follows_the_focused_row() {
        let press_on = |panel: &mut QuickAccess, label: &str| {
            let at = (0..panel.rows().len()).find(|&i| panel.label(i) == label);
            panel.select(at.expect("a tab strip row"));
            panel.press()
        };
        let mut panel = open(TabMode::Page);
        assert_eq!(press_on(&mut panel, "Reload"), Press::Select);
        assert_eq!(press_on(&mut panel, "Ad blocker"), Press::Toggle);
        assert_eq!(press_on(&mut panel, "Reader view"), Press::Toggle);
        assert_eq!(press_on(&mut panel, "User agent"), Press::Next);
        assert_eq!(press_on(&mut panel, "Font size"), Press::Next);
        let config = AppConfig::default();
        let page = Opening {
            page_font_size: Some(config.browser.page_font_size + 1),
            ..Opening::bare(Strip::QuickAccess, Over::Tab(TabMode::Page))
        };
        panel.open(&page, &config);
        assert_eq!(press_on(&mut panel, "Font size"), Press::Reopen);
        let mut panel = open(TabMode::Game);
        assert_eq!(press_on(&mut panel, "JS engine"), Press::Next);
        // The game opened under another preset than the one in force.
        let opened = format!("not-{}", config.performance.js_preset);
        let game = Opening {
            page_js: Some(&opened),
            ..Opening::bare(Strip::QuickAccess, Over::Tab(TabMode::Game))
        };
        panel.open(&game, &config);
        assert_eq!(press_on(&mut panel, "JS engine"), Press::Reopen);
        assert_eq!(press_on(&mut panel, "Input map"), Press::Open);
        assert_eq!(press_on(&mut panel, "Reload"), Press::Select);
        panel.confirm(Entry::Reload);
        assert_eq!(panel.press(), Press::Confirm);
    }

    /// Opening fills the rows whose values it names.
    #[test]
    fn opening_fills_what_it_names() {
        let value_of = |panel: &QuickAccess, entry: Entry| {
            let at = entries_of(panel).iter().position(|row| *row == entry);
            panel
                .value(at.expect("the strip shows the row"))
                .to_string()
        };
        let mut panel = QuickAccess::new();
        let game = Opening {
            saved: true,
            input_map: Some("Keyboard (WASD)"),
            ..Opening::bare(Strip::QuickAccess, Over::Tab(TabMode::Game))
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
            ACCESS_PAGE,
            ACCESS_PAGE_SETTINGS,
            ACCESS_GAME_MODE,
            ACCESS_HOME,
            MENU_BROWSER,
            MENU_RAIL,
            MENU_GAME,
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
            .expect("the game's strip carries the input map");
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
