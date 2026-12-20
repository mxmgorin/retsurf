//! Watching system memory, so the browser can drop a page before the kernel
//! freezes or kills the device.
//!
//! A thread samples `/proc/meminfo`, the swap counters in `/proc/vmstat` and PSI
//! four times a second. It trips when RAM plus free swap falls under a floor, or
//! on memory pressure while swapping: on a large zram a board freezes from
//! thrashing before the OOM killer runs.
//! The main loop decides what to close; the thread then stays quiet for [`COOLDOWN`].

use crate::event::user::{UserEvent, UserEventSender};
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A page was measured eating 120 MB/s on its way to an OOM kill.
const SAMPLE_INTERVAL: Duration = Duration::from_millis(250);

/// Long enough for PSI's ten-second average to decay after a tab closes.
const COOLDOWN: Duration = Duration::from_secs(15);

/// A fifth of RAM: a 1 GB board crossed a tenth one second before its OOM kill.
const FLOOR_DIVISOR: u64 = 5;

/// On big machines a fifth of RAM is far more headroom than needed.
const FLOOR_MAX_KB: u64 = 512 * 1024;

/// Samples in a row under the floor; one may be an allocation spike.
const LOW_SAMPLES: u32 = 2;

/// How recent swap traffic must be to count as swapping: PSI's `avg10` span.
const SWAP_WINDOW: Duration = Duration::from_secs(10);

/// `/proc/vmstat` counters of pages moved to and from swap, zswap included.
const SWAP_COUNTERS: [&str; 4] = ["pswpin", "pswpout", "zswpin", "zswpout"];

/// Why the guard tripped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trip {
    /// RAM plus free swap fell under the floor.
    LowMemory { free: Headroom, floor_kb: u64 },
    /// Memory stall share over the last ten seconds, while swapping.
    Pressure { some_avg10: f32, free: Headroom },
}

/// The memory left when the guard tripped, in KB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Headroom {
    pub ram_kb: u64,
    pub swap_kb: u64,
}

impl fmt::Display for Headroom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} MB of RAM and {} MB of swap free",
            self.ram_kb / 1024,
            self.swap_kb / 1024
        )
    }
}

impl fmt::Display for Trip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trip::LowMemory { free, floor_kb } => {
                write!(f, "{free}, floor {} MB", floor_kb / 1024)
            }
            Trip::Pressure { some_avg10, free } => {
                write!(f, "memory pressure {some_avg10:.0}% while swapping, {free}")
            }
        }
    }
}

/// One reading of the kernel's memory figures, in KB.
#[derive(Clone, Copy, Debug, Default)]
struct Sample {
    available_kb: u64,
    swap_total_kb: u64,
    swap_free_kb: u64,
    /// Pages moved to and from swap since boot; `None` without the counters.
    swap_pages: Option<u64>,
    /// `None` without PSI.
    some_avg10: Option<f32>,
}

/// The trip rule, testable without the thread.
struct Judge {
    floor_kb: u64,
    /// PSI `some avg10` percent that counts as thrashing while swapping.
    pressure_pct: Option<f32>,
    low_samples: u32,
    quiet_until: Option<Instant>,
    /// The swap counters at the last sample, the baseline for traffic.
    swap_pages: Option<u64>,
    /// When the swap counters last moved.
    swapped_at: Option<Instant>,
}

impl Judge {
    /// `floor_mb` of `0` derives the floor from total RAM; `pressure_pct` of `0`
    /// never trips on pressure.
    fn new(total_kb: u64, floor_mb: u32, pressure_pct: u32) -> Self {
        let floor_kb = match floor_mb {
            0 => (total_kb / FLOOR_DIVISOR).min(FLOOR_MAX_KB),
            mb => u64::from(mb) * 1024,
        };
        Self {
            floor_kb,
            pressure_pct: (pressure_pct > 0).then_some(pressure_pct as f32),
            low_samples: 0,
            quiet_until: None,
            swap_pages: None,
            swapped_at: None,
        }
    }

