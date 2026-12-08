//! The application core: construction, the main loop, and command execution.
//! The command vocabulary is defined in [`crate::command`]; the contextual-input
//! routing (gamepad / keyboard intents against the current UI state) lives in
//! [`router`].

mod execute;
mod memory_guard;
mod router;

use crate::command::{
    AppCommand, DrawerAction, GameInputMapsAction, GameMapEditAction, HomeAction, HubAction,
    InputCommand, IntroAction, PromptAction, SettingsAction, UpdateNoticeAction,
};

use crate::browser::{AppBrowser, Favicon, LocalSite};
use crate::data::{page_icons, session::Session};
use crate::event::handler::AppEventHandler;
use crate::event::nav_repeat::NavRepeat;
use crate::event::user::UserEventSender;
use crate::overlay::osk::auto_show::{self, AutoShow};
use crate::overlay::osk::OskCommand;
use crate::platform::clipboard::Clipboard;
use crate::ui::{AppUi, Toast, NOTICE};
use crate::{config::AppConfig, platform::window::AppWindow};
use egui_phosphor::bold;
use sdl2::Sdl;
use std::time::{Duration, Instant};

pub struct App {
    event_handler: AppEventHandler,
    config: AppConfig,
    window: AppWindow,
    /// Cleared by [`App::shutdown`]; the main loop runs while it holds.
    running: bool,
    browser: AppBrowser,
    ui: AppUi,
    /// For handing to download workers so they can wake the idle-blocked loop.
    event_sender: UserEventSender,
    /// Router timing for analog motion (cursor-speed integration).
    last_tick: Instant,
    /// Held-stick steps over an overlay.
    nav_repeat: NavRepeat,
    /// When the keyboard rises by itself (`[osk] auto_show`).
    osk_auto_show: AutoShow,
    /// The page a site last sent in a download's place, and when it opened.
    last_download_page: Option<(String, Instant)>,
    /// Whether the last frame asked for the system keyboard.
    #[cfg(target_os = "android")]
    system_keyboard_up: bool,
    /// A bookmark with settings asked to be removed, by id, and when: a second
    /// ask while its toast shows removes it.
    bookmark_remove_armed: Option<(String, Instant)>,
    /// The config changed by a press and not yet written: the flush writes
    /// it, so a run of presses costs one write.
    config_dirty: bool,
    /// Problems with the theme's files at startup, not yet shown.
    theme_problems: Vec<String>,
    /// The bookmark whose setting overrides the config holds, by id.
    applied_site: Option<String>,
    /// The global values of the site settings while a bookmark's overrides
    /// stand in for them.
    site_base: Option<toml::Table>,
    /// What the per-frame site sync last looked at.
    site_seen: Option<execute::SiteSeen>,
    /// The tabs to reopen at startup (`[browser] restore_tabs`).
    session: Session,
    /// Last time the deferred stores (history, tab session) were written. The
    /// flush only fires on frames the loop is already awake for, so it never
    /// wakes an idle loop.
    last_flush: Instant,
    /// Last time a memory report was requested (debug overlay only). Throttles
    /// the requests to [`MEMORY_REPORT_INTERVAL`] since each one walks every reporter.
    last_memory_report: Instant,
    /// When to hand the allocator's free memory back (see [`HEAP_TRIM_DELAY`]).
    heap_trim_at: Option<Instant>,
    /// `None` where system memory cannot be read.
    memory_guard: Option<crate::platform::memory_guard::MemoryGuard>,
    /// When a trip requested the report naming the tab to close.
    memory_guard_asked: Option<Instant>,
    /// Last time the report was written to the log (see [`MEMORY_LOG_INTERVAL`]).
    last_memory_log: Instant,
    /// Paint timing for `[debug] frame_timing`; inert unless that is on.
    frame_timer: FrameTimer,
    /// Per-thread cost for `[debug] thread_cpu`; inert unless that is on.
    thread_cpu: crate::platform::thread_cpu::ThreadCpu,
    /// Holds `performance` while a page loads (`[performance] cpu_boost_on_load`).
    cpu_boost: crate::platform::cpufreq::LoadBoost,
    /// When the last frame reached the panel: a present must not outrun it.
    last_present: Instant,
    /// When the last pass ended: a pass that presented nothing must not free-run.
    last_pass: Instant,
    /// Holds `SDL_INIT_AUDIO` open for the WebAudio backend ([`crate::media`]);
    /// dropping it closes the sinks' devices. `None` when audio is off/unavailable.
    _audio: Option<sdl2::AudioSubsystem>,
    /// A local site's page, opened in place of the usual first tabs; the saved
    /// session is left alone while it runs.
    launch_url: Option<String>,
    /// A kiosk session: the first page runs in Game Mode with no browser UI over
    /// it, and the saved session is left alone.
    kiosk: bool,
}

