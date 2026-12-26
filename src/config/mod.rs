//! Application configuration: the `retsurf.toml` schema and its file I/O.
//!
//! [`AppConfig`] is the top-level aggregate, one field per `[section]` of the
//! TOML file; each section lives in its own submodule here. The GUI settings
//! screen ([`crate::overlay::settings`]) edits an `AppConfig` and writes it back
//! through [`AppConfig::save`]. Path/scale resolution shared across the crate
//! ([`data_dir`], [`device_scale`], …) lives in [`paths`].

use crate::platform::render::shaders;
use crate::ui::theme;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod adblock;
mod audio;
pub mod bounds;
mod brand;
mod browser;
mod controls;
mod data_saving;
mod debug;
mod display;
mod downloads;
mod experimental;
mod game_mode;
mod history;
mod home;
mod interface;
pub mod js_preset;
mod link_hints;
mod osk;
pub mod overlay;
mod paths;
mod performance;
mod privacy;
mod search;
pub(crate) mod token_enum;
mod update;
mod video;

pub use adblock::AdblockConfig;
pub use audio::AudioConfig;
pub use brand::Brand;
pub use browser::{BrowserConfig, PageTheme};
pub use controls::pad_layout::{Face, FaceLabels, FacePlaces, PadLayout};
pub use controls::{ControlsConfig, StickRole};
pub use data_saving::DataSavingConfig;
pub use debug::{DebugConfig, LogLevel, MemoryUse};
pub use display::DisplayConfig;
pub use downloads::DownloadsConfig;
pub use experimental::{ExperimentalConfig, ExperimentalPreset};
pub use game_mode::shader_resolution::ShaderResolution;
pub use game_mode::texture_filter::TextureFilter;
pub use game_mode::texture_limit::TextureLimit;
pub use game_mode::{GameModeConfig, Scaling};
pub use history::HistoryConfig;
pub use home::{HomeBookmarksConfig, HomeConfig, HomeLayout, HomeSearch, HomeSize, HomeSort};
pub use interface::{
    CornerMode, CursorMode, DrawerOpacity, InterfaceConfig, PageIconMode, SelectionMode,
    SpaceStyle, TabLayout, ToolbarPosition,
};
pub use link_hints::{HintColors, HintTargets, LinkHintsConfig};
pub use osk::{OskConfig, OskStyle};
pub use paths::{cache_dir, data_dir, device_scale, servo_data_dir};
pub use performance::{MemoryProfile, PerformanceConfig, TabCap};
pub use privacy::PrivacyConfig;
pub use search::QUERY_MARK;
pub use update::{Channel, UpdateConfig};
pub use video::VideoConfig;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
/// Fields follow the settings screen's tabs and sub-headers, so the written
/// file reads in the order the screen shows it.
pub struct AppConfig {
    pub browser: BrowserConfig,
    pub experimental: ExperimentalConfig,
    pub game_mode: GameModeConfig,
    pub interface: InterfaceConfig,
    pub home: HomeConfig,
    pub link_hints: LinkHintsConfig,
    pub controls: ControlsConfig,
    pub osk: OskConfig,
    pub history: HistoryConfig,
    pub adblock: AdblockConfig,
    pub privacy: PrivacyConfig,
    pub data_saving: DataSavingConfig,
    pub audio: AudioConfig,
    pub video: VideoConfig,
    pub performance: PerformanceConfig,
    /// The user's JS engine presets, by id (see [`js_preset`]).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub js_presets: BTreeMap<String, js_preset::JsPreset>,
    pub display: DisplayConfig,
    pub downloads: DownloadsConfig,
    pub update: UpdateConfig,
    pub debug: DebugConfig,
}

/// A boolean `RETSURF_*` toggle: `None` when unset, otherwise any value but
/// `"0"` is on.
pub(crate) fn env_flag(name: &str) -> Option<bool> {
    std::env::var(name).ok().map(|v| v != "0")
}

