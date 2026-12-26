//! The tab session: which URLs were open and which was shown, persisted to
//! `session.toml` in the user data dir for `[browser] restore_tabs`.
//! Snapshotted on the main loop's flush throttle and at exit, not per
//! navigation.
//!
//! A restore leaves a mark file on disk until its tabs have run for
//! [`RESTORE_SETTLE`] or the app leaves on purpose. A launch that finds the mark
//! knows the last one died reopening those tabs, and skips them once.

use crate::browser::Unloaded;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const FILE: &str = "session.toml";

/// The mark of a restore under way.
const RESTORING: &str = "session.restoring";

/// How long restored tabs run under the mark: a death within it is blamed on them.
const RESTORE_SETTLE: Duration = Duration::from_secs(60);

/// A read-only snapshot of a tab: what the session records, and what the tab
/// lists show.
pub struct TabInfo {
    /// Page title, falling back to the URL (then "New tab") when unknown.
    pub title: String,
    /// The page the tab is on, whether loaded or unloaded (the bookmark target
    /// for Y on the tabs screen); may be empty for a freshly opened tab that
    /// hasn't navigated yet.
    pub url: String,
    /// The page it stands for without holding it, while unloaded.
    pub unloaded: Option<Unloaded>,
    /// Whether this is the currently shown tab.
    pub active: bool,
    /// Whether it runs a bookmark as an app or a game.
    pub launched: bool,
    /// Its space's number, counted from 0 in their order.
    pub space: usize,
    /// Whether its space shows it: the tab shown or opened there last.
    pub current: bool,
    pub favicon: Option<crate::browser::Favicon>,
    /// Its page as last painted, kept for the tab grid.
    pub thumbnail: Option<crate::browser::Thumbnail>,
}

/// On-disk shape (a TOML table can't be a bare array, so wrap the list).
#[derive(Default, PartialEq, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    urls: Vec<String>,
    /// Index into `urls` of the tab that was shown; clamped on restore.
    #[serde(default)]
    active: usize,
    /// Each tab's space number; empty for one space.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    spaces: Vec<usize>,
    /// Each space's tab shown last, as an index into `urls`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    current: Vec<usize>,
    /// Each tab's title, for the tabs that come back unloaded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    titles: Vec<String>,
}

/// The tabs a session reopens.
pub struct SavedTabs<'a> {
    pub urls: &'a [String],
    /// Index into `urls` of the tab shown.
    pub active: usize,
    /// Each tab's space number; empty for one space.
    pub spaces: &'a [usize],
    /// Each space's tab shown last, as an index into `urls`; empty when unknown.
    pub current: &'a [usize],
    /// Each tab's title; any may be missing.
    pub titles: &'a [String],
}

/// How the saved tabs came back at launch.
#[derive(Debug, PartialEq)]
pub enum Reopen {
    Restored,
    /// The last launch died restoring them; left closed this once.
    Skipped,
    /// None reopened: `restore_tabs` off, or none saved that would open.
    Nothing,
}

pub struct Session {
    dir: super::DataDir,
    /// What is on disk, so an unchanged tab list writes nothing.
    saved: Store,
    /// When the restore under way settles; `None` while no mark is ours.
    settles_at: Option<Instant>,
}

impl Session {
    /// Load the stored session; a missing or invalid file yields no tabs.
    pub fn load() -> Self {
        Self::load_in(super::DataDir::user())
    }

    /// [`Self::load`] from `dir`.
    fn load_in(dir: super::DataDir) -> Self {
        Self {
            saved: dir.load::<Store>(FILE),
            dir,
            settles_at: None,
        }
    }

    /// Reopen the saved tabs through `restore` unless `enabled` is off, which drops
    /// them, or the last launch died restoring them; returns which it was. `restore`
    /// opens the tabs given and reports whether any did.
    pub fn reopen(&mut self, enabled: bool, restore: impl FnOnce(&SavedTabs) -> bool) -> Reopen {
        let failed = self.take_failed_restore();
        if !enabled {
            self.discard();
            return Reopen::Nothing;
        }
        if failed && !self.saved.urls.is_empty() {
            log::warn!("session: the last launch died restoring its tabs; not reopening them");
            return Reopen::Skipped;
        }
        self.begin_restore();
        let saved = SavedTabs {
            urls: &self.saved.urls,
            active: self.saved.active,
            spaces: &self.saved.spaces,
            current: &self.saved.current,
            titles: &self.saved.titles,
        };
        if restore(&saved) {
            return Reopen::Restored;
        }
        self.end_restore();
        Reopen::Nothing
    }

    /// Whether the last launch died before its restored tabs settled. Takes the
    /// mark off, so a failed restore skips one launch.
    fn take_failed_restore(&mut self) -> bool {
        let failed = std::path::Path::new(&self.dir.path(RESTORING)).exists();
        if failed {
            self.dir.remove(RESTORING, "restore mark");
        }
        failed
    }