    fn assess(&mut self, sample: Sample, now: Instant) -> Option<Trip> {
        if self.quiet_until.is_some_and(|until| now < until) {
            return None;
        }
        self.quiet_until = None;

        let free = Headroom {
            ram_kb: sample.available_kb,
            swap_kb: sample.swap_free_kb,
        };
        self.low_samples = if free.ram_kb + free.swap_kb < self.floor_kb {
            self.low_samples + 1
        } else {
            0
        };
        let swapping = self.swapping(sample, now);
        let trip = if self.low_samples >= LOW_SAMPLES {
            Some(Trip::LowMemory {
                free,
                floor_kb: self.floor_kb,
            })
        } else {
            sample
                .some_avg10
                .filter(|&avg| swapping && self.pressure_pct.is_some_and(|pct| avg >= pct))
                .map(|some_avg10| Trip::Pressure { some_avg10, free })
        };
        if trip.is_some() {
            self.low_samples = 0;
            self.quiet_until = Some(now + COOLDOWN);
            // A delta across the cooldown would date its traffic to now.
            self.swap_pages = None;
            self.swapped_at = None;
        }
        trip
    }

    /// Whether pages moved to or from swap within [`SWAP_WINDOW`]; without the
    /// counters, whether any swap is in use.
    fn swapping(&mut self, sample: Sample, now: Instant) -> bool {
        let Some(pages) = sample.swap_pages else {
            return sample.swap_total_kb > sample.swap_free_kb;
        };
        if self.swap_pages.is_some_and(|before| pages > before) {
            self.swapped_at = Some(now);
        }
        self.swap_pages = Some(pages);
        self.swapped_at
            .is_some_and(|at| now.saturating_duration_since(at) < SWAP_WINDOW)
    }

    fn quiet(&self, now: Instant) -> bool {
        self.quiet_until.is_some_and(|until| now < until)
    }
}

/// The main loop's end of the guard thread.
pub struct MemoryGuard {
    trip: Arc<Mutex<Option<Trip>>>,
}

impl MemoryGuard {
    /// Start watching, or `None` where the kernel's figures cannot be read.
    /// Not on Android, whose low-memory killer owns this decision. `floor_mb` of
    /// `0` derives the floor from total RAM; `pressure_pct` of `0` ignores PSI.
    pub fn start(waker: UserEventSender, floor_mb: u32, pressure_pct: u32) -> Option<Self> {
        if cfg!(target_os = "android") {
            return None;
        }
        let total_kb = meminfo_kb(&std::fs::read_to_string(MEMINFO).ok()?, "MemTotal:")?;
        let mut judge = Judge::new(total_kb, floor_mb, pressure_pct);
        log::info!(
            "memory guard: floor {} MB, pressure {}",
            judge.floor_kb / 1024,
            match (judge.pressure_pct, read_pressure()) {
                (None, _) => "off".to_string(),
                (Some(_), None) => "unavailable".to_string(),
                (Some(pct), Some(_)) => format!("{pct}%"),
            },
        );
        let trip = Arc::new(Mutex::new(None));
        let slot = trip.clone();
        std::thread::Builder::new()
            .name("memory-guard".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(SAMPLE_INTERVAL);
                    let now = Instant::now();
                    // Lets the loop's own deadline fire without another event.
                    if judge.quiet(now) {
                        waker.send(UserEvent::BrowserWakeup);
                        continue;
                    }
                    let Some(sample) = read_sample() else {
                        continue;
                    };
                    if let Some(found) = judge.assess(sample, now) {
                        // Here too: a busy main loop may never reach its own log line.
                        log::warn!("memory guard: tripped, {found}");
                        if let Ok(mut guard) = slot.lock() {
                            *guard = Some(found);
                        }
                        waker.send(UserEvent::BrowserWakeup);
                    }
                }
            })
            .ok()?;
        Some(Self { trip })
    }

    /// The trip raised since the last call, if any.
    pub fn take_trip(&self) -> Option<Trip> {
        self.trip.lock().ok().and_then(|mut guard| guard.take())
    }
}

const MEMINFO: &str = "/proc/meminfo";
const VMSTAT: &str = "/proc/vmstat";
const PRESSURE: &str = "/proc/pressure/memory";

