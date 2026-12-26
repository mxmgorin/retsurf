//! Tab lifecycle on [`AppBrowser`]: opening, closing, switching, and restoring
//! a saved session. All tabs share one rendering context, so exactly one is
//! shown at a time.

use super::tab_order::{
    cap_victim, carry_to, focus_after_close, insert_at, nth_space, space_numbers, step_in_space,
    step_space,
};
use super::{AppBrowser, MAX_SPACES, SpaceId, Tab, TabMode, UnloadReason, Unloaded};
use crate::config::AppConfig;
use crate::data::session::{SavedTabs, TabInfo};
use ::url::Url;
use servo::WebView;

impl AppBrowser {
    /// Number of open tabs.
    #[inline]
    pub fn tab_count(&self) -> usize {
        self.inner.tabs.borrow().len()
    }

    /// Index of the tab currently shown. Always in range: closing the last tab
    /// replaces it rather than leaving none.
    #[inline]
    pub fn active_tab(&self) -> usize {
        self.inner.active.get()
    }

    /// Each open tab's space, in tab order.
    pub fn tab_spaces(&self) -> Vec<SpaceId> {
        self.inner.spaces()
    }

    /// A snapshot of the open tabs for the tab lists.
    pub fn tabs(&self) -> Vec<TabInfo> {
        let tabs = self.inner.tabs.borrow();
        let standing = Standing::of(&tabs, self.inner.active.get());
        (0..tabs.len()).map(|i| standing.info(&tabs, i)).collect()
    }

    /// [`Self::tabs`] for the tab at `index` alone; `None` with no such tab.
    pub fn tab_info(&self, index: usize) -> Option<TabInfo> {
        let tabs = self.inner.tabs.borrow();
        let standing = Standing::of(&tabs, self.inner.active.get());
        (index < tabs.len()).then(|| standing.info(&tabs, index))
    }

    /// Build a webview loading `url` (with the shared per-webview setup), or
    /// `None` if the URL won't parse. It is not shown or focused — the callers
    /// decide whether the new tab is foreground or background.
    fn build_tab(&self, url: &str) -> Option<servo::WebView> {
        let url = Url::parse(url).ok()?;
        let builder =
            servo::WebViewBuilder::new(&self.inner.servo, self.inner.rendering_ctx.clone())
                .url(url);
        Some(
            self.inner
                .build_webview(builder, self.inner.clone(), self.inner.clone()),
        )
    }

    /// Reopen the shown tab at `url` in a fresh webview, whose pages start new
    /// runtimes with the JS preset of now; the tab keeps its state, but not its
    /// history. `false` when `url` won't parse.
    pub fn reopen_active(&self, url: &str) -> bool {
        self.reopen_tab(self.inner.active.get(), url)
    }

    /// Unload the tab at `index` for `page`, out of Game Mode: the shown tab
    /// into a placeholder (see [`Self::reopen_active`]), a hidden one into no
    /// webview at all. `false` when there is no such tab.
    pub fn unload_tab(&self, index: usize, page: &Unloaded) -> bool {
        if index != self.inner.active.get() {
            return self.inner.unload_hidden(index, page);
        }
        if !self.reopen_tab(index, &page.link()) {
            return false;
        }
        if let Some(tab) = self.inner.tabs.borrow_mut().get_mut(index) {
            let state = &mut tab.state;
            state.mode = TabMode::Page;
            // Ahead of the placeholder's commit: a session saved now must not
            // reopen the page.
            state.page_url = page.link();
            state.unloaded = Some(page.clone());
            state.heading = None;
        }
        true
    }