/// How often the main loop flushes the deferred stores — history and the tab
/// session — to disk, on frames it is awake for anyway. Coalesces the writes
/// that used to rewrite `history.toml` on every page load.
const FLUSH_INTERVAL: Duration = Duration::from_secs(5);

/// How often the debug memory overlay (`[debug] memory_overlay`) refreshes its
/// figures by asking Servo for a new report.
const MEMORY_REPORT_INTERVAL: Duration = Duration::from_secs(1);

/// How often those figures also reach the log — the only way to read them on a
/// device whose screen is not where the answer is wanted.
const MEMORY_LOG_INTERVAL: Duration = Duration::from_secs(10);

/// How long after a navigation the allocator is asked for its free memory back:
/// long enough that the document being replaced has finished going away.
const HEAP_TRIM_DELAY: Duration = Duration::from_secs(5);

/// How soon the same page coming back in a download's place counts as a loop.
const DOWNLOAD_PAGE_LOOP: Duration = Duration::from_secs(60);

/// How long a pass that neither presented nor waited on the queue sleeps, where
/// the backend has no frame cap of its own — nothing else is left to pace it.
const SKIPPED_PASS_INTERVAL: Duration = Duration::from_millis(16);

impl App {
    pub fn new(
        sdl: &mut Sdl,
        config: AppConfig,
        local_site: Option<LocalSite>,
        kiosk: bool,
    ) -> Result<Self, String> {
        // Before the window: styling its first context reads the palette.
        let theme_problems = crate::ui::set_theme(&config.interface);
        log::info!("init: creating window");
        let mut window = AppWindow::new(
            sdl,
            &config.display,
            config.performance.max_fps,
            config.performance.webgl,
            crate::ui::init_egui_ctx,
        )?;
        // Before the engine, whose startup blocks this thread.
        window.run_ui(crate::ui::add_splash);
        window.paint((0, 0), false);
        // Before the browser: whichever media backend lands first is the one that sticks.
        let audio = crate::media::init(sdl, &config.audio, &config.video);
        log::info!("init: window ready; creating browser");
        let event_sender = UserEventSender::new();
        let clipboard = Clipboard::new(sdl.video()?.clipboard());
        let launch_url = local_site.as_ref().map(|site| site.start_url.to_string());
        let browser = AppBrowser::new(
            window.rendering_ctx(),
            event_sender.clone(),
            clipboard,
            local_site,
            config
                .performance
                .webgl_texture_units(window.software_webgl()),
            &config,
        )?;
        if kiosk {
            browser.set_kiosk();
        }
        log::info!("init: browser ready; creating event handler + ui");
        // After the engine's threads exist: a thread inherits its creator's
        // nice, so earlier would renice all 59 of them instead of one.
        crate::platform::priority::prioritize_main();
        let event_handler = AppEventHandler::new(sdl, config.controls.clone(), kiosk)?;
        let mut ui = AppUi::new(
            &window,
            &config.interface,
            &config.home,
            &config.history,
            &config.downloads,
            &config.osk,
            &config.controls,
            &config.debug,
            &config.update,
            crate::browser::effective_user_agent(&config.browser),
        );
        ui.set_search_engines(&config.browser);
        ui.set_shader(&config.game_mode.view.shader);
        ui.set_shader_resolution(config.game_mode.view.shader_resolution);
        ui.set_game_cursor(config.game_mode.view.cursor);
        ui.set_kiosk(kiosk);
        log::info!("init: app constructed");

        // Read before `config` moves into the struct below.
        let frame_timer = FrameTimer::new(config.debug.frame_timing);
        let thread_cpu = crate::platform::thread_cpu::ThreadCpu::new(config.debug.thread_cpu);
        let cpu_boost =
            crate::platform::cpufreq::LoadBoost::new(config.performance.cpu_boost_on_load);
        let memory_guard = crate::platform::memory_guard::MemoryGuard::start(
            event_sender.clone(),
            config.performance.memory_guard_floor_mb,
            config.performance.memory_guard_pressure,
        );
        Ok(Self {
            config,
            window,
            browser,
            event_handler,
            ui,
            event_sender,
            running: false,
            last_tick: Instant::now(),
            nav_repeat: NavRepeat::new(),
            osk_auto_show: AutoShow::new(),
            last_download_page: None,
            #[cfg(target_os = "android")]
            system_keyboard_up: false,
            bookmark_remove_armed: None,
            config_dirty: false,
            theme_problems,
            applied_site: None,
            site_base: None,
            site_seen: None,
            session: Session::load(),
            last_flush: Instant::now(),
            last_memory_report: Instant::now(),
            last_memory_log: Instant::now(),
            heap_trim_at: None,
            memory_guard,
            memory_guard_asked: None,
            frame_timer,
            thread_cpu,
            cpu_boost,
            last_present: Instant::now(),
            last_pass: Instant::now(),
            _audio: audio,
            launch_url,
            kiosk,
        })
    }

