//! The settings a page takes when it loads and keeps until its next load. What
//! a page loaded with, set against what is in force now, names the settings a
//! reload would change.

use super::engine::effective_user_agent;
use crate::config::{AppConfig, PageTheme};

/// A setting a page takes when it loads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PageValue {
    PageTheme,
    FontSize,
    UserAgent,
    AdBlocker,
    JsPreset,
}

impl PageValue {
    /// The setting's name, as its quick row reads.
    pub fn label(self) -> &'static str {
        match self {
            PageValue::PageTheme => "Page theme",
            PageValue::FontSize => "Font size",
            PageValue::UserAgent => "User agent",
            PageValue::AdBlocker => "Ad blocker",
            PageValue::JsPreset => "JS preset",
        }
    }
}

/// A value for every [`PageValue`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PageValues {
    /// The JS preset's id.
    pub js_preset: String,
    pub font_size: u32,
    pub theme: PageTheme,
    pub user_agent: String,
    pub adblock: bool,
}

impl PageValues {
    /// The values `config` puts in force.
    pub fn of(config: &AppConfig) -> Self {
        Self {
            js_preset: config.performance.js_preset.clone(),
            font_size: config.browser.page_font_size,
            theme: config.browser.page_theme,
            user_agent: effective_user_agent(&config.browser),
            adblock: config.adblock.enabled,
        }
    }

    /// The settings whose value in `in_force` differs from these, in
    /// [`PageValue`] order.
    pub fn stale(&self, in_force: &PageValues) -> Vec<PageValue> {
        [
            (PageValue::PageTheme, self.theme != in_force.theme),
            (PageValue::FontSize, self.font_size != in_force.font_size),
            (PageValue::UserAgent, self.user_agent != in_force.user_agent),
            (PageValue::AdBlocker, self.adblock != in_force.adblock),
            (PageValue::JsPreset, self.js_preset != in_force.js_preset),
        ]
        .into_iter()
        .filter_map(|(value, differs)| differs.then_some(value))
        .collect()
    }

    /// Take what a reload of the page applies from `in_force`: all but the JS
    /// preset, which its runtime keeps.
    pub fn reload(&mut self, in_force: &PageValues) {
        let js_preset = std::mem::take(&mut self.js_preset);
        *self = PageValues {
            js_preset,
            ..in_force.clone()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_names_what_differs() {
        let page = PageValues::of(&AppConfig::default());
        let mut now = page.clone();
        assert!(page.stale(&now).is_empty());
        now.font_size += 1;
        now.adblock = !now.adblock;
        assert_eq!(
            page.stale(&now),
            [PageValue::FontSize, PageValue::AdBlocker]
        );
    }

    /// A reload takes all but the JS preset, which only a new runtime takes.
    #[test]
    fn a_reload_keeps_the_js_preset() {
        let mut page = PageValues::of(&AppConfig::default());
        let mut now = page.clone();
        now.js_preset = format!("not-{}", page.js_preset);
        now.font_size += 1;
        page.reload(&now);
        assert_eq!(page.stale(&now), [PageValue::JsPreset]);
    }
}
