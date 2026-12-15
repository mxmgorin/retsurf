//! The setting overrides of a site's bookmark. While a site applies, its
//! overrides stand in the config for the global values of
//! [`overlay::SITE_KEYS`], which are kept aside so the config in force can be
//! split back into the two.

use crate::config::{AppConfig, overlay};
use toml::Table;

/// What names a bookmark's overrides in a log line.
const SITE_PATH: &str = "site";

/// The bookmark whose overrides the config holds, and the values they replaced.
#[derive(Default)]
pub(super) struct SiteOverrides {
    /// The bookmark, by id.
    applied: Option<String>,
    /// The global values of the site settings while the bookmark's overrides
    /// stand in for them.
    base: Option<Table>,
}

impl SiteOverrides {
    /// The bookmark whose site applies, by id.
    pub(super) fn applied(&self) -> Option<&str> {
        self.applied.as_deref()
    }

    /// Put `site`'s overrides `own` in force over `config`, the ones standing in
    /// dropped; returns the config in force. `own` is `None` for no site, or for
    /// one whose bookmark is gone.
    pub(super) fn switch(
        &mut self,
        config: &AppConfig,
        site: Option<String>,
        own: Option<&Table>,
    ) -> AppConfig {
        let mut config = match self.base.take() {
            Some(base) => overlay::apply(config, &base, SITE_PATH),
            None => config.clone(),
        };
        if let Some(own) = own {
            self.base = Some(overlay::site_part(&config));
            config = overlay::apply(&config, own, SITE_PATH);
            config.sanitize();
        }
        self.applied = site;
        config
    }

    /// `config` without the site's overrides; `None` while none stand in.
    pub(super) fn global(&self, config: &AppConfig) -> Option<AppConfig> {
        let base = self.base.as_ref()?;
        Some(overlay::apply(config, base, SITE_PATH))
    }

    /// The values of `config` the site holds as its own; `None` while no
    /// overrides stand in.
    pub(super) fn own(&self, config: &AppConfig) -> Option<Table> {
        let base = self.base.as_ref()?;
        Some(overlay::changes(&overlay::site_part(config), base))
    }

    /// Take `global` for the global values under `config`, the site's own kept
    /// over them; returns the config in force.
    pub(super) fn set_global(&mut self, config: &AppConfig, global: AppConfig) -> AppConfig {
        let Some(own) = self.own(config) else {
            return global;
        };
        self.base = Some(overlay::site_part(&global));
        overlay::apply(&global, &own, SITE_PATH)
    }

    /// Put the global values kept aside back to how they ship.
    pub(super) fn restore_defaults(&mut self) {
        if self.base.is_some() {
            self.base = Some(overlay::site_part(&AppConfig::default()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::bounds::PAGE_ZOOM;

    fn table(text: &str) -> Table {
        toml::from_str(text).expect("test tables are valid TOML")
    }

    /// Overrides that flip the shipped ad blocking.
    fn adblock_flipped() -> Table {
        let enabled = !AppConfig::default().adblock.enabled;
        table(&format!("[adblock]\nenabled = {enabled}\n"))
    }

    fn zoom(zoom: f32) -> Table {
        table(&format!("[browser]\npage_zoom = {zoom:?}\n"))
    }

    #[test]
    fn a_site_lays_its_own_values_over_the_global_ones() {
        let global = AppConfig::default();
        let mut site = SiteOverrides::default();
        let own = adblock_flipped();
        let config = site.switch(&global, Some("a".into()), Some(&own));
        assert_eq!(site.applied(), Some("a"));
        assert_ne!(config.adblock.enabled, global.adblock.enabled);
        assert_eq!(site.own(&config), Some(own));
        let back = site.global(&config).expect("a site applies");
        assert_eq!(back.adblock.enabled, global.adblock.enabled);
    }

    #[test]
    fn leaving_a_site_brings_the_global_values_back() {
        let global = AppConfig::default();
        let mut site = SiteOverrides::default();
        let config = site.switch(&global, Some("a".into()), Some(&adblock_flipped()));
        let config = site.switch(&config, None, None);
        assert_eq!(site.applied(), None);
        assert_eq!(config.adblock.enabled, global.adblock.enabled);
        assert!(site.global(&config).is_none());
        assert!(site.own(&config).is_none());
    }

    #[test]
    fn the_next_site_replaces_the_overrides_of_the_last() {
        let global = AppConfig::default();
        let mut site = SiteOverrides::default();
        let config = site.switch(&global, Some("a".into()), Some(&adblock_flipped()));
        let config = site.switch(&config, Some("b".into()), Some(&zoom(1.5)));
        assert_eq!(config.adblock.enabled, global.adblock.enabled);
        assert_eq!(config.browser.page_zoom, 1.5);
        assert_eq!(site.own(&config), Some(zoom(1.5)));
    }

    #[test]
    fn a_removed_bookmark_applies_with_no_overrides() {
        let mut site = SiteOverrides::default();
        let config = site.switch(&AppConfig::default(), Some("gone".into()), None);
        assert_eq!(site.applied(), Some("gone"));
        assert!(site.own(&config).is_none());
    }

    #[test]
    fn an_override_out_of_range_is_clamped() {
        let mut site = SiteOverrides::default();
        let wild = zoom((PAGE_ZOOM.max * 10.0) as f32);
        let config = site.switch(&AppConfig::default(), Some("a".into()), Some(&wild));
        let zoom = f64::from(config.browser.page_zoom);
        assert!((PAGE_ZOOM.min..=PAGE_ZOOM.max).contains(&zoom));
    }

    #[test]
    fn a_global_change_keeps_the_sites_own_values() {
        let shipped = AppConfig::default();
        let mut site = SiteOverrides::default();
        let own = zoom(1.5);
        let config = site.switch(&shipped, Some("a".into()), Some(&own));
        let mut global = site.global(&config).expect("a site applies");
        global.browser.page_zoom = 2.0;
        global.adblock.enabled = !global.adblock.enabled;
        let config = site.set_global(&config, global);
        assert_eq!(config.browser.page_zoom, 1.5);
        assert_ne!(config.adblock.enabled, shipped.adblock.enabled);
        assert_eq!(site.own(&config), Some(own));
        let back = site.global(&config).expect("a site applies");
        assert_eq!(back.browser.page_zoom, 2.0);
    }

    #[test]
    fn with_no_site_the_global_config_is_the_one_in_force() {
        let mut site = SiteOverrides::default();
        let mut global = AppConfig::default();
        global.browser.page_zoom = 1.5;
        let config = site.set_global(&AppConfig::default(), global);
        assert_eq!(config.browser.page_zoom, 1.5);
    }

    #[test]
    fn restoring_defaults_resets_the_global_values_kept_aside() {
        let mut site = SiteOverrides::default();
        let config = site.switch(
            &AppConfig::default(),
            Some("a".into()),
            Some(&adblock_flipped()),
        );
        let mut global = site.global(&config).expect("a site applies");
        global.browser.page_zoom = 1.5;
        let config = site.set_global(&config, global);
        site.restore_defaults();
        let back = site.global(&config).expect("a site applies");
        assert_eq!(
            back.browser.page_zoom,
            AppConfig::default().browser.page_zoom
        );
    }

    #[test]
    fn restoring_defaults_with_no_site_keeps_none_aside() {
        let mut site = SiteOverrides::default();
        site.restore_defaults();
        assert!(site.global(&AppConfig::default()).is_none());
    }
}