fn read_sample() -> Option<Sample> {
    let text = std::fs::read_to_string(MEMINFO).ok()?;
    Some(Sample {
        available_kb: meminfo_kb(&text, "MemAvailable:")?,
        swap_total_kb: meminfo_kb(&text, "SwapTotal:").unwrap_or(0),
        swap_free_kb: meminfo_kb(&text, "SwapFree:").unwrap_or(0),
        swap_pages: std::fs::read_to_string(VMSTAT)
            .ok()
            .and_then(|text| swap_pages(&text)),
        some_avg10: read_pressure(),
    })
}

fn read_pressure() -> Option<f32> {
    some_avg10(&std::fs::read_to_string(PRESSURE).ok()?)
}

fn meminfo_kb(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix(key))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// The sum of the [`SWAP_COUNTERS`] present in `/proc/vmstat`'s `name value`
/// lines; `None` when none is.
fn swap_pages(text: &str) -> Option<u64> {
    text.lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(name, _)| SWAP_COUNTERS.contains(name))
        .filter_map(|(_, value)| value.trim().parse::<u64>().ok())
        .reduce(|sum, value| sum + value)
}

/// `avg10` of the `some` line: `some avg10=1.23 avg60=... total=...`.
fn some_avg10(text: &str) -> Option<f32> {
    text.lines()
        .find_map(|line| line.strip_prefix("some "))?
        .split_whitespace()
        .find_map(|field| field.strip_prefix("avg10="))?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB_KB: u64 = 1024 * 1024;
    const PRESSURE_PCT: u32 = 10;

    fn sample(
        available_kb: u64,
        swap_total_kb: u64,
        swap_free_kb: u64,
        psi: Option<f32>,
    ) -> Sample {
        Sample {
            available_kb,
            swap_total_kb,
            swap_free_kb,
            swap_pages: None,
            some_avg10: psi,
        }
    }

    /// A sample at `psi` with swap in use and the swap counters at `pages`.
    fn counted(pages: u64, psi: f32) -> Sample {
        Sample {
            swap_pages: Some(pages),
            ..sample(500 * 1024, 256 * 1024, 100 * 1024, Some(psi))
        }
    }

    #[test]
    fn parses_proc_files() {
        let meminfo = "MemTotal:         998244 kB\nMemAvailable:     123456 kB\nSwapFree:  0 kB\n";
        assert_eq!(meminfo_kb(meminfo, "MemTotal:"), Some(998244));
        assert_eq!(meminfo_kb(meminfo, "MemAvailable:"), Some(123456));
        assert_eq!(meminfo_kb(meminfo, "SwapTotal:"), None);
        let psi = "some avg10=27.50 avg60=3.10 avg300=0.80 total=123\nfull avg10=9.00 avg60=1.00 avg300=0.20 total=45\n";
        assert_eq!(some_avg10(psi), Some(27.5));
        let vmstat =
            "nr_free_pages 1000\npswpin 340\npswpout 576\nzswpin 4\nzswpout 6\nzswpwb 99\n";
        assert_eq!(swap_pages(vmstat), Some(340 + 576 + 4 + 6));
        assert_eq!(swap_pages("nr_free_pages 1000\n"), None);
    }

    #[test]
    fn floor_is_a_fifth_of_ram_capped() {
        assert_eq!(
            Judge::new(GB_KB, 0, PRESSURE_PCT).floor_kb,
            GB_KB / FLOOR_DIVISOR
        );
        assert_eq!(
            Judge::new(32 * GB_KB, 0, PRESSURE_PCT).floor_kb,
            FLOOR_MAX_KB
        );
    }

    #[test]
    fn configured_floor_overrides_the_derived_one() {
        assert_eq!(Judge::new(GB_KB, 300, PRESSURE_PCT).floor_kb, 300 * 1024);
    }

    /// One sample under the floor is a spike; a second in a row trips.
    #[test]
    fn low_memory_needs_consecutive_samples() {
        let mut judge = Judge::new(GB_KB, 0, PRESSURE_PCT);
        let now = Instant::now();
        let low = sample(50 * 1024, 0, 0, None);
        let fine = sample(500 * 1024, 0, 0, None);
        assert_eq!(judge.assess(low, now), None);
        assert_eq!(judge.assess(fine, now), None);
        assert_eq!(judge.assess(low, now), None);
        assert!(matches!(
            judge.assess(low, now),
            Some(Trip::LowMemory { .. })
        ));
    }

    /// Free swap is headroom: a board browsing on swap by design is not short.
    #[test]
    fn free_swap_counts_as_headroom() {
        let mut judge = Judge::new(GB_KB, 0, PRESSURE_PCT);
        let now = Instant::now();
        let on_swap = sample(20 * 1024, 512 * 1024, 400 * 1024, None);
        assert_eq!(judge.assess(on_swap, now), None);
        assert_eq!(judge.assess(on_swap, now), None);
    }

    /// Without the swap counters, pressure trips once any swap is in use.
    #[test]
    fn pressure_trips_only_while_swapping() {
        let mut judge = Judge::new(GB_KB, 0, PRESSURE_PCT);
        let now = Instant::now();
        let no_swap_used = sample(500 * 1024, 256 * 1024, 256 * 1024, Some(40.0));
        assert_eq!(judge.assess(no_swap_used, now), None);
        let swapping = sample(500 * 1024, 256 * 1024, 100 * 1024, Some(40.0));
        let free = Headroom {
            ram_kb: 500 * 1024,
            swap_kb: 100 * 1024,
        };
        assert_eq!(
            judge.assess(swapping, now),
            Some(Trip::Pressure {
                some_avg10: 40.0,
                free
            })
        );
    }

    /// Swap in use but idle is not swapping: the counters have to move.
    #[test]
    fn pressure_needs_swap_traffic() {
        let mut judge = Judge::new(GB_KB, 0, PRESSURE_PCT);
        let now = Instant::now();
        assert_eq!(judge.assess(counted(100, 40.0), now), None);
        let later = now + SAMPLE_INTERVAL;
        assert_eq!(judge.assess(counted(100, 40.0), later), None);
        assert!(matches!(
            judge.assess(counted(101, 40.0), later + SAMPLE_INTERVAL),
            Some(Trip::Pressure { .. })
        ));
    }

    /// Traffic counts as swapping until [`SWAP_WINDOW`] after the counters last moved.
    #[test]
    fn swap_traffic_lasts_the_window() {
        let now = Instant::now();
        let moved = || {
            let mut judge = Judge::new(GB_KB, 0, PRESSURE_PCT);
            judge.assess(counted(100, 0.0), now);
            judge.assess(counted(200, 0.0), now);
            judge
        };
        let inside = now + SWAP_WINDOW - SAMPLE_INTERVAL;
        assert!(moved().assess(counted(200, 40.0), inside).is_some());
        assert_eq!(moved().assess(counted(200, 40.0), now + SWAP_WINDOW), None);
    }

    /// The first sample past the cooldown is a new baseline, not traffic.
    #[test]
    fn the_cooldown_resets_the_swap_baseline() {
        let mut judge = Judge::new(GB_KB, 0, PRESSURE_PCT);
        let now = Instant::now();
        judge.assess(counted(100, 40.0), now);
        assert!(judge.assess(counted(200, 40.0), now).is_some());
        let after = now + COOLDOWN;
        assert_eq!(judge.assess(counted(900, 40.0), after), None);
        assert!(
            judge
                .assess(counted(901, 40.0), after + SAMPLE_INTERVAL)
                .is_some()
        );
    }

    #[test]
    fn zero_pressure_never_trips() {
        let mut judge = Judge::new(GB_KB, 0, 0);
        let swapping = sample(500 * 1024, 256 * 1024, 100 * 1024, Some(100.0));
        assert_eq!(judge.assess(swapping, Instant::now()), None);
    }

    #[test]
    fn stays_quiet_through_the_cooldown() {
        let mut judge = Judge::new(GB_KB, 0, PRESSURE_PCT);
        let now = Instant::now();
        let swapping = sample(500 * 1024, 256 * 1024, 100 * 1024, Some(40.0));
        assert!(judge.assess(swapping, now).is_some());
        assert_eq!(judge.assess(swapping, now + COOLDOWN / 2), None);
        assert!(judge.assess(swapping, now + COOLDOWN).is_some());
    }
}