    /// Leave the mark for a restore about to start.
    fn begin_restore(&mut self) {
        match std::fs::write(self.dir.path(RESTORING), "") {
            Ok(()) => self.settles_at = Some(Instant::now() + RESTORE_SETTLE),
            Err(e) => log::warn!("could not write restore mark: {e}"),
        }
    }

    /// Take the mark off if the restore has settled by `now`.
    pub fn settle_restore(&mut self, now: Instant) {
        if self.settles_at.is_some_and(|at| at <= now) {
            self.end_restore();
        }
    }

    /// Take the mark off now, settled or not.
    pub fn end_restore(&mut self) {
        if self.settles_at.take().is_some() {
            self.dir.remove(RESTORING, "restore mark");
        }
    }

    /// The tabs to reopen, in their original order.
    pub fn urls(&self) -> &[String] {
        &self.saved.urls
    }

    /// Persist a snapshot of the open tabs; an unchanged list writes nothing,
    /// so the throttle can call this every tick.
    pub fn record(&mut self, tabs: &[TabInfo]) {
        let next = snapshot(tabs);
        if next == self.saved {
            return;
        }
        if self.dir.save(FILE, &next, "session") {
            self.saved = next;
        }
    }

    /// Forget the stored session (`restore_tabs` off), so it can't resurface
    /// when the setting is turned back on.
    pub fn discard(&mut self) {
        if self.saved == Store::default() {
            return;
        }
        self.saved = Store::default();
        self.dir.remove(FILE, "session");
    }
}