    /// Give the unloaded tab at `index` a webview before it is shown: its page
    /// again after an idle unload, else the placeholder whose card says why it
    /// went. No-op for a tab that has one.
    fn load_unloaded(&self, index: usize) {
        let page = match self.inner.tabs.borrow().get(index) {
            Some(tab) if tab.webview.is_none() => {
                (tab.state.unloaded.clone()).expect("a tab loses its webview only to an unload")
            }
            _ => return,
        };
        let page_again = (page.reason == UnloadReason::Idle)
            .then(|| self.build_tab(&page.url))
            .flatten();
        let reloads = page_again.is_some();
        let webview = page_again.unwrap_or_else(|| {
            self.build_tab(&page.link())
                .expect("a placeholder link is a URL")
        });
        let now = self.inner.in_force();
        let mut tabs = self.inner.tabs.borrow_mut();
        let Some(tab) = tabs.get_mut(index) else {
            return;
        };
        tab.webview = Some(webview);
        let state = &mut tab.state;
        state.loading = true;
        state.loaded = Some(now);
        if reloads {
            state.page_url = page.url.clone();
            state.heading = Some(page.url);
            state.unloaded = None;
        }
    }

    /// Show the tab at `index`, loaded first when it holds no webview, and make
    /// it the active one.
    fn show_tab(&self, index: usize) {
        self.load_unloaded(index);
        let tabs = self.inner.tabs.borrow();
        let webview = tabs[index].webview.as_ref().expect("loaded above");
        webview.show();
        webview.set_focused(true);
        self.inner.activate(&tabs, index);
    }

    /// Load the page the shown tab's placeholder stands for again, in a fresh
    /// webview; `false` off a placeholder.
    pub fn retry_unloaded(&self, config: &AppConfig) -> bool {
        let Some(page) = self.unloaded() else {
            return false;
        };
        if !self.reopen_active(&page.url) {
            return false;
        }
        self.set_active_zoom(config.browser.page_zoom);
        true
    }

    /// [`Self::reopen_active`] for the tab at `index`, shown or not.
    fn reopen_tab(&self, index: usize, url: &str) -> bool {
        let Some(webview) = self.build_tab(url) else {
            return false;
        };
        let now = self.inner.in_force();
        let shown = index == self.inner.active.get();
        let mut tabs = self.inner.tabs.borrow_mut();
        let Some(tab) = tabs.get_mut(index) else {
            return false;
        };
        if shown {
            if let Some(cur) = &tab.webview {
                cur.hide();
                cur.set_focused(false);
            }
            webview.show();
            webview.set_focused(true);
        }
        let old = tab.webview.replace(webview);
        let state = &mut tab.state;
        state.loading = true;
        state.heading = Some(url.to_string());
        state.loaded = Some(now);
        state.reader_checked.clear();
        if state.mode == TabMode::Reader {
            state.mode = TabMode::Page;
        }
        drop(tabs);
        // Dropping the webview closes it in Servo, which may call back in.
        drop(old);
        self.inner.repaint_pending.set(true);
        true
    }

    /// Open a new tab at `url` and make it the active (shown) one.
    pub fn open_tab(&mut self, url: &str) {
        let Some(webview) = self.build_tab(url) else {
            return;
        };
        let space = self.inner.current_space();
        self.inner.adopt_tab(Tab::loading(webview, url, space));
        self.inner.unload_past_limit();
    }

    /// Open a new tab at `url` at the end of the space numbered `space`, or of
    /// a new space after the last with `None` (the last once [`MAX_SPACES`] are
    /// open), and show it.
    pub fn open_tab_in(&mut self, url: &str, space: Option<usize>) {
        let Some(webview) = self.build_tab(url) else {
            return;
        };
        let spaces = self.inner.spaces();
        let space = space.and_then(|number| nth_space(&spaces, number));
        let space = space.unwrap_or_else(|| self.inner.space_past_last(&spaces));
        self.inner.adopt_tab(Tab::loading(webview, url, space));
        self.inner.unload_past_limit();
    }

    /// Open `url` in a new hidden tab, unloaded until first shown.
    pub fn open_tab_background(&mut self, url: &str) {
        // A link to a file downloads instead: a new webview's load skips the
        // navigation check that would catch it.
        let Ok(parsed) = Url::parse(url) else {
            return;
        };
        if self.inner.is_download_url(&parsed) {
            let referer = super::delegate::referer_for(self.state().page_url());
            self.inner.queue_download(&parsed, referer);
            return;
        }
        let page = Unloaded {
            url: url.to_string(),
            title: String::new(),
            reason: UnloadReason::Idle,
        };
        let tab = Tab::unloaded(page, self.inner.current_space());
        self.inner.stamp(&tab);
        // At the end of the shown tab's space, so after it: the shown index holds.
        let at = insert_at(&self.inner.spaces(), &tab.space);
        self.inner.tabs.borrow_mut().insert(at, tab);
    }