    /// Hand the page the panel it is on. Only a resize or a move can change it,
    /// so it is pushed at those rather than measured every frame.
    pub(super) fn sync_screen_geometry(&self) {
        let (screen, window) = self.window.screen_geometry();
        self.browser.set_screen_geometry(screen, window);
    }

    /// Run the main loop; `game_mode` enters Game Mode before the first page
    /// loads, `open` opens that bookmark in place of the usual first tabs.
    pub fn run(mut self, game_mode: bool, open: Option<String>) {
        self.sync_screen_geometry();
        // Both before the first tab: a page reads `devicePixelRatio` and
        // `screen` while it parses, and only some read them again on resize.
        self.ui.seed_scale(&self.window, &self.browser);
        // A pad plugged in before we started sends no connect event of its own.
        self.event_handler.announce_pads(&self.browser);
        self.prune_page_icons();
        // The first tab is built on the bookmark's page: a load sent to a tab
        // still on its first one is lost.
        let bookmark = open.as_deref().and_then(|id| {
            let at = self.ui.hub.bookmarks.position(id);
            if at.is_none() {
                log::warn!("bookmark `{id}` did not load; opening the usual tabs");
            }
            at
        });
        let first = bookmark
            .map(|at| self.ui.hub.bookmarks.all()[at].url.clone())
            .or_else(|| self.launch_url.clone());
        let mut commands = Vec::with_capacity(4);
        // Before the first load, which reads the user agent and the engine prefs.
        let site = match bookmark {
            Some(at) => Some(self.ui.hub.bookmarks.all()[at].id.clone()),
            None => first
                .as_deref()
                .and_then(|url| self.ui.hub.bookmarks.for_url(url))
                .map(|b| b.id.clone()),
        };
        self.switch_site(site, false, &mut commands);
        self.open_first_tabs(first.as_deref());
        let theme_problems = std::mem::take(&mut self.theme_problems);
        self.ui
            .report_theme(&self.config.interface.theme, &theme_problems);
        if let Some(at) = bookmark {
            self.start_bookmark(at, &mut commands);
        }
        // Before the page loads: a game sizes its canvas once.
        if game_mode && !self.browser.in_game_mode() {
            self.enter_game_mode(&mut commands);
        }
        // A launch that names its page or its mode wants that first.
        if first.is_none() && !game_mode {
            self.open_intro();
        }
        // Throttled background check for a newer build (`[update] auto_check`); its
        // result surfaces via the toolbar update chip, never a blocking prompt.
        if !self.kiosk {
            self.ui.update.auto_check(&self.event_sender);
        }
        self.running = true;

        while self.running {
            self.browser.pump_event_loop();

            // Android can resize the surface on rotation without an SDL
            // size-changed event, leaving egui laid out for the old orientation.
            #[cfg(target_os = "android")]
            self.ui.sync_window_size(&mut self.window);

            // Record any pages the focused webview navigated to this frame. Sourced
            // from real navigations (not address-bar text), so typing doesn't log.
            for url in self.browser.take_visited() {
                self.ui.hub.record_history(&url);
                self.ui.hub.bookmarks.opened(&url);
                self.schedule_heap_trim();
            }
            for (url, title) in self.browser.take_titles() {
                self.ui.hub.history_mut().set_title(&url, &title);
            }
            for (url, icon) in self.browser.take_new_icons() {
                self.store_page_icon(&url, &icon);
            }
            for toast in self.browser.take_toasts() {
                self.ui.toast(crate::ui::browser_toast(toast));
            }

            // A closed document leaves its memory with the allocator rather than
            // the kernel; here that is 200 MB the device swaps around for nothing.
            if self.heap_trim_at.is_some_and(|at| at <= Instant::now()) {
                crate::platform::heap::trim();
                self.heap_trim_at = None;
            }

            // Recording only marks history dirty; the throttled flush collapses a
            // browsing burst to one write, and never schedules an idle wake.
            if self.last_flush.elapsed() >= FLUSH_INTERVAL {
                self.ui.hub.flush_history();
                self.save_session();
                self.flush_config();
                self.last_flush = Instant::now();
                self.session.settle_restore(self.last_flush);
            }

            self.poll_memory_guard();

            // Ask Servo for a report on a throttle, and adopt the latest one to
            // have arrived — it comes back async, a frame or two later.
            if self.ui.memory_reports_wanted() {
                if self.last_memory_report.elapsed() >= MEMORY_REPORT_INTERVAL {
                    self.browser.request_memory_report();
                    self.last_memory_report = Instant::now();
                }
                if let Some(report) = self.browser.take_memory_report() {
                    self.ui.set_memory_summary(report);
                    // Slower than the overlay's refresh: the card should not
                    // be written to every second.
                    if self.last_memory_log.elapsed() >= MEMORY_LOG_INTERVAL {
                        self.ui.log_memory_summary(
                            self.window.egui_ctx(),
                            self.window.compose_bytes(),
                        );
                        self.last_memory_log = Instant::now();
                    }
                }
            }

            // Hold the CPU's fast governor across a load; the linger covers the
            // paint that follows, and needs a frame to fall on to be dropped.
            if self.cpu_boost.follow(self.browser.any_loading()) {
                self.ui.request_repaint();
            }

            // Set before `wait` handles input, so the UI's focus precedence and
            // the router both see `Focus::Home` this frame.
            let home_changed = self.ui.set_home_active(self.browser.on_home_page());
            if home_changed {
                self.ui.set_home_pad(self.event_handler.has_pad());
            }
            self.sync_site(&mut commands);
            if self.site_reader() && self.browser.reader_due() {
                self.browser.enter_reader_if_article();
            }

            let waited = self.event_handler.wait(
                &mut self.window,
                &mut self.ui,
                &mut self.browser,
                &mut commands,
            );

            // A key the map editor's picker took, before the UI is built:
            // the row has to show it on this frame, not the next.
            self.drain_map_pick(&mut commands);

            // Apply background download progress/finishes before building the UI,
            // and start any downloads the browser denied navigation for.
            for finished in self.ui.hub.downloads.poll() {
                if let Some(page) = &finished.page {
                    self.open_download_page(page);
                }
                self.ui.download_finished(&finished);
            }
            for request in self.browser.take_download_requests() {
                match self.ui.hub.downloads.start(request, &self.event_sender) {
                    Some(failed) => self.ui.download_finished(&failed),
                    None => self
                        .ui
                        .toast(Toast::new(bold::DOWNLOAD_SIMPLE, "Download started")),
                }
            }
            // Rumble a page asked for, played here because the main loop owns
            // the SDL controllers.
            for request in self.browser.take_haptic_requests() {
                self.event_handler.haptic(&self.browser, request);
            }

            // Files a page built in JS and handed us whole: ask the signalling
            // pages for them, then save whatever earlier reads returned.
            self.browser.poll_blob_downloads();
            for item in self.browser.take_blob_downloads() {
                let finished = self.ui.hub.downloads.save_captured(item);
                self.ui.download_finished(&finished);
            }

            // Modal page controls (select pickers, JS dialogs): queue fresh
            // ones for the prompt overlay and drop ones Servo retracted.
            let controls = self.browser.take_embedder_controls();
            let dismissed = self.browser.take_dismissed_controls();
            let prompt_changed = !controls.is_empty() || !dismissed.is_empty();
            for control in controls {
                self.ui.prompt.push(control);
            }
            for id in dismissed {
                self.ui.prompt.dismiss(id);
            }

            // Hint mode: hand freshly collected clickable rects to the UI, and
            // start a re-collect once a post-scroll refresh comes due.
            let mut hints_changed = false;
            if let Some(rects) = self.browser.take_hint_rects() {
                self.ui.hints_apply(rects);
                hints_changed = true;
            }
            if self.ui.hints.take_refresh_due() {
                self.browser.collect_hints();
                hints_changed = true;
            }

            // Render the page: into our FBO on GL, into swgl's CPU buffer
            // otherwise. The window composites it under the chrome either way.
            let at = self.frame_timer.mark();
            let page_painted = self.browser.paint();
            self.frame_timer.page_done(at);

            let update_changed = self.ui.update.take_changed();
            let at = self.frame_timer.mark();
            self.ui
                .update(&mut self.window, &mut self.browser, &mut commands);
            self.frame_timer.ui_done(at);

            if self.config.osk.auto_show {
                self.auto_show_osk(&mut commands);
            }

            // Android raises the system soft keyboard to match focus; desktop
            // leaves SDL's always-on text input alone and uses the OSK.
            #[cfg(target_os = "android")]
            self.sync_system_keyboard();

            // egui sizes a fresh overlay invisibly on its first pass, so a change
            // needs a follow-up frame; requested after `update` rebuilt the wait.
            if prompt_changed || home_changed {
                self.ui.request_repaint();
            }

            // Hint rects and update progress arrive on a pass no input woke, so
            // nothing else marks the frame dirty until the next press.
            if hints_changed || update_changed {
                self.ui.request_repaint();
            }

            // Drain in waves: routing a command (e.g. an OSK Enter) may queue more.
            while !commands.is_empty() {
                for command in std::mem::take(&mut commands) {
                    self.execute_command(&command, &mut commands);
                }
            }

            let drew = self.draw(page_painted);
            self.frame_timer.tick();
            self.thread_cpu.tick();
            self.pace_frame(drew, waited);
        }

        self.thread_cpu.report_run();

        // Persist what was buffered since the last throttle tick — `Drop` won't
        // run (we `process::exit` below), so this must be explicit.
        self.save_window_size();
        self.flush_user_data();
        self.session.end_restore();
        self.ui.hub.downloads.discard_partials();
        // `process::exit` below skips every `Drop`, and the governor is
        // machine-wide.
        crate::platform::cpufreq::restore();
        self.window.destroy();

        // Shut Servo down cleanly first — that's when cookies / localStorage
        // are written to disk, so logins survive (see `AppBrowser::shutdown`).
        self.browser.shutdown();

        // Servo's SoftwareRenderingContext leaves its surfman context undestroyed,
        // which trips surfman's own guard and panics. Exit before the destructors.
        std::process::exit(0);
    }

