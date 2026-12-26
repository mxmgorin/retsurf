use crate::config::token_enum::token_enum;
use serde::{Deserialize, Serialize};

/// Servo thread-count tuning (`[performance]` in the config). Servo's defaults
/// assume a desktop (3 layout threads, worker pools of 4–6); on a 4-core
/// handheld that oversubscribes the cores, with the pools competing against
/// layout, script, and WebRender itself. `0` everywhere (the default) sizes
/// them from the machine's core count instead.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceConfig {
    /// Memory/performance tier for the engine — JS heap ceilings, caches, and
    /// which DOM subsystems start (see [`MemoryProfile`]). `auto` (the default)
    /// picks one from the platform and detected RAM. The two thread knobs below
    /// override the tier's thread counts when set non-zero.
    pub memory_profile: MemoryProfile,
    /// Tabs kept loaded; `auto` takes the memory profile's (see [`TabCap`]).
    /// Servo cannot suspend a page, so past the cap the hidden tab used longest
    /// ago drops its page, and loads it again when shown.
    pub loaded_tabs: TabCap,
    /// Stylo/layout threads. `0` = keep the memory profile's choice; non-zero
    /// overrides it.
    pub layout_threads: u32,
    /// Cap on each of Servo's worker pools (image cache, async runtime,
    /// storage, WebRender and canvas workers). `0` = keep the memory profile's choice;
    /// non-zero overrides every pool with this value.
    pub worker_pool_max: u32,
    /// Hold the CPU's `performance` governor while a page loads, where the
    /// kernel's own governor ramps too late to help (measured: -16% page time on
    /// a Miyoo Flip). Needs a writable `scaling_governor`, so root in practice;
    /// without one it is skipped with a log line. Applies live.
    pub cpu_boost_on_load: bool,
    /// On boards up to 1.5 GB, add a zram device and tune the swap sysctls while
    /// the browser runs (Linux, needs root). A guard process reverts them however
    /// the browser ends. `RETSURF_SWAP_TUNING` overrides. Applies at startup.
    pub swap_tuning: bool,
    /// Close the heaviest tab when the system runs out of memory (Linux).
    /// `RETSURF_MEMORY_GUARD` overrides. Applies live.
    pub memory_guard: bool,
    /// RAM plus free swap, in MB, under which the guard trips; `0` (the default)
    /// is a fifth of RAM, at most 512 MB. Applies at startup.
    pub memory_guard_floor_mb: u32,
    /// PSI `some avg10` percent that trips the guard while swapping; `0` is off.
    /// The default 10 is under the 16% a 1 GB board froze at. Applies at startup.
    pub memory_guard_pressure: u32,
    /// Budget in MB for Servo's on-disk HTTP cache; `0` (the default) is off.
    /// A spill store, not a second level: it takes what the in-memory cache
    /// evicts, and a hit moves the entry back into memory and off disk. Off by
    /// default because the writes land on the SD card. Applies at startup.
    pub http_disk_cache_mb: u32,
    /// Frames per second the software renderer is held to (`0` uncapped,
    /// `RETSURF_MAX_FPS` overrides); it paces the whole loop, Servo's too.
    pub max_fps: u32,
    /// Texture units WebGL pages are told of; `0` (the default) caps them at
    /// [`SOFTWARE_WEBGL_TEXTURE_UNITS`] where WebGL runs on the CPU. Applies at startup.
    pub webgl_texture_units: u32,
    /// WebGL for pages. Off, no GL is loaded for it, which matters where it runs
    /// on the CPU. Applies at startup.
    pub webgl: bool,
    /// The JS engine preset pages open with (see [`super::js_preset`]).
    pub js_preset: String,
}

/// The `webgl_texture_units` cap a software GL gets by default: WebGL 1's minimum.
/// Batching engines compile one shader over every unit, which costs seconds there.
pub const SOFTWARE_WEBGL_TEXTURE_UNITS: u32 = 8;

