//! Memory profiles: each [`MemoryProfile`] tier is a set of Servo prefs and an
//! open-tab cap for a class of hardware, lower tiers trading speed for memory;
//! `Auto` resolves to a tier by build target and RAM.
//!
//! Thread counts are baselines, clamped to the cores and overridden by
//! `[performance]`. Sizes are in MB, heap growth in percent, the HTTP cache in
//! responses. Budgets cover GPU memory: the target boards share RAM with it.
//! No tier drops the baseline JIT: handheld cores are CPU-bound on JS. WebGL2
//! and WebGPU belong to `[experimental]`, applied over the tiers. Incremental
//! and compacting GC stay at Servo's off: the DOM lacks the barriers the first
//! needs, and layout breaks under the second.

use crate::config::{AppConfig, MemoryProfile, TabCap};
use servo::Preferences;

/// Resolve [`MemoryProfile::Auto`] to a concrete tier from the build target and
/// detected RAM; every other value passes through unchanged.
pub fn resolve(profile: MemoryProfile) -> MemoryProfile {
    if profile != MemoryProfile::Auto {
        return profile;
    }
    for_target(detect_ram_mb())
}

/// The Servo preferences for a tier. Expects a resolved tier; `Auto` gets
/// [`balanced`]'s.
pub fn preferences(profile: MemoryProfile) -> Preferences {
    match profile {
        MemoryProfile::Micro => micro(),
        MemoryProfile::Embedded => embedded(),
        MemoryProfile::Tight => tight(),
        MemoryProfile::Auto | MemoryProfile::Balanced => balanced(),
        MemoryProfile::Generous => generous(),
        MemoryProfile::Android => android(),
        MemoryProfile::Desktop => desktop(),
    }
}

/// The open-tab ceiling `config` sets, `0` unlimited: a `[performance] max_tabs`
/// count, or under `auto` what the memory profile affords.
pub fn tab_cap(config: &AppConfig) -> u32 {
    match config.performance.max_tabs {
        TabCap::Count(count) => count,
        TabCap::Auto => tier_tabs(resolve(config.performance.memory_profile)),
    }
}

/// The tabs a tier holds at once, `0` unlimited.
fn tier_tabs(profile: MemoryProfile) -> u32 {
    match profile {
        MemoryProfile::Micro => 1,
        MemoryProfile::Embedded => 2,
        MemoryProfile::Tight => 3,
        MemoryProfile::Auto | MemoryProfile::Balanced => 6,
        MemoryProfile::Generous => 12,
        MemoryProfile::Android | MemoryProfile::Desktop => 0,
    }
}

/// The tier `Auto` picks: by build target on Android, Windows and macOS, by RAM
/// on Linux.
fn for_target(ram_mb: u64) -> MemoryProfile {
    if cfg!(target_os = "android") {
        MemoryProfile::Android
    } else if cfg!(any(target_os = "windows", target_os = "macos"))
        // Linux with more RAM than any handheld is a desktop.
        || (cfg!(target_os = "linux") && ram_mb > 6144)
    {
        MemoryProfile::Desktop
    } else {
        suggest(ram_mb)
    }
}

/// Picks a handheld tier from total RAM.
fn suggest(ram_mb: u64) -> MemoryProfile {
    match ram_mb {
        // No device sits between this tier and the next to be wrong about.
        0..=256 => MemoryProfile::Micro,
        257..=768 => MemoryProfile::Embedded,
        769..=1536 => MemoryProfile::Tight,
        1537..=3072 => MemoryProfile::Balanced,
        _ => MemoryProfile::Generous,
    }
}

/// Total system RAM in MB, from `/proc/meminfo`; a mid-range guess where it
/// cannot be read.
pub(crate) fn detect_ram_mb() -> u64 {
    const FALLBACK_MB: u64 = 2048;
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return FALLBACK_MB;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            if let Some(kb) = rest
                .split_whitespace()
                .next()
                .and_then(|n| n.parse::<u64>().ok())
            {
                return kb / 1024;
            }
        }
    }
    FALLBACK_MB
}