    /// Open the on-screen keyboard for a text field just focused or tapped again,
    /// unless a physical keyboard or mouse reached it.
    fn auto_show_osk(&mut self, out: &mut Vec<AppCommand>) {
        let focus = self.ui.focus();
        let frame = auto_show::Frame {
            tapped: self.event_handler.take_tap(),
            chrome: self.ui.wants_keyboard(),
            page: self.browser.text_input_wants_keyboard(),
            osk_open: focus == crate::ui::Focus::Osk,
            home: focus == crate::ui::Focus::Home,
            // A physical keyboard types already; Android raises its own instead.
            needed: !self.event_handler.hardware_input()
                && !(cfg!(target_os = "android") && self.config.controls.system_keyboard),
            now: Instant::now(),
        };
        let outcome = self.osk_auto_show.read(&frame);
        if outcome.settling {
            self.ui.request_repaint();
        }
        if outcome.show {
            self.ui.osk(OskCommand::Show, &self.browser, out);
        }
    }

    /// Raise the system keyboard while a text field holds focus; one the system
    /// closed (Back) takes that focus with it.
    #[cfg(target_os = "android")]
    fn sync_system_keyboard(&mut self) {
        use crate::platform::window;
        // Re-raising it would swallow every Back.
        if self.system_keyboard_up && !window::text_input_active() {
            self.ui.drop_keyboard_focus();
            self.browser.dismiss_text_input();
        }
        // Not under the OSK: SDL's text view then takes the stick's motion events.
        let osk_up = self.ui.focus() == crate::ui::Focus::Osk;
        let want = self.config.controls.system_keyboard
            && !osk_up
            && (self.ui.wants_keyboard() || self.browser.text_input_focused());
        window::set_text_input(want);
        self.system_keyboard_up = want;
    }

