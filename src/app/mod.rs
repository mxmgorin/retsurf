//! The application core: construction, the main loop, and command execution.
//! The command vocabulary is defined in [`command`]; the contextual-input
//! routing (gamepad / keyboard intents against the current UI state) lives in
//! [`router`]; the loop's other phases live in sibling modules, one per concern.

#[cfg(not(target_os = "android"))]
pub mod cli;
pub mod command;
mod diagnostics;
mod downloads;
mod execute;
mod frame_pacer;
mod frame_timer;
mod game_mode;
mod keyboard;
mod memory_guard;
mod router;
mod site_overrides;
mod stores;

use crate::app::command::{
    AppCommand, DrawerAction, GameInputMapsAction, GameMapEditAction, HomeAction, HubAction,
    InputCommand, IntroAction, PromptAction, SettingsAction, UpdateNoticeAction,
};

use crate::browser::{AppBrowser, LocalSite};
use crate::data::session::Session;
use crate::event::handler::AppEventHandler;
use crate::event::user::UserEventSender;
use crate::platform::clipboard::Clipboard;
use crate::platform::heap;
use crate::ui::AppUi;
use crate::{config::AppConfig, platform::window::AppWindow};
use diagnostics::Diagnostics;
use frame_pacer::FramePacer;
use sdl2::Sdl;
use std::time::Instant;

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
    /// Analog motion carried between passes.
    sticks: router::Sticks,
    /// The keyboards a text field raises.
    keyboard: keyboard::Keyboard,
    /// The page a site last sent in a download's place, and when it opened.
    last_download_page: Option<(String, Instant)>,
    /// The page settings in force when Later answered a reload to apply them.
    reload_declined: Option<crate::browser::PageValues>,
    /// The config changed by a press and not yet written: the flush writes
    /// it, so a run of presses costs one write.
    config_dirty: bool,
    /// Problems with the theme's files at startup, not yet shown.
    theme_problems: Vec<String>,
    /// The bookmark whose overrides the config holds.
    site: site_overrides::SiteOverrides,
    /// What the per-frame site sync last looked at.
    site_seen: Option<execute::SiteSeen>,
    /// Whether Game Mode's browser-wide effects are in force: the active tab's
    /// mode as of the last sync.
    game_applied: bool,
    /// The tabs to reopen at startup (`[browser] restore_tabs`).
    session: Session,
    /// Last time the deferred stores (history, tab session) were written. The
    /// flush only fires on frames the loop is already awake for, so it never
    /// wakes an idle loop.
    last_flush: Instant,
    /// Hands the allocator's free memory back once a closed or replaced
    /// document has gone away.
    heap_trim: heap::TrimTimer,
    /// Closes the heaviest tab when memory runs out (`[performance] memory_guard`).
    memory_guard: memory_guard::Guard,
    /// The `[debug]` instruments; inert unless one is on.
    diag: Diagnostics,
    /// Holds `performance` while a page loads (`[performance] cpu_boost_on_load`).
    cpu_boost: crate::platform::cpufreq::LoadBoost,
    /// Paces passes the backend's frame cap does not.
    pacer: FramePacer,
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
        let mut ui = AppUi::new(&window, &config);
        ui.set_search_engines(&config.browser);
        ui.set_shader(&config.game_mode.view.shader);
        ui.set_shader_resolution(config.game_mode.view.shader_resolution);
        ui.set_game_cursor(config.game_mode.view.cursor);
        ui.set_kiosk(kiosk);
        log::info!("init: app constructed");

        // Read before `config` moves into the struct below.
        let diag = Diagnostics::new(&config.debug);
        let cpu_boost =
            crate::platform::cpufreq::LoadBoost::new(config.performance.cpu_boost_on_load);
        let memory_guard = memory_guard::Guard::start(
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
            sticks: router::Sticks::new(),
            keyboard: keyboard::Keyboard::new(),
            last_download_page: None,
            reload_declined: None,
            config_dirty: false,
            theme_problems,
            site: site_overrides::SiteOverrides::default(),
            site_seen: None,
            game_applied: false,
            session: Session::load(),
            last_flush: Instant::now(),
            heap_trim: heap::TrimTimer::default(),
            memory_guard,
            diag,
            cpu_boost,
            pacer: FramePacer::new(),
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
        let mut commands = Vec::with_capacity(4);
        self.start(game_mode, open, &mut commands);
        while self.running {
            self.pass(&mut commands);
        }
        self.finish()
    }

    /// Open the first tabs and whatever the launch asked for over them.
    fn start(&mut self, game_mode: bool, open: Option<String>, commands: &mut Vec<AppCommand>) {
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
        // Before the first load, which reads the user agent and the engine prefs.
        let site = match bookmark {
            Some(at) => Some(self.ui.hub.bookmarks.all()[at].id.clone()),
            None => first
                .as_deref()
                .and_then(|url| self.ui.hub.bookmarks.for_url(url))
                .map(|b| b.id.clone()),
        };
        self.switch_site(site, false, commands);
        self.open_first_tabs(first.as_deref());
        let theme_problems = std::mem::take(&mut self.theme_problems);
        self.ui
            .report_theme(&self.config.interface.theme, &theme_problems);
        if let Some(at) = bookmark {
            self.start_bookmark(at, commands);
        }
        // Before the page loads: a game sizes its canvas once.
        if game_mode && !self.browser.in_game_mode() {
            self.enter_game_mode(commands);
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
    }

    /// One pass of the loop: take in what the engine and the workers sent,
    /// wait on input, build the UI, run the commands, and present.
    fn pass(&mut self, commands: &mut Vec<AppCommand>) {
        self.browser.pump_event_loop();

        // Android can resize the surface on rotation without an SDL
        // size-changed event, leaving egui laid out for the old orientation.
        #[cfg(target_os = "android")]
        self.ui.sync_window_size(&mut self.window);

        self.drain_page_events();

        // A closed document leaves its memory with the allocator rather than
        // the kernel; here that is 200 MB the device swaps around for nothing.
        self.heap_trim.poll();

        self.flush_due();
        self.poll_memory_guard();
        self.diag
            .poll_memory(&mut self.ui, &self.browser, &self.window);

        // Hold the CPU's fast governor across a load; the linger covers the
        // paint that follows, and needs a frame to fall on to be dropped.
        if self.cpu_boost.follow(self.browser.any_loading()) {
            self.ui.request_repaint();
        }

        // Set before `wait` handles input, so the UI's focus precedence and
        // the router both see `Focus::Home` this frame.
        let home_changed = self.sync_home();
        self.sync_site(commands);
        self.sync_game_mode(commands);
        if self.site_reader() && self.browser.reader_due() {
            self.browser.enter_reader_if_article();
        }

        let waited =
            self.event_handler
                .wait(&mut self.window, &mut self.ui, &mut self.browser, commands);

        // A key the map editor's picker took, before the UI is built:
        // the row has to show it on this frame, not the next.
        self.drain_map_pick(commands);

        self.drain_downloads();

        // Rumble a page asked for, played here because the main loop owns
        // the SDL controllers.
        for request in self.browser.take_haptic_requests() {
            self.event_handler.haptic(&self.browser, request);
        }

        let prompt_changed = self.drain_page_controls();
        let hints_changed = self.drain_hints();

        // Render the page: into our FBO on GL, into swgl's CPU buffer
        // otherwise. The window composites it under the chrome either way.
        let at = self.diag.frames.mark();
        let page_painted = self.browser.paint();
        self.diag.frames.page_done(at);

        let update_changed = self.ui.update.take_changed();
        let at = self.diag.frames.mark();
        self.ui
            .update(&mut self.window, &mut self.browser, commands);
        self.diag.frames.ui_done(at);

        self.sync_keyboards(commands);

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

        self.execute_commands(commands);

        let drew = self.draw(page_painted);
        self.diag.tick();
        self.pacer.pace(drew, waited, self.window.frame_interval());
    }

    /// Mirror whether the shown tab is on Home or a placeholder into the UI;
    /// returns whether either changed.
    fn sync_home(&mut self) -> bool {
        let changed = self.ui.set_home_active(self.browser.on_home_page());
        if changed {
            self.ui.set_home_pad(self.event_handler.has_pad());
        }
        let unloaded = self.ui.unloaded.sync(self.browser.unloaded());
        changed || unloaded
    }

    /// Take in what the pages reported since the last pass: visits, titles,
    /// icons and toasts.
    fn drain_page_events(&mut self) {
        // Record any pages the focused webview navigated to this frame. Sourced
        // from real navigations (not address-bar text), so typing doesn't log.
        for url in self.browser.take_visited() {
            self.ui.hub.record_history(&url);
            self.ui.hub.bookmarks.opened(&url);
            self.heap_trim.schedule();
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
    }

    /// Modal page controls (select pickers, JS dialogs): queue fresh ones for
    /// the prompt overlay and drop ones Servo retracted. Whether any changed.
    fn drain_page_controls(&mut self) -> bool {
        let controls = self.browser.take_embedder_controls();
        let dismissed = self.browser.take_dismissed_controls();
        let changed = !controls.is_empty() || !dismissed.is_empty();
        for control in controls {
            self.ui.prompt.push(control);
        }
        for id in dismissed {
            self.ui.prompt.dismiss(id);
        }
        changed
    }

    /// Hint mode: hand freshly collected clickable rects to the UI, and start
    /// a re-collect once a post-scroll refresh comes due. Whether either happened.
    fn drain_hints(&mut self) -> bool {
        let mut changed = false;
        if let Some(rects) = self.browser.take_hint_rects() {
            self.ui.hints_apply(rects);
            changed = true;
        }
        if self.ui.hints.take_refresh_due() {
            self.browser.collect_hints(self.config.link_hints.colors);
            changed = true;
        }
        changed
    }

    /// Run the queued commands to exhaustion.
    fn execute_commands(&mut self, commands: &mut Vec<AppCommand>) {
        // Drain in waves: routing a command (e.g. an OSK Enter) may queue more.
        while !commands.is_empty() {
            for command in std::mem::take(commands) {
                self.execute_command(&command, commands);
            }
        }
    }

    /// Write what the exit must not lose, tear down, and leave the process.
    fn finish(mut self) -> ! {
        self.diag.threads.report_run();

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
        std::process::exit(0)
    }

    fn shutdown(&mut self) {
        self.running = false;
    }

    /// Put the frame on the panel — unless neither the page nor the chrome
    /// changed, which on a GPU-less device is most of them. Reports whether
    /// anything was presented, which is what decides the pacing.
    fn draw(&mut self, page_painted: bool) -> bool {
        if !page_painted && !self.ui.take_frame_dirty(&self.window) {
            return false;
        }
        let at = self.diag.frames.mark();
        let timing = self.ui.draw(&mut self.window, page_painted);
        self.diag.frames.chrome_done(at, timing);
        true
    }
}