    /// Whether a hidden tab holds a page that could be unloaded.
    pub fn hidden_loaded(&self) -> bool {
        let active = self.inner.active.get();
        (self.inner.tabs.borrow().iter().enumerate()).any(|(at, tab)| can_unload(at, tab, active))
    }

    /// Unload every hidden tab holding a page, to load again when shown;
    /// returns how many.
    pub fn unload_hidden_tabs(&self) -> usize {
        let candidates = unloadable(&self.inner.tabs.borrow(), self.inner.active.get());
        let victims: Vec<usize> = (0..candidates.len()).filter(|&i| candidates[i]).collect();
        for &victim in &victims {
            let page = idle_page(&self.inner.tabs.borrow()[victim]);
            self.inner.unload_hidden(victim, &page);
        }
        victims.len()
    }

    /// Adopt an edited `[performance] loaded_tabs`, unloading the hidden tabs
    /// past it.
    pub fn set_loaded_tabs(&self, limit: u32) {
        self.inner.loaded_tabs.set(limit as usize);
        self.inner.unload_past_limit();
    }

    /// Turning icons off frees the stored ones; turning them on shows each
    /// tab's from its next load.
    pub fn set_page_icons(&self, on: bool) {
        self.inner.page_icons.set(on);
        if !on {
            for tab in self.inner.tabs.borrow_mut().iter_mut() {
                tab.favicon = None;
            }
        }
    }

    /// Turning thumbnails off frees the kept ones; turning them on keeps each
    /// tab's from when it next leaves the screen.
    pub fn set_thumbnails(&self, on: bool) {
        self.inner.thumbnails.set(on);
        if !on {
            for tab in self.inner.tabs.borrow_mut().iter_mut() {
                tab.thumbnail = None;
            }
        }
    }

    /// Keep the shown tab's page as its thumbnail now, while thumbnails are on.
    pub fn capture_thumbnail(&self) {
        self.inner.capture_active();
    }

    /// Reopen a saved session (see [`crate::data::session`]): a tab per URL in its
    /// space, past unparseable URLs, with `active` shown and the rest unloaded.
    /// `false` when nothing was restored. Startup only: it assumes an empty tab list.
    pub fn restore_tabs(&mut self, saved: &SavedTabs) -> bool {
        let urls = saved.urls;
        // A record that does not cover every tab reads as one space.
        let number = |at: usize| match saved.spaces.len() == urls.len() {
            // Tabs past the last space allowed join it.
            true => saved.spaces[at].min(MAX_SPACES - 1),
            false => 0,
        };
        let parses = |at: &usize| {
            let parses = Url::parse(&urls[*at]).is_ok();
            if !parses {
                log::warn!("session: dropping unparseable url `{}`", urls[*at]);
            }
            parses
        };
        let kept: Vec<usize> = (0..urls.len()).filter(parses).collect();
        if kept.is_empty() {
            return false;
        }
        let shown = shown_index(&kept, saved.active);
        log::info!("session: restoring {} tabs, showing {shown}", kept.len());

        // A space per run of one number, so a space's tabs sit side by side.
        let mut runs: Option<(usize, SpaceId)> = None;
        let mut tabs = self.inner.tabs.borrow_mut();
        for &at in &kept {
            let space = match runs {
                Some((n, space)) if n == number(at) => space,
                _ => self.inner.new_space(),
            };
            runs = Some((number(at), space));
            let page = Unloaded::parse(&urls[at]).unwrap_or_else(|| Unloaded {
                url: urls[at].clone(),
                title: saved.titles.get(at).cloned().unwrap_or_default(),
                reason: UnloadReason::Idle,
            });
            let tab = Tab::unloaded(page, space);
            // Each space's tab shown last before the one shown now, stamped last.
            if saved.current.contains(&at) {
                self.inner.stamp(&tab);
            }
            tabs.push(tab);
        }
        drop(tabs);
        self.show_tab(shown);
        self.inner.repaint_pending.set(true);
        true
    }