    /// Open in the tab the page a site sent where a file was expected, such as a
    /// sign-in. Not the same page twice in a row: one leading straight back to
    /// the download would loop.
    fn open_download_page(&mut self, url: &str) {
        let looping = self
            .last_download_page
            .as_ref()
            .is_some_and(|(last, at)| last == url && at.elapsed() < DOWNLOAD_PAGE_LOOP);
        if looping {
            self.ui.toast(Toast::warn(
                "The site sent a page again instead of the file",
            ));
            return;
        }
        self.last_download_page = Some((url.to_string(), Instant::now()));
        self.browser.load_page(url);
        self.ui.toast(Toast::new(
            bold::GLOBE_SIMPLE,
            "The site sent a page instead of the file",
        ));
    }

    fn shutdown(&mut self) {
        self.running = false;
    }

    /// Reopen at the size the window was left at. [`AppWindow::remembered_size`]
    /// offers only a size the user chose, so a handheld never rewrites its config.
    fn save_window_size(&mut self) {
        let Some((width, height)) = self.window.remembered_size() else {
            return;
        };
        let before = (self.config.display.width, self.config.display.height);
        (self.config.display.width, self.config.display.height) = (width, height);
        // Clamped like a hand-edited size, so an oversized window settles rather
        // than rewriting the file on every exit.
        self.config.sanitize();
        if (self.config.display.width, self.config.display.height) != before {
            self.save_config();
        }
    }