/// The ~128 MB tier: [`embedded`] for a working set that lives in swap, where a
/// GC run is cheaper than a page fault.
fn micro() -> Preferences {
    Preferences {
        js_mem_max: 24, // MB
        js_mem_gc_high_frequency_high_limit_mb: 16,
        js_mem_gc_high_frequency_low_limit_mb: 8,
        // Little slack before a collection: heap growth pages to the card.
        js_mem_gc_high_frequency_heap_growth_max: 115, // %
        js_mem_gc_high_frequency_heap_growth_min: 105, // %
        js_mem_gc_low_frequency_heap_growth: 105,      // %

        // The malloc heap grows with every navigation.
        js_mem_gc_malloc_threshold_base_mb: 6,
        js_mem_gc_urgent_threshold_mb: 4,

        // No page kept for Back: a kept document outweighs a reload.
        session_history_max_length: 0,
        ..embedded()
    }
}

/// The ~512 MB tier: single-threaded, no Ion, no caches.
fn embedded() -> Preferences {
    Preferences {
        // One worker per pool: each thread carries its own stack and arena.
        thread_pool_workers_max: 1,
        thread_pool_webrender_workers_max: 1,
        thread_pool_async_runtime_workers_max: 1,
        thread_pool_fallback_workers: 1,
        layout_threads: 1,
        // Each large canvas starts a pool of its own; zero paints it on the canvas thread.
        thread_pool_canvas_workers: 0,

        // Ion costs code memory this tier lacks.
        js_ion_enabled: false,
        js_wasm_ion_enabled: false,
        js_offthread_compilation_enabled: false,

        js_mem_max: 64, // MB
        js_mem_gc_high_frequency_high_limit_mb: 48,
        js_mem_gc_high_frequency_low_limit_mb: 16,
        js_mem_gc_high_frequency_heap_growth_max: 130, // %
        js_mem_gc_high_frequency_heap_growth_min: 105, // %
        js_mem_gc_low_frequency_heap_growth: 105,      // %
        js_mem_gc_empty_chunk_count_min: 0,            // empty chunks go back to the OS

        // The malloc heap, outside `js_mem_max`: SpiderMonkey's threshold assumes a desktop.
        js_mem_gc_malloc_threshold_base_mb: 12,
        js_mem_gc_urgent_threshold_mb: 8,
        // Servo's defaults, pinned against a bump flipping them.
        js_mem_gc_per_zone_enabled: false,
        js_baseline_interpreter_enabled: true,

        session_history_max_length: 1,

        network_http_cache_disabled: true,

        // Subpixel AA multiplies the glyph cache.
        gfx_subpixel_text_antialiasing_enabled: false,

        dom_webxr_enabled: false,
        dom_bluetooth_enabled: false,
        dom_serviceworker_enabled: false,
        dom_sharedworker_enabled: false,
        dom_worklet_enabled: false,
        accessibility_enabled: false,
        ..Preferences::default()
    }
}

/// The ~1 GB tier: little parallelism, a low GC ceiling, Ion kept.
fn tight() -> Preferences {
    Preferences {
        thread_pool_workers_max: 2,
        thread_pool_webrender_workers_max: 1,
        thread_pool_async_runtime_workers_max: 1,
        thread_pool_fallback_workers: 1,
        thread_pool_canvas_workers: 2,
        layout_threads: 1,

        js_mem_max: 128, // MB
        js_mem_gc_high_frequency_high_limit_mb: 80,
        js_mem_gc_high_frequency_low_limit_mb: 30,
        js_mem_gc_high_frequency_heap_growth_max: 150, // %
        js_mem_gc_high_frequency_heap_growth_min: 110, // %
        js_mem_gc_low_frequency_heap_growth: 110,      // %
        js_mem_gc_empty_chunk_count_min: 0,            // empty chunks go back to the OS

        // Servo's defaults, pinned against a bump flipping them.
        js_mem_gc_per_zone_enabled: false,
        js_baseline_interpreter_enabled: true,

        // Ion stays: JS is CPU-bound on these cores.
        js_ion_enabled: true,
        // asm.js compiles only through wasm Ion.
        js_wasm_ion_enabled: true,

        // One step back: each kept page holds its whole layout tree.
        session_history_max_length: 1,

        network_http_cache_disabled: true,

        // Subpixel AA multiplies the glyph cache.
        gfx_subpixel_text_antialiasing_enabled: false,

        dom_webxr_enabled: false,
        dom_bluetooth_enabled: false,
        dom_serviceworker_enabled: false,
        dom_sharedworker_enabled: false,
        dom_worklet_enabled: false,
        accessibility_enabled: false,
        ..Preferences::default()
    }
}