    /// Drop every tab and open a fresh one at `url` — the tab half of clearing
    /// browsing data (dropping a `WebView` closes it in Servo).
    pub fn reset_tabs(&mut self, url: &str) {
        self.inner.tabs.borrow_mut().clear();
        self.inner.active.set(0);
        self.open_tab(url);
    }

    /// Switch the shown tab to `index` (no-op if out of range or already active).
    pub fn switch_to(&self, index: usize) {
        let active = self.inner.active.get();
        if index >= self.tab_count() || index == active {
            return;
        }
        self.inner.capture_active();
        self.inner.hide_active();
        self.show_tab(index);
        self.inner.unload_past_limit();
        self.inner.repaint_pending.set(true);
    }

    /// Switch the active tab by `delta` positions within its space, wrapping
    /// around (e.g. -1 for the previous tab, +1 for the next). No-op alone in it.
    pub fn cycle_tab(&self, delta: i32) {
        let spaces = self.inner.spaces();
        if spaces.is_empty() {
            return;
        }
        self.switch_to(step_in_space(&spaces, self.inner.active.get(), delta));
    }

    /// Switch to the space `delta` places along, wrapping around, showing its tab
    /// shown last. No-op with one space.
    pub fn cycle_space(&self, delta: i32) {
        let stamps: Vec<u64> = (self.inner.tabs.borrow().iter())
            .map(|tab| tab.shown.get())
            .collect();
        let spaces = self.inner.spaces();
        if let Some(to) = step_space(&stamps, &spaces, self.inner.active.get(), delta) {
            self.switch_to(to);
        }
    }

    /// The space of the tab at `at`.
    pub fn tab_space(&self, at: usize) -> Option<SpaceId> {
        self.inner.tabs.borrow().get(at).map(|tab| tab.space)
    }

    /// Move the tab at `at` `delta` places along its space, past either end to
    /// the other; returns where it lands.
    pub fn move_tab(&self, at: usize, delta: i32) -> usize {
        let spaces = self.inner.spaces();
        let Some(&space) = spaces.get(at) else {
            return at;
        };
        self.relocate(at, step_in_space(&spaces, at, delta), space)
    }

    /// Carry the tab at `at` to the end of the space `delta` places along, or of
    /// a new one past the last (see `carry_to`); returns where it lands.
    pub fn carry_tab(&self, at: usize, delta: i32) -> usize {
        let mut spaces = self.inner.spaces();
        if at >= spaces.len() {
            return at;
        }
        let to = carry_to(&spaces, at, delta).and_then(|number| nth_space(&spaces, number));
        let to = to.unwrap_or_else(|| self.inner.space_past_last(&spaces));
        spaces.remove(at);
        self.relocate(at, insert_at(&spaces, &to), to)
    }

    /// Put the tab at `at` back at `index` in `space`, where it was; returns
    /// `index`.
    pub fn place_tab(&self, at: usize, index: usize, space: SpaceId) -> usize {
        self.relocate(at, index, space)
    }

    /// Take the tab at `at` out and put it at `index` of the tabs left, in
    /// `space`, the shown tab staying shown; returns where it lands.
    fn relocate(&self, at: usize, index: usize, space: SpaceId) -> usize {
        let mut tabs = self.inner.tabs.borrow_mut();
        let Some(shown) = tabs
            .get(self.inner.active.get())
            .and_then(|tab| tab.webview.as_ref())
            .map(WebView::id)
        else {
            return at;
        };
        let mut tab = tabs.remove(at);
        tab.space = space;
        let index = index.min(tabs.len());
        tabs.insert(index, tab);
        let active =
            (tabs.iter()).position(|tab| tab.webview.as_ref().map(WebView::id) == Some(shown));
        self.inner
            .active
            .set(active.expect("moving a tab closes none"));
        drop(tabs);
        self.inner.repaint_pending.set(true);
        index
    }

