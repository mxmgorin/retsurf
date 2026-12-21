//! The log: each record goes to the console (stderr, or logcat on Android) and
//! to this run's file, `retsurf.log` in the data dir unless `RETSURF_LOG_FILE`
//! names another or, as `-`, none. Each start moves the last run's file to
//! `retsurf.prev.log`, so a crashed run's log outlives the relaunch. The level
//! is the one [`set_level`] gives, unless `RETSURF_LOG_LEVEL` sets the filters.

use crate::config::{LogLevel, data_dir};
use log::{Log, Metadata, Record};
use std::fs::File;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The engine's module that logs every request's cookie header at info.
const COOKIE_LOG: &str = "net::cookie_storage";
/// The root of this crate's module paths, the only ones logging at debug.
const OWN_LOG: &str = env!("CARGO_CRATE_NAME");
/// This run's log and the last run's, in the data dir; Android's `LogProvider`
/// lists the same names.
const FILE: &str = "retsurf.log";
const PREV_FILE: &str = "retsurf.prev.log";
/// `RETSURF_LOG_FILE` for no file.
const NO_FILE: &str = "-";

/// The file this run logs to.
static PATH: OnceLock<PathBuf> = OnceLock::new();
/// Whether `RETSURF_LOG_LEVEL` set the filters, which [`set_level`] then leaves be.
static PINNED: AtomicBool = AtomicBool::new(false);

/// Starts the log at the default level. Call once, before anything logs.
pub fn init() {
    let pinned = std::env::var("RETSURF_LOG_LEVEL").ok();
    let filters = match &pinned {
        // Cookies first, so the variable can still ask for them.
        Some(own) => format!("{COOKIE_LOG}=warn,{own}"),
        // The most each side logs; `set_level` caps both.
        None => format!("info,{OWN_LOG}=debug,{COOKIE_LOG}=warn"),
    };
    let (file, open_error) = match open_file() {
        Ok(file) => (file, None),
        Err(e) => (None, Some(e)),
    };
    let tee = Tee {
        console: console(&filters),
        file: file.map(|file| {
            env_logger::Builder::new()
                .parse_filters(&filters)
                .write_style(env_logger::WriteStyle::Never)
                .target(env_logger::Target::Pipe(Box::new(file)))
                .build()
        }),
    };
    let level = match pinned {
        Some(_) => env_logger::Builder::new()
            .parse_filters(&filters)
            .build()
            .filter(),
        None => LogLevel::default().filter(),
    };
    if log::set_boxed_logger(Box::new(tee)).is_ok() {
        log::set_max_level(level);
        PINNED.store(pinned.is_some(), Ordering::Relaxed);
    }
    if let Some(e) = open_error {
        log::warn!("{e}");
    }
}

/// Caps the log at `level`, unless `RETSURF_LOG_LEVEL` set the filters.
pub fn set_level(level: LogLevel) {
    if !PINNED.load(Ordering::Relaxed) {
        log::set_max_level(level.filter());
    }
}

/// Whether this run logs to a file.
pub fn has_file() -> bool {
    PATH.get().is_some()
}

/// Hands the log files to the system share sheet.
#[cfg(target_os = "android")]
pub fn reveal() -> Result<(), String> {
    match crate::platform::android::share_logs() {
        true => Ok(()),
        false => Err("could not open the share sheet".to_string()),
    }
}

/// Opens the log file's folder in the file manager.
#[cfg(not(target_os = "android"))]
pub fn reveal() -> Result<(), String> {
    let path = PATH.get().ok_or("no log file")?;
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    let folder = path.parent().expect("an absolute file path has a parent");
    let url = url::Url::from_directory_path(folder)
        .map_err(|()| format!("`{}` has no file URL", folder.display()))?;
    open_url(url.as_str())
}

/// Hands `url` to `xdg-open`: SDL_OpenURL is newer than the oldest system SDL
/// the Linux builds link.
#[cfg(target_os = "linux")]
fn open_url(url: &str) -> Result<(), String> {
    let mut child = std::process::Command::new("xdg-open")
        .arg(url)
        // As SDL_OpenURL does: a launcher's preload is not meant for the opened app.
        .env_remove("LD_PRELOAD")
        .spawn()
        .map_err(|e| format!("xdg-open: {e}"))?;
    // Reaped off-thread: the opener may block until the app it starts exits.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Hands `url` to the system's opener.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn open_url(url: &str) -> Result<(), String> {
    sdl2::url::open_url(url).map_err(|e| e.to_string())
}

/// Opens this run's file, first moving the last run's aside when it is the
/// default one; `None` when `RETSURF_LOG_FILE` asks for none.
fn open_file() -> Result<Option<File>, String> {
    let path = match std::env::var("RETSURF_LOG_FILE") {
        Ok(path) if path == NO_FILE => return Ok(None),
        Ok(path) => PathBuf::from(path),
        Err(_) => {
            let dir = data_dir();
            let path = PathBuf::from(format!("{dir}{FILE}"));
            match std::fs::rename(&path, format!("{dir}{PREV_FILE}")) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("could not keep the last log: {e}"));
                }
                _ => path,
            }
        }
    };
    let file = File::create(&path)
        .map_err(|e| format!("could not open the log file `{}`: {e}", path.display()))?;
    let _ = PATH.set(path);
    Ok(Some(file))
}

/// stderr, colored as `RETSURF_LOG_STYLE` asks.
#[cfg(not(target_os = "android"))]
fn console(filters: &str) -> env_logger::Logger {
    let style = std::env::var("RETSURF_LOG_STYLE");
    env_logger::Builder::new()
        .parse_filters(filters)
        .parse_write_style(style.as_deref().unwrap_or("always"))
        .build()
}

/// Logcat (`adb logcat -s retsurf`).
#[cfg(target_os = "android")]
fn console(filters: &str) -> android_logger::AndroidLogger {
    android_logger::AndroidLogger::new(
        android_logger::Config::default()
            .with_tag("retsurf")
            .with_filter(android_logger::FilterBuilder::new().parse(filters).build()),
    )
}

/// A logger writing each record to the console and, when one could be opened, a file.
struct Tee<C> {
    console: C,
    file: Option<env_logger::Logger>,
}

impl<C: Log> Log for Tee<C> {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.console.enabled(metadata)
    }

    fn log(&self, record: &Record) {
        self.console.log(record);
        if let Some(file) = &self.file {
            file.log(record);
        }
    }

    fn flush(&self) {
        self.console.flush();
        if let Some(file) = &self.file {
            file.flush();
        }
    }
}