/// The ~2 GB tier: modest parallelism, a moderate GC ceiling, service workers on.
fn balanced() -> Preferences {
    Preferences {
        thread_pool_workers_max: 4,
        thread_pool_webrender_workers_max: 2,
        thread_pool_async_runtime_workers_max: 2,
        thread_pool_fallback_workers: 2,
        layout_threads: 2,

        js_mem_max: 256, // MB
        js_mem_gc_high_frequency_high_limit_mb: 150,
        js_mem_gc_high_frequency_low_limit_mb: 50,
        js_mem_gc_high_frequency_heap_growth_max: 200, // %
        js_mem_gc_high_frequency_heap_growth_min: 120, // %
        js_mem_gc_low_frequency_heap_growth: 120,      // %
        js_mem_gc_empty_chunk_count_min: 0,

        // Servo's defaults, pinned against a bump flipping them.
        js_mem_gc_per_zone_enabled: false,
        js_baseline_interpreter_enabled: true,

        session_history_max_length: 6,

        network_http_cache_size: 32,

        dom_webxr_enabled: false,
        dom_bluetooth_enabled: false,
        dom_sharedworker_enabled: false,
        dom_worklet_enabled: false,
        ..Preferences::default()
    }
}

/// The 4 GB+ handheld tier: no JS heap ceiling, modest threads for cores that
/// share memory bandwidth.
fn generous() -> Preferences {
    Preferences {
        thread_pool_workers_max: 6,
        thread_pool_webrender_workers_max: 2,
        thread_pool_async_runtime_workers_max: 3,
        thread_pool_fallback_workers: 2,
        layout_threads: 3,

        js_mem_max: -1, // unlimited
        js_mem_gc_high_frequency_high_limit_mb: 500,
        js_mem_gc_high_frequency_low_limit_mb: 100,
        js_mem_gc_high_frequency_heap_growth_max: 300, // %
        js_mem_gc_high_frequency_heap_growth_min: 150, // %
        js_mem_gc_low_frequency_heap_growth: 150,      // %
        js_mem_gc_empty_chunk_count_min: 1,

        // Servo's defaults, pinned against a bump flipping them.
        js_mem_gc_per_zone_enabled: false,
        js_baseline_interpreter_enabled: true,

        session_history_max_length: 20,

        dom_webxr_enabled: false,
        dom_bluetooth_enabled: false,
        ..Preferences::default()
    }
}

/// Android phones and tablets: threads bounded for heat and battery, freed
/// memory returned at once against the low-memory killer.
fn android() -> Preferences {
    Preferences {
        thread_pool_workers_max: 6,
        thread_pool_webrender_workers_max: 3,
        thread_pool_async_runtime_workers_max: 3,
        thread_pool_fallback_workers: 2,
        layout_threads: 4,

        js_mem_max: 512, // MB
        js_mem_gc_high_frequency_high_limit_mb: 300,
        js_mem_gc_high_frequency_low_limit_mb: 100,
        js_mem_gc_high_frequency_heap_growth_max: 250, // %
        js_mem_gc_high_frequency_heap_growth_min: 130, // %
        js_mem_gc_low_frequency_heap_growth: 130,      // %
        js_mem_gc_empty_chunk_count_min: 0,            // empty chunks go back to the OS

        // Servo's defaults, pinned against a bump flipping them.
        js_mem_gc_per_zone_enabled: false,
        js_baseline_interpreter_enabled: true,

        session_history_max_length: 10,

        // Subpixel AA multiplies the glyph cache.
        gfx_subpixel_text_antialiasing_enabled: false,

        // Service workers stay on for PWAs.
        dom_webxr_enabled: false,
        dom_bluetooth_enabled: false,
        ..Preferences::default()
    }
}

/// Desktop: Servo's defaults untouched, threads unclamped.
fn desktop() -> Preferences {
    Preferences::default()
}