    /// Close the tab at `index`. Closing the last one leaves a fresh tab at
    /// `start` instead of no tab at all. If the active tab is closed, the one
    /// shown or opened last becomes active and is shown.
    pub fn close_tab(&self, index: usize, start: &str) {
        if self.tab_count() == 1 && index == 0 {
            self.replace_last_tab(start);
            return;
        }
        self.remove_tab(index);
    }

    /// Swap the sole open tab for a new one at `start`: dropping the old WebView
    /// closes it in Servo, so its document and history go with it.
    fn replace_last_tab(&self, start: &str) {
        let Some(webview) = self.build_tab(start) else {
            log::warn!("failed to parse the start page `{start}`");
            return;
        };
        let space = self.inner.current_space();
        self.inner.tabs.borrow_mut().clear();
        self.inner.adopt_tab(Tab::loading(webview, start, space));
    }

    /// Drop the tab at `index`, keeping at least one open.
    fn remove_tab(&self, index: usize) {
        let mut tabs = self.inner.tabs.borrow_mut();
        if index >= tabs.len() || tabs.len() == 1 {
            return;
        }
        let active = self.inner.active.get();
        let was_active = index == active;
        let stamps: Vec<u64> = tabs.iter().map(|tab| tab.shown.get()).collect();
        let spaces: Vec<SpaceId> = tabs.iter().map(|tab| tab.space).collect();
        // Removing the WebView drops it, which closes it in Servo (see `Drop`).
        tabs.remove(index);

        let new_active = if was_active {
            focus_after_close(&stamps, &spaces, index)
                .expect("another tab is left: the last one stays")
        } else if index < active {
            active - 1
        } else {
            active
        };
        drop(tabs);
        match was_active {
            true => self.show_tab(new_active),
            false => self.inner.activate(&self.inner.tabs.borrow(), new_active),
        }
        self.inner.repaint_pending.set(true);
    }
}

impl super::AppBrowserInner {
    /// Hide and unfocus the shown tab's webview, and drop it when it shows a
    /// placeholder: hidden, it has no page to keep.
    pub(super) fn hide_active(&self) {
        let Some(cur) = self.active_webview() else {
            return;
        };
        cur.hide();
        cur.set_focused(false);
        drop(cur);
        let mut tabs = self.tabs.borrow_mut();
        let old = match tabs.get_mut(self.active.get()) {
            Some(tab) if tab.state.unloaded.is_some() => tab.webview.take(),
            _ => None,
        };
        drop(tabs);
        // Dropping the webview closes it in Servo, which may call back in.
        drop(old);
    }

    /// [`AppBrowser::unload_tab`] for a hidden tab.
    fn unload_hidden(&self, index: usize, page: &Unloaded) -> bool {
        let mut tabs = self.tabs.borrow_mut();
        let Some(tab) = tabs.get_mut(index) else {
            return false;
        };
        let old = tab.webview.take();
        tab.page_images.get_mut().clear();
        tab.cleaned.get_mut().take();
        let state = &mut tab.state;
        // Game Mode comes back with an idle tab's page; a card shows in none.
        if page.reason != UnloadReason::Idle || state.mode == TabMode::Reader {
            state.mode = TabMode::Page;
        }
        state.page_url = page.link();
        state.unloaded = Some(page.clone());
        state.heading = None;
        state.loading = false;
        state.fullscreen = false;
        state.reader_checked.clear();
        drop(tabs);
        // Dropping the webview closes it in Servo, which may call back in.
        drop(old);
        true
    }