    /// Fill the empty tab list at startup: `first` when given, else the saved
    /// session, or the home page when there is none. `restore_tabs` off drops
    /// the stored session instead, and a session the last launch died
    /// restoring is skipped with a toast.
    fn open_first_tabs(&mut self, first: Option<&str>) {
        if let Some(url) = first {
            self.browser.open_tab(url);
            return;
        }
        let failed = self.session.take_failed_restore();
        if !self.config.browser.restore_tabs {
            self.session.discard();
        } else if failed && !self.session.urls().is_empty() {
            log::warn!("session: the last launch died restoring its tabs; not reopening them");
            self.ui.toast_for(
                Toast::warn("Tabs not reopened: the browser closed while loading them"),
                NOTICE,
            );
        } else {
            self.session.begin_restore();
            if self
                .browser
                .restore_tabs(self.session.urls(), self.session.active())
            {
                return;
            }
            self.session.end_restore();
        }
        self.browser.open_tab(&self.config.home.page);
    }

    /// Cache `url`'s site icon for the saved lists. With history off only the
    /// bookmarked sites are kept, or the cache would be a history.
    fn store_page_icon(&self, url: &str, icon: &Favicon) {
        let Some(host) = page_icons::host_key(url) else {
            return;
        };
        if self.config.history.enabled || self.ui.hub.icon_hosts(false).contains(&host) {
            page_icons::save(&host, icon);
        }
    }