impl PerformanceConfig {
    /// The texture-unit cap for WebGL pages, `None` to leave the GL's own.
    pub fn webgl_texture_units(&self, software_webgl: bool) -> Option<u32> {
        match self.webgl_texture_units {
            0 if software_webgl => Some(SOFTWARE_WEBGL_TEXTURE_UNITS),
            0 => None,
            units => Some(units),
        }
    }
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            memory_profile: MemoryProfile::default(),
            loaded_tabs: TabCap::Auto,
            layout_threads: 0,
            worker_pool_max: 0,
            cpu_boost_on_load: false,
            swap_tuning: false,
            memory_guard: true,
            memory_guard_floor_mb: 0,
            memory_guard_pressure: 10,
            http_disk_cache_mb: 0,
            max_fps: 60,
            webgl_texture_units: 0,
            webgl: true,
            js_preset: super::js_preset::AUTO.to_string(),
        }
    }
}

token_enum! {
    /// Memory/performance tier for the Servo engine (`[performance] memory_profile`).
    /// Each tier bundles a coordinated set of engine prefs — JS GC ceilings,
    /// back-forward-cache depth, HTTP/canvas caches, thread counts, and which DOM
    /// subsystems are even started — tuned for a class of hardware. Lower tiers
    /// trade speed for a smaller footprint; `Auto` picks one from the build target
    /// and detected RAM. See [`crate::browser::memory`] for what each tier sets.
    /// Serializes to a lowercase token in TOML; an unknown value falls back to
    /// `Auto`, like [`StickRole`].
    ///
    /// [`StickRole`]: crate::config::StickRole
    pub enum MemoryProfile {
        default Auto;
        /// Pick a tier from the build target and detected RAM (the default).
        Auto => "auto", "Auto",
        /// Below the floor (~128 MB, the Miyoo Mini family): `Embedded` with a
        /// quarter of the JS heap and no slack before a collection, for a device
        /// that browses on swap.
        Micro => "micro", "Micro",
        /// Tightest floor (~512 MB, sub-1 GB boards): baseline JIT only, single
        /// thread, minimal caches, foreground tab only.
        Embedded => "embedded", "Embedded",
        /// Very constrained (~1 GB boards): low GC ceiling, small caches.
        Tight => "tight", "Tight",
        /// Balanced handheld (~2 GB boards): modest parallelism, full JIT.
        Balanced => "balanced", "Balanced",
        /// Most headroom among handhelds (~4 GB): higher GC ceiling, modest threads.
        Generous => "generous", "Generous",
        /// Android phone/tablet (>3 GB): full JIT, more threads, eager memory return.
        Android => "android", "Android",
        /// Desktop / unconstrained: Servo's own defaults, untouched — no pref
        /// overrides and no thread clamp. The escape hatch when you want exactly
        /// what upstream ships.
        Desktop => "desktop", "Desktop (Servo defaults)",
    }
}

/// The loaded-tab ceiling: the one the memory profile affords, or a count (`0`
/// unlimited). Written as [`Self::AUTO`] or the count; any other value reads as
/// auto.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TabCap {
    #[default]
    Auto,
    Count(u32),
}

impl TabCap {
    /// [`TabCap::Auto`] as the file spells it.
    pub const AUTO: &str = "auto";
}

impl Serialize for TabCap {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Auto => s.serialize_str(Self::AUTO),
            Self::Count(count) => s.serialize_u32(*count),
        }
    }
}

impl<'de> Deserialize<'de> for TabCap {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match toml::Value::deserialize(d)? {
            toml::Value::Integer(count) => u32::try_from(count).map_or(Self::Auto, Self::Count),
            _ => Self::Auto,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaded_tabs_reads_the_auto_word_or_a_count() {
        let read = |text: &str| {
            toml::from_str::<PerformanceConfig>(text)
                .expect("one bad key keeps the parse")
                .loaded_tabs
        };
        assert_eq!(read("loaded_tabs = \"auto\""), TabCap::Auto);
        assert_eq!(read("loaded_tabs = 3"), TabCap::Count(3));
        assert_eq!(read("loaded_tabs = 0"), TabCap::Count(0));
        assert_eq!(read("loaded_tabs = -1"), TabCap::Auto);
        assert_eq!(read("loaded_tabs = true"), TabCap::Auto);
        for cap in [TabCap::Auto, TabCap::Count(4)] {
            let config = PerformanceConfig {
                loaded_tabs: cap,
                ..PerformanceConfig::default()
            };
            let text = toml::to_string(&config).expect("serializes");
            assert_eq!(read(&text), cap, "{text}");
        }
    }
}