/// The session-worthy tabs: those with a loaded URL (a tab still on its first
/// load has none), with the active index and the spaces remapped past the ones
/// dropped. A launched bookmark is recorded as Home, so it cannot start itself.
fn snapshot(tabs: &[TabInfo]) -> Store {
    let mut urls = Vec::with_capacity(tabs.len());
    let mut active = 0;
    let mut spaces: Vec<usize> = Vec::with_capacity(tabs.len());
    let mut current = Vec::new();
    let mut titles = Vec::with_capacity(tabs.len());
    // The kept tabs' spaces, numbered again past any left empty.
    let mut last = None;
    for tab in tabs {
        if tab.url.is_empty() {
            continue;
        }
        if last != Some(tab.space) {
            last = Some(tab.space);
            spaces.push(spaces.last().map_or(0, |number| number + 1));
            current.push(urls.len());
        } else {
            spaces.push(*spaces.last().expect("a space was pushed for this one"));
        }
        if tab.current {
            *current.last_mut().expect("a space was pushed for this one") = urls.len();
        }
        if tab.active {
            active = urls.len();
        }
        // An unloaded tab is saved as its placeholder, not as its page.
        let (url, title) = match (tab.launched, &tab.unloaded) {
            (true, _) => (crate::browser::HOME_URL.to_string(), String::new()),
            (false, Some(page)) => (page.link(), tab.title.clone()),
            (false, None) => (tab.url.clone(), tab.title.clone()),
        };
        urls.push(url);
        titles.push(title);
    }
    // One space needs no record of it.
    if current.len() < 2 {
        spaces.clear();
        current.clear();
    }
    Store {
        urls,
        active,
        spaces,
        current,
        titles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(url: &str, active: bool) -> TabInfo {
        TabInfo {
            title: String::new(),
            url: url.to_string(),
            unloaded: None,
            active,
            launched: false,
            space: 0,
            current: active,
            favicon: None,
            thumbnail: None,
        }
    }

    /// Two spaces record each tab's and the tab each shows; one space records
    /// neither, so an old file reads the same.
    #[test]
    fn snapshot_records_the_spaces() {
        let spaced = |url: &str, space: usize, current: bool| TabInfo {
            space,
            current,
            ..tab(url, false)
        };
        let tabs = [
            spaced("https://a", 0, false),
            spaced("https://b", 0, true),
            spaced("", 1, true),
            spaced("https://c", 2, true),
        ];
        let store = snapshot(&tabs);
        assert_eq!(store.urls, ["https://a", "https://b", "https://c"]);
        assert_eq!((store.spaces, store.current), (vec![0, 0, 1], vec![1, 2]));
        let one = snapshot(&[spaced("https://a", 0, true)]);
        assert!(one.spaces.is_empty() && one.current.is_empty());
    }

    /// A tab that never finished a load has no URL to save; the active index
    /// must follow the tabs that survive, not their old positions.
    #[test]
    fn snapshot_drops_tabs_without_a_url_and_remaps_active() {
        let tabs = [
            tab("", false),
            tab("https://a", false),
            tab("", false),
            tab("https://b", true),
        ];
        let store = snapshot(&tabs);

        assert_eq!(store.urls, ["https://a", "https://b"]);
        assert_eq!(store.active, 1);
    }

    #[test]
    fn a_launched_tab_comes_back_as_home() {
        let mut game = tab("https://game.example/", true);
        game.launched = true;
        let store = snapshot(&[tab("https://a", false), game]);
        assert_eq!(store.urls, ["https://a", crate::browser::HOME_URL]);
    }

    /// An unloaded tab is saved as its placeholder, so it comes back as one.
    #[test]
    fn snapshot_saves_an_unloaded_tab_as_its_placeholder() {
        let page = Unloaded {
            url: "https://a/".to_string(),
            title: "A".to_string(),
            reason: crate::browser::UnloadReason::Idle,
        };
        let unloaded = TabInfo {
            unloaded: Some(page.clone()),
            ..tab("https://a/", false)
        };
        assert_eq!(snapshot(&[unloaded]).urls, [page.link()]);
    }

    /// Titles go with their tabs; a launched bookmark comes back as Home, untitled.
    #[test]
    fn snapshot_records_the_titles() {
        let mut game = tab("https://game.example/", false);
        game.launched = true;
        game.title = "Game".to_string();
        let titled = TabInfo {
            title: "A".to_string(),
            ..tab("https://a", true)
        };
        assert_eq!(snapshot(&[titled, game]).titles, ["A", ""]);
    }

    /// Quitting while the active tab is still blank leaves the highlight on the
    /// first restored tab rather than a dropped index.
    #[test]
    fn snapshot_without_an_active_url_falls_back_to_the_first() {
        let store = snapshot(&[tab("https://a", false), tab("", true)]);

        assert_eq!(store.urls, ["https://a"]);
        assert_eq!(store.active, 0);
    }

    /// An empty data dir of the test's own, ending in a separator.
    fn data_dir(name: &str) -> String {
        let dir =
            std::env::temp_dir().join(format!("retsurf-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the temp dir is writable");
        format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR)
    }

    fn load(dir: &str) -> Session {
        Session::load_in(crate::data::DataDir(dir.to_string()))
    }

    /// A data dir whose saved session holds two tabs, the second shown.
    fn saved(name: &str) -> String {
        let dir = data_dir(name);
        load(&dir).record(&[tab("https://a", false), tab("https://b", true)]);
        dir
    }

    fn opens(_: &SavedTabs) -> bool {
        true
    }

    fn opens_none(_: &SavedTabs) -> bool {
        false
    }

    fn not_asked(_: &SavedTabs) -> bool {
        panic!("restore asked for")
    }

    #[test]
    fn the_saved_tabs_reopen() {
        let dir = saved("reopen");
        let reopen = load(&dir).reopen(true, |saved| {
            assert_eq!(saved.urls, ["https://a", "https://b"]);
            assert_eq!(saved.active, 1);
            true
        });
        assert_eq!(reopen, Reopen::Restored);
    }

    #[test]
    fn a_launch_that_died_restoring_skips_the_tabs_once() {
        let dir = saved("died");
        // Dropped with the mark still on: the launch died.
        load(&dir).reopen(true, opens);
        let skipped = load(&dir).reopen(true, not_asked);
        assert_eq!(skipped, Reopen::Skipped);
        assert_eq!(load(&dir).reopen(true, opens), Reopen::Restored);
    }

    #[test]
    fn a_settled_restore_is_no_failure() {
        let dir = saved("settled");
        let mut session = load(&dir);
        session.reopen(true, opens);
        session.settle_restore(Instant::now() + RESTORE_SETTLE);
        assert_eq!(load(&dir).reopen(true, opens), Reopen::Restored);
    }

    #[test]
    fn a_restore_ended_on_exit_is_no_failure() {
        let dir = saved("exit");
        let mut session = load(&dir);
        session.reopen(true, opens);
        session.end_restore();
        assert_eq!(load(&dir).reopen(true, opens), Reopen::Restored);
    }

    #[test]
    fn a_restore_that_opens_nothing_is_no_failure() {
        let dir = saved("nothing");
        let reopen = load(&dir).reopen(true, opens_none);
        assert_eq!(reopen, Reopen::Nothing);
        assert_eq!(load(&dir).reopen(true, opens), Reopen::Restored);
    }

    #[test]
    fn off_drops_the_saved_tabs() {
        let dir = saved("off");
        let reopen = load(&dir).reopen(false, not_asked);
        assert_eq!(reopen, Reopen::Nothing);
        assert!(load(&dir).urls().is_empty());
    }

    #[test]
    fn a_failure_with_no_tabs_saved_is_not_reported() {
        let dir = data_dir("empty");
        load(&dir).reopen(true, opens);
        let reopen = load(&dir).reopen(true, opens_none);
        assert_eq!(reopen, Reopen::Nothing);
    }
}