    /// Drop the icons of hosts nothing references any more: the Hub's stores trim
    /// themselves, the cache does not.
    fn prune_page_icons(&self) {
        let mut keep = self.ui.hub.icon_hosts(true);
        keep.extend(
            self.session
                .urls()
                .iter()
                .filter_map(|u| page_icons::host_key(u)),
        );
        page_icons::prune(&keep);
    }

    /// Ask the allocator for its free memory back once the document being torn
    /// down has finished going away (see [`HEAP_TRIM_DELAY`]).
    fn schedule_heap_trim(&mut self) {
        self.heap_trim_at = Some(Instant::now() + HEAP_TRIM_DELAY);
    }

    /// Write retsurf's own buffered state (history, tab session, config) to disk.
    fn flush_user_data(&mut self) {
        self.ui.hub.flush_history();
        self.save_session();
        self.flush_config();
    }

    /// Write everything kept across restarts to disk, site data included.
    fn persist(&mut self) {
        self.flush_user_data();
        // The OS may kill the app from here on; that is not a failed restore.
        self.session.end_restore();
        self.browser.persist_site_data();
        self.browser.store_http_cache();
    }

    /// Write the config when a press changed it since the last write.
    fn flush_config(&mut self) {
        if self.config_dirty {
            self.save_config();
        }
    }

    /// Snapshot the open tabs for the next launch. A no-op with `restore_tabs`
    /// off, and a tab list unchanged since the last snapshot writes nothing.
    fn save_session(&mut self) {
        if self.config.browser.restore_tabs && self.launch_url.is_none() && !self.kiosk {
            self.session.record(&self.browser.tabs());
        }
    }

    /// Put the frame on the panel — unless neither the page nor the chrome
    /// changed, which on a GPU-less device is most of them. Reports whether
    /// anything was presented, which is what decides the pacing below.
    fn draw(&mut self, page_painted: bool) -> bool {
        if !page_painted && !self.ui.take_frame_dirty(&self.window) {
            return false;
        }
        let at = self.frame_timer.mark();
        let timing = self.ui.draw(&mut self.window, page_painted);
        self.frame_timer.chrome_done(at, timing);
        true
    }

    /// Hold the loop to a frame interval when nothing else paces it: the software
    /// renderer has no vsync to block on, and a pass that neither presented nor
    /// waited on the queue reached neither. Free-running measures 300-500 passes/s.
    fn pace_frame(&mut self, drew: bool, waited: bool) {
        let (interval, since) = if drew {
            (self.window.frame_interval(), self.last_present.elapsed())
        } else {
            (
                (!waited).then_some(SKIPPED_PASS_INTERVAL),
                self.last_pass.elapsed(),
            )
        };
        if let Some(interval) = interval {
            if since < interval {
                std::thread::sleep(interval - since);
            }
        }
        let now = Instant::now();
        if drew {
            self.last_present = now;
        }
        self.last_pass = now;
    }
}