impl AppConfig {
    /// Load configuration from a TOML file: `RETSURF_CONFIG` when set, otherwise
    /// `retsurf.toml` next to the executable, so a portable install keeps
    /// everything in one folder. Any missing or malformed part falls back.
    pub fn load() -> Self {
        let path = paths::config_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Self>(&text) {
                Ok(mut config) => {
                    config.sanitize();
                    log::info!("loaded config from `{path}`");
                    config
                }
                Err(e) => {
                    log::error!("invalid config `{path}`: {e}; using defaults");
                    Self::default()
                }
            },
            Err(_) => {
                let config = Self::default();
                config.write_template(&path);
                config
            }
        }
    }

    /// Best-effort write of the default config so the user has a file to edit.
    /// Failures (e.g. a read-only filesystem on the handheld) are non-fatal.
    fn write_template(&self, path: &str) {
        self.write_to(path, "default config");
    }

    /// Persist the current config, as the settings screen does when it closes.
    /// Best-effort like [`Self::write_template`], so a read-only SD card degrades
    /// to in-memory-only changes.
    pub fn save(&self) {
        self.write_to(&paths::config_path(), "config");
    }

    fn write_to(&self, path: &str, what: &str) {
        match toml::to_string_pretty(self) {
            Ok(text) => match std::fs::write(path, text) {
                Ok(()) => log::info!("wrote {what} to `{path}`"),
                Err(e) => log::warn!("could not write {what} `{path}`: {e}"),
            },
            Err(e) => log::warn!("could not serialize {what}: {e}"),
        }
    }

    /// Clamp hand-editable values to the ranges the Settings GUI enforces: a
    /// hand-edited file bypasses them, and an out-of-range value (`page_zoom = 0`,
    /// a NaN) breaks rendering or input. Logs its corrections.
    pub(crate) fn sanitize(&mut self) {
        use bounds as b;

        fix_f32(
            "browser.page_zoom",
            &mut self.browser.page_zoom,
            b::PAGE_ZOOM,
        );
        fix_u32(
            "browser.page_font_size",
            &mut self.browser.page_font_size,
            b::PAGE_FONT_SIZE,
        );

        fix_u32("display.width", &mut self.display.width, b::WIDTH);
        fix_u32("display.height", &mut self.display.height, b::HEIGHT);
        if let TabCap::Count(count) = &mut self.performance.loaded_tabs {
            fix_u32("performance.loaded_tabs", count, b::LOADED_TABS);
        }
        fix_u32(
            "performance.max_fps",
            &mut self.performance.max_fps,
            b::MAX_FPS,
        );
        fix_f32("interface.scale", &mut self.interface.scale, b::SCALE);
        if let DrawerOpacity::Share(share) = &mut self.interface.drawer_opacity {
            fix_f32("interface.drawer_opacity", share, b::DRAWER_OPACITY);
        }
        fix_u64(
            "interface.cursor_linger_ms",
            &mut self.interface.cursor_linger_ms,
            b::CURSOR_LINGER_MS,
        );

        let i = &mut self.controls;
        fix_f32("controls.deadzone", &mut i.deadzone, b::DEADZONE);
        fix_f32(
            "controls.cursor_speed",
            &mut i.cursor_speed,
            b::CURSOR_SPEED,
        );
        fix_f32(
            "controls.cursor_curve",
            &mut i.cursor_curve,
            b::CURSOR_CURVE,
        );
        fix_f32(
            "controls.scroll_speed",
            &mut i.scroll_speed,
            b::SCROLL_SPEED,
        );
        fix_f32(
            "controls.trigger_threshold",
            &mut i.trigger_threshold,
            b::TRIGGER_THRESHOLD,
        );
        fix_f32(
            "controls.nav_threshold",
            &mut i.nav_threshold,
            b::NAV_THRESHOLD,
        );
        fix_u64(
            "controls.nav_initial_delay_ms",
            &mut i.nav_initial_delay_ms,
            b::NAV_INITIAL_DELAY_MS,
        );
        fix_u64(
            "controls.nav_repeat_ms",
            &mut i.nav_repeat_ms,
            b::NAV_REPEAT_MS,
        );
        fix_u64("controls.hold_ms", &mut i.hold_ms, b::HOLD_MS);

        fix_usize(
            "history.max_entries",
            &mut self.history.max_entries,
            b::HISTORY_MAX,
        );
        fix_usize(
            "data_saving.max_images_per_page",
            &mut self.data_saving.max_images_per_page,
            b::IMAGES_PER_PAGE,
        );
        fix_u64(
            "adblock.update_days",
            &mut self.adblock.update_days,
            b::ADBLOCK_UPDATE_DAYS,
        );
        fix_u32(
            "audio.max_decode_seconds",
            &mut self.audio.max_decode_seconds,
            b::DECODE_SECONDS,
        );
        fix_u32(
            "performance.layout_threads",
            &mut self.performance.layout_threads,
            b::LAYOUT_THREADS,
        );
        fix_u32(
            "performance.worker_pool_max",
            &mut self.performance.worker_pool_max,
            b::WORKER_POOL_MAX,
        );
        fix_u32(
            "performance.memory_guard_floor_mb",
            &mut self.performance.memory_guard_floor_mb,
            b::MEMORY_GUARD_FLOOR_MB,
        );
        fix_u32(
            "performance.memory_guard_pressure",
            &mut self.performance.memory_guard_pressure,
            b::MEMORY_GUARD_PRESSURE,
        );
        fix_u32(
            "performance.http_disk_cache_mb",
            &mut self.performance.http_disk_cache_mb,
            b::HTTP_DISK_CACHE_MB,
        );

        self.browser.sanitize_search();

        let preset = &mut self.performance.js_preset;
        if !js_preset::exists(&self.js_presets, preset) {
            log::warn!("config: performance.js_preset = {preset} unknown; using auto");
            *preset = js_preset::AUTO.to_string();
        }

        let interface = &mut self.interface;
        if !theme::exists(&interface.theme) {
            log::warn!(
                "config: interface.theme = {} unknown; using the default",
                interface.theme
            );
            interface.theme = theme::DEFAULT.to_string();
            interface.color_scheme = theme::DEFAULT_SCHEME.to_string();
        }
        if !theme::has_scheme(&interface.theme, &interface.color_scheme) {
            let first = theme::first_scheme(&interface.theme).unwrap_or_default();
            log::warn!(
                "config: interface.color_scheme = {} not in {}; using {first}",
                interface.color_scheme,
                interface.theme
            );
            interface.color_scheme = first;
        }

        let shader = &mut self.game_mode.view.shader;
        if !shaders::exists(shader) {
            log::warn!("config: game_mode.view.shader = {shader} unknown; using none");
            *shader = shaders::NONE.to_string();
        }
    }
}