    /// Unload the hidden tabs used longest ago while more than `[performance]
    /// loaded_tabs` hold a page (`0` is unlimited).
    pub(super) fn unload_past_limit(&self) {
        let limit = self.loaded_tabs.get();
        if limit == 0 {
            return;
        }
        loop {
            let tabs = self.tabs.borrow();
            if tabs.iter().filter(|tab| holds_page(tab)).count() <= limit {
                return;
            }
            let stamps: Vec<u64> = tabs.iter().map(|tab| tab.shown.get()).collect();
            let candidates = unloadable(&tabs, self.active.get());
            let Some(victim) = cap_victim(&stamps, &candidates) else {
                return;
            };
            let page = idle_page(&tabs[victim]);
            drop(tabs);
            log::info!("loaded tab limit {limit}: unloading tab {victim}");
            self.unload_hidden(victim, &page);
        }
    }
}

/// Where the open tabs stand among each other: which is shown, each one's
/// space by number, and when each was last shown or opened.
struct Standing {
    active: usize,
    numbers: Vec<usize>,
    stamps: Vec<u64>,
}

impl Standing {
    fn of(tabs: &[Tab], active: usize) -> Self {
        let spaces: Vec<SpaceId> = tabs.iter().map(|tab| tab.space).collect();
        Self {
            active,
            numbers: space_numbers(&spaces),
            stamps: tabs.iter().map(|tab| tab.shown.get()).collect(),
        }
    }

    /// Whether tab `i`'s space shows it: the tab shown or opened there last.
    fn current(&self, i: usize) -> bool {
        let space = (0..self.numbers.len()).filter(|&at| self.numbers[at] == self.numbers[i]);
        space.max_by_key(|&at| (self.stamps[at], at)) == Some(i)
    }

    /// The snapshot of the tab at `i` of `tabs`.
    fn info(&self, tabs: &[Tab], i: usize) -> TabInfo {
        let tab = &tabs[i];
        TabInfo {
            title: tab.title(),
            url: tab.state.shown_url().to_string(),
            unloaded: tab.state.unloaded.clone(),
            active: i == self.active,
            launched: tab.state.launched.is_some(),
            space: self.numbers[i],
            current: self.current(i),
            favicon: tab.favicon.clone(),
            thumbnail: tab.thumbnail.clone(),
        }
    }
}

/// What unloading `tab` idle leaves it standing for.
fn idle_page(tab: &Tab) -> Unloaded {
    Unloaded {
        url: tab.state.site_url().to_string(),
        title: tab.title(),
        reason: UnloadReason::Idle,
    }
}

/// Whether `tab` holds a page: a webview showing one, not a placeholder.
fn holds_page(tab: &Tab) -> bool {
    tab.webview.is_some() && tab.state.unloaded.is_none()
}

/// Whether the tab at `at`, with `active` shown, may unload: hidden, holding a
/// page, and with an address to load it from again.
fn can_unload(at: usize, tab: &Tab, active: usize) -> bool {
    at != active && holds_page(tab) && !tab.state.site_url().is_empty()
}

/// [`can_unload`] for each of `tabs`.
fn unloadable(tabs: &[Tab], active: usize) -> Vec<bool> {
    (tabs.iter().enumerate())
        .map(|(at, tab)| can_unload(at, tab, active))
        .collect()
}

/// Which restored tab to show: the saved `active` one, or the nearest earlier
/// survivor when its URL was skipped. `kept` holds their saved positions.
fn shown_index(kept: &[usize], active: usize) -> usize {
    kept.iter().rposition(|&i| i <= active).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The restored tabs keep their saved order, so the shown one is the saved
    /// index shifted back by however many earlier URLs were dropped.
    #[test]
    fn shown_index_follows_the_dropped_tabs() {
        assert_eq!(shown_index(&[0, 1, 2], 2), 2);
        assert_eq!(shown_index(&[1, 3], 3), 1);
        assert_eq!(shown_index(&[0, 2, 4], 4), 2);
    }

    /// The saved active tab itself may be the one dropped: show the nearest
    /// earlier survivor, or the first tab when none precedes it.
    #[test]
    fn shown_index_falls_back_when_the_active_tab_is_dropped() {
        assert_eq!(shown_index(&[0, 3], 2), 0);
        assert_eq!(shown_index(&[2, 3], 1), 0);
    }
}