/// How often [`FrameTimer`] logs its averages.
const FRAME_REPORT_INTERVAL: Duration = Duration::from_secs(1);

/// Rolling paint timing for `[debug] frame_timing`, split into the two halves
/// that cost differently on a GPU-less device: rasterizing the page (WebRender,
/// swgl in software mode) and drawing the chrome over it and presenting.
struct FrameTimer {
    enabled: bool,
    frames: u32,
    /// Loop passes that built the UI, which is more than `frames`: a pass whose
    /// picture came out identical is not drawn (see [`AppUi::take_frame_dirty`]).
    passes: u32,
    page: Duration,
    /// Building egui's shapes — the layout pass, before anything is rasterized.
    ui: Duration,
    chrome: Duration,
    /// The software backend's own split of `chrome`; `None` on GL, which leaves
    /// the work to the driver and has nothing to report.
    composite: Option<crate::platform::window::CompositeTiming>,
    since: Instant,
}

impl FrameTimer {
    fn new(enabled: bool) -> Self {
        Self {
            enabled,
            frames: 0,
            passes: 0,
            page: Duration::ZERO,
            ui: Duration::ZERO,
            chrome: Duration::ZERO,
            composite: None,
            since: Instant::now(),
        }
    }

    /// The start of a timed half, or `None` when timing is off — which is what
    /// keeps a disabled timer down to one branch per frame.
    #[inline]
    fn mark(&self) -> Option<Instant> {
        self.enabled.then(Instant::now)
    }

    #[inline]
    fn page_done(&mut self, at: Option<Instant>) {
        if let Some(at) = at {
            self.page += at.elapsed();
        }
    }

    #[inline]
    fn ui_done(&mut self, at: Option<Instant>) {
        if let Some(at) = at {
            self.ui += at.elapsed();
            self.passes += 1;
        }
    }

    #[inline]
    fn chrome_done(
        &mut self,
        at: Option<Instant>,
        composite: Option<crate::platform::window::CompositeTiming>,
    ) {
        let Some(at) = at else { return };
        self.chrome += at.elapsed();
        if let Some(split) = composite {
            self.composite
                .get_or_insert_with(Default::default)
                .add(split);
        }
        self.frames += 1;
    }

    /// Report the interval just ended. Driven once per loop pass rather than per
    /// frame, so a browser that has stopped drawing still reports the frames it
    /// drew — seeing that number reach zero is the whole point of it.
    fn tick(&mut self) {
        if !self.enabled || self.since.elapsed() < FRAME_REPORT_INTERVAL {
            return;
        }
        if self.frames == 0 {
            // Idle is the expected state and does not need a line a second
            // written to an SD card to say so.
            self.since = Instant::now();
            return;
        }
        let per = |total: Duration| total.as_secs_f32() * 1000.0 / self.frames as f32;
        // The UI pass runs whether or not the frame is drawn, so it averages over
        // the passes rather than the frames.
        let per_pass = |total: Duration| total.as_secs_f32() * 1000.0 / self.passes.max(1) as f32;
        let split = match self.composite {
            Some(c) => format!(
                " [page {:.1} tess {:.1} tex {:.1} raster {:.1} upload {:.1} present {:.1}]",
                per(c.page),
                per(c.tessellate),
                per(c.textures),
                per(c.chrome),
                per(c.upload),
                per(c.present)
            ),
            None => String::new(),
        };
        log::info!(
            "frame timing: page {:.1} ms, ui {:.1} ms, chrome+present {:.1} ms ({} frames, {} passes){}",
            per(self.page),
            per_pass(self.ui),
            per(self.chrome),
            self.frames,
            self.passes,
            split
        );
        *self = Self::new(self.enabled);
    }
}