/// Clamp a float field into the bounds' range, replacing a non-finite value with
/// the bounds' default. Logs when it changes the stored value.
fn fix_f32(name: &str, v: &mut f32, b: bounds::FloatBounds) {
    let before = *v;
    *v = if v.is_finite() {
        v.clamp(b.min as f32, b.max as f32)
    } else {
        b.default as f32
    };
    if before.to_bits() != v.to_bits() {
        log::warn!("config: {name} = {before} out of range; using {}", *v);
    }
}

/// Clamp an ordered field into `[min, max]`. Logs when it changes the value.
fn fix_ord<T: PartialOrd + Copy + std::fmt::Display>(name: &str, v: &mut T, min: T, max: T) {
    let before = *v;
    if *v < min {
        *v = min;
    } else if *v > max {
        *v = max;
    }
    if *v != before {
        log::warn!("config: {name} = {before} out of range; using {}", *v);
    }
}

// Wrappers over `fix_ord` casting the shared `i64` bounds to the field's own
// width; the bounds are small and non-negative, so the cast is exact.
fn fix_u32(name: &str, v: &mut u32, b: bounds::IntBounds) {
    fix_ord(name, v, b.min as u32, b.max as u32);
}

fn fix_u64(name: &str, v: &mut u64, b: bounds::IntBounds) {
    fix_ord(name, v, b.min as u64, b.max as u64);
}

fn fix_usize(name: &str, v: &mut usize, b: bounds::IntBounds) {
    fix_ord(name, v, b.min as usize, b.max as usize);
}

#[cfg(test)]
mod tests {
    use super::{AppConfig, Channel, MemoryProfile, Scaling, StickRole, ToolbarPosition, shaders};

    // Per-variant round-trips live in each `token_enum!` invocation's own
    // generated test; this only covers what the macro cannot know.
    #[test]
    fn from_value_is_lenient() {
        // Case- and whitespace-insensitive, unified across all the enums.
        assert_eq!(StickRole::from_value("  SCROLL "), StickRole::Scroll);
        assert_eq!(
            ToolbarPosition::from_value("Bottom"),
            ToolbarPosition::Bottom
        );
        assert_eq!(
            MemoryProfile::from_value(" Embedded"),
            MemoryProfile::Embedded
        );
        assert_eq!(Channel::from_value(" Nightly "), Channel::Nightly);
        // `ci` is the retired spelling; configs written before the channel moved to
        // the nightly release must not silently fall back to stable.
        assert_eq!(Channel::from_value(" CI "), Channel::Nightly);
        assert_eq!(Channel::Nightly.as_str(), "nightly");
    }

    /// A value of another type costs only its own key.
    #[test]
    fn a_non_string_enum_value_falls_back_alone() {
        let text = "[interface]\nscale = 1.5\ntoolbar_position = true\n";
        let config: AppConfig = toml::from_str(text).expect("one bad key keeps the parse");
        assert_eq!(config.interface.toolbar_position, ToolbarPosition::Top);
        assert_eq!(config.interface.scale, 1.5);
    }

    /// The retired `off` and any other unknown value read as none.
    #[test]
    fn an_unknown_scaling_or_shader_falls_back_to_none() {
        assert_eq!(Scaling::from_value("off"), Scaling::None);
        let mut config = AppConfig::default();
        config.game_mode.view.shader = "off".to_string();
        config.sanitize();
        assert_eq!(config.game_mode.view.shader, shaders::NONE);
    }
}
