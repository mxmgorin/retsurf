//! Ad blocking: Servo's `load_web_resource` hook runs every network request
//! through Brave's adblock-rust engine, and [`crate::browser`] answers a blocked
//! one with an empty response. The engine is not thread-safe, so it stays on
//! the main thread: a background thread downloads the lists and hands back a
//! serialized engine, also cached in the data dir, which the main thread loads
//! on its next check. Only network rules are parsed, since the hook filters
//! requests and cosmetic rules would sit unused.

use crate::config::{self, AdblockConfig};
use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions, RuleTypes};
use adblock::request::Request;
use content_security_policy::Destination;
use servo::WebResourceRequest;
use std::cell::{Cell, RefCell};
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub struct Adblock {
    enabled: Cell<bool>,
    /// The engine, present once loaded — from cache when switched on, or lazily
    /// from `fresh` once the builder thread delivers.
    engine: RefCell<Option<Engine>>,
    /// Serialized engine handed over by the builder thread.
    fresh: Arc<Mutex<Option<Vec<u8>>>>,
}

impl Adblock {
    pub fn new(cfg: &AdblockConfig) -> Self {
        let adblock = Self {
            enabled: Cell::new(false),
            engine: RefCell::new(None),
            fresh: Arc::new(Mutex::new(None)),
        };
        adblock.set_config(cfg);
        adblock
    }

    /// Whether it blocks.
    pub fn enabled(&self) -> bool {
        self.enabled.get()
    }

    /// Follow `cfg.enabled`: on loads the engine (building it in the background
    /// when the cache is missing or stale), off frees it.
    pub fn set_config(&self, cfg: &AdblockConfig) {
        if self.enabled.replace(cfg.enabled) == cfg.enabled {
            return;
        }
        if !cfg.enabled {
            *self.engine.borrow_mut() = None;
            return;
        }
        let cache = cache_path();
        *self.engine.borrow_mut() = load_cached(&cache);
        let missing = self.engine.borrow().is_none();
        if (missing || cache_is_stale(&cache, cfg.update_days)) && !cfg.lists.is_empty() {
            let lists = cfg.lists.clone();
            let fresh = self.fresh.clone();
            std::thread::spawn(move || build_engine(lists, cache, fresh));
        }
    }

    /// Whether this request should be blocked. Lazily swaps in a freshly built
    /// engine when the builder thread has delivered one.
    pub fn should_block(&self, request: &WebResourceRequest) -> bool {
        if !self.enabled.get() {
            return false;
        }
        self.take_fresh();
        let engine = self.engine.borrow();
        let Some(engine) = engine.as_ref() else {
            return false;
        };
        // Never block the page itself, only subresources / frames.
        if request.is_for_main_frame {
            return false;
        }
        let url = request.url.as_str();
        let source = request
            .referrer_url
            .as_ref()
            .map(servo::ServoUrl::as_str)
            .unwrap_or(url);
        let Ok(req) = Request::new(
            url,
            source,
            request_type(request.destination),
            request.method.as_str(),
        ) else {
            return false;
        };
        engine.check_network_request(&req).should_block()
    }

    /// Move a builder-thread DAT (if one arrived) into the live engine.
    fn take_fresh(&self) {
        // try_lock: never stall request handling on the builder thread.
        let Ok(mut fresh) = self.fresh.try_lock() else {
            return;
        };
        let Some(dat) = fresh.take() else {
            return;
        };
        drop(fresh);
        match deserialize(&dat) {
            Some(engine) => {
                log::info!("adblock: fresh engine active ({} bytes)", dat.len());
                *self.engine.borrow_mut() = Some(engine);
            }
            None => log::warn!("adblock: discarding undeserializable fresh engine"),
        }
    }
}

/// Named apart from the `adblock.dat` that held cosmetic rules too, so an engine
/// built before that changed is rebuilt rather than loaded.
fn cache_path() -> String {
    let dir = config::cache_dir();
    let _ = std::fs::remove_file(format!("{dir}adblock.dat"));
    format!("{dir}adblock-net.dat")
}

fn deserialize(dat: &[u8]) -> Option<Engine> {
    let mut engine = Engine::default();
    match engine.deserialize(dat) {
        Ok(()) => Some(engine),
        Err(e) => {
            log::warn!("adblock: could not deserialize engine: {e:?}");
            None
        }
    }
}

fn load_cached(path: &str) -> Option<Engine> {
    let dat = std::fs::read(path).ok()?;
    let engine = deserialize(&dat);
    if engine.is_some() {
        log::info!("adblock: loaded cached engine ({} bytes)", dat.len());
    }
    engine
}

/// Whether the cached engine is older than the refresh interval (`0` = never
/// refresh). Unreadable metadata counts as stale.
fn cache_is_stale(path: &str, update_days: u64) -> bool {
    if update_days == 0 {
        return false;
    }
    let Ok(modified) = std::fs::metadata(path).and_then(|m| m.modified()) else {
        return true;
    };
    SystemTime::now()
        .duration_since(modified)
        .map(|age| age > Duration::from_secs(update_days * 86_400))
        .unwrap_or(false)
}

/// Builder thread: download the filter lists, build and serialize an engine,
/// cache the DAT, and hand it to the main thread via `out`. Lists that fail to
/// download are skipped; with none at all, the existing engine stays as is.
fn build_engine(lists: Vec<String>, cache: String, out: Arc<Mutex<Option<Vec<u8>>>>) {
    let mut filter_set = FilterSet::new(false);
    let opts = ParseOptions {
        rule_types: RuleTypes::NetworkOnly,
        ..ParseOptions::default()
    };
    let mut fetched = 0usize;
    for url in &lists {
        match fetch_list(url) {
            Ok(text) => {
                filter_set.add_filter_list(text, opts);
                fetched += 1;
                log::info!("adblock: fetched list `{url}`");
            }
            Err(e) => log::warn!("adblock: could not fetch list `{url}`: {e}"),
        }
    }
    if fetched == 0 {
        return;
    }
    let engine = Engine::new_with_filter_set(filter_set);
    let dat = engine.serialize();
    if let Err(e) = std::fs::write(&cache, &dat) {
        log::warn!("adblock: could not write engine cache: {e}");
    }
    *out.lock().expect("no panics under this lock") = Some(dat);
}

fn fetch_list(url: &str) -> Result<String, String> {
    let mut text = String::new();
    crate::platform::net::get(url)
        .call()
        .map_err(|e| e.to_string())?
        .into_body()
        .into_reader()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    Ok(text)
}

/// Map a fetch destination to adblock-rust's request-type string.
fn request_type(destination: Destination) -> &'static str {
    match destination {
        Destination::Document => "document",
        Destination::Frame | Destination::IFrame | Destination::Embed | Destination::Object => {
            "subdocument"
        }
        Destination::Script
        | Destination::Worker
        | Destination::SharedWorker
        | Destination::ServiceWorker
        | Destination::AudioWorklet
        | Destination::PaintWorklet
        | Destination::Xslt => "script",
        Destination::Style => "stylesheet",
        Destination::Image => "image",
        Destination::Font => "font",
        Destination::Audio | Destination::Video | Destination::Track => "media",
        // Fetch/XHR requests arrive with no specific destination.
        Destination::None | Destination::Json => "xhr",
        _ => "other",
    }
}
