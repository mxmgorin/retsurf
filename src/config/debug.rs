use crate::config::token_enum::token_enum;
use log::LevelFilter;
use serde::{Deserialize, Serialize};

token_enum! {
    /// The most detailed lines the log keeps.
    pub enum LogLevel {
        default Info;
        Error => "error", "Errors",
        Warn => "warn", "Warnings",
        Info => "info", "Info",
        /// retsurf's own debug lines; the engine stays at info.
        Debug => "debug", "Debug",
    }
}

impl LogLevel {
    pub fn filter(self) -> LevelFilter {
        match self {
            LogLevel::Error => LevelFilter::Error,
            LogLevel::Warn => LevelFilter::Warn,
            LogLevel::Info => LevelFilter::Info,
            LogLevel::Debug => LevelFilter::Debug,
        }
    }
}

// Own module: a file holds one `token_enum!`, whose tests take a fixed name.
mod memory_use {
    use crate::config::token_enum::token_enum;

    token_enum! {
        /// Where Servo's live memory report goes, rolled up by subsystem.
        pub enum MemoryUse {
            default Off;
            Off => "off", "Off",
            /// A corner panel, over the screen it measures.
            Screen => "screen", "On screen",
            /// The log, for a device read over ssh.
            Log => "log", "In log",
            Both => "both", "Both",
        }
    }

    impl MemoryUse {
        pub fn on_screen(self) -> bool {
            matches!(self, Self::Screen | Self::Both)
        }

        pub fn in_log(self) -> bool {
            matches!(self, Self::Log | Self::Both)
        }
    }
}

pub use memory_use::MemoryUse;

/// Developer/diagnostic toggles (`[debug]` in the config). Off by default and
/// not surfaced in the Settings GUI — these are hand-edited in `retsurf.toml`
/// for on-device profiling.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DebugConfig {
    pub log_level: LogLevel,
    pub memory_use: MemoryUse,
    /// Log how long each frame's paint takes, averaged over a second. The one
    /// number that decides whether software rendering is usable on a given device.
    pub frame_timing: bool,
    /// CPU and major faults per thread family, plus run totals at exit — what
    /// `frame_timing` cannot say: work done, or waiting. See
    /// [`crate::platform::thread_cpu`].
    pub thread_cpu: bool,
}
