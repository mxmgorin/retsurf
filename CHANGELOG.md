# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.15.0] - 2026-12-29

### Added

- `shift+backspace` opens Quick Access, in Game Mode too; an existing `bindings.toml` gains it with Settings > Controls > Restore keyboard defaults, or bind it there
- Settings > Controls > Keyboard > Auto-show keyboard (`[osk] auto_show`)
- `PRIVACY.md`: the connections retsurf makes itself and the data it keeps on the device
- Settings > Interface > Link hints > Targets (`[link_hints] targets`): mark each element with a tint (default), an outline or nothing
- Settings > Interface > Link hints > Code colors (`[link_hints] colors`): codes in the accent (default) or in each element's own page colors
- Unloaded tabs: past Loaded tabs (Settings > System > Performance) the hidden tab used longest ago unloads and stays in the list; showing it loads the page again

### Changed

- Android: the system backup and the transfer to a new phone leave out retsurf's data
- The Game Mode hint and the Controls card name a key a keyboard without F keys has: `shift+backspace` for Quick Access, `shift+t` for Quick Tabs
- `[home] page` moved to `[browser] start_page` (Settings > Browser > Start page) and sets only what a new tab opens; Home always opens Home
- Bookmarks live on Home alone: the Bookmarks screen and its row in Quick Access's Hub section are gone
- Quick Tabs: New tab is a labelled row pinned under the tabs, as on the Tabs screen
- Quick Tabs and Tabs: New space sits beside New tab under the tabs, in place of + on the space bar
- Quick Tabs and Tabs show the space bar only with two spaces or more
- Quick Tabs: the address row is drawn as a text field, with no rule under it
- Quick Tabs and Tabs mark the tab on screen with a bar at its left in place of a check
- Home and Activity (the history and the downloads) moved to Quick Tabs: Home over the address, Activity left of the tab count under the tabs; Quick Access's Hub section is gone
- Back, Forward and Reload moved from Quick Access to Quick Tabs, on one line with Home over the address: Home and Reload at its ends, Back and Forward paired between them; Back and Forward dim with no page to go to; over a game Reload stays in Quick Access
- Link hints: the code is one tag on the target's top-left corner, typed letters fade in it, and hints that no longer match are hidden
- `[controls] hint_codes` moved to `[link_hints] codes` (Settings > Interface > Link hints > Codes)
- `[performance] max_tabs` is `loaded_tabs` (Settings > System > Performance > Loaded tabs): it limits the loaded tabs, not the open ones, and a page may always open a tab
- A tab opened in the background loads when first shown
- Restored tabs load when first shown
- Memory guard: the hidden tabs unload first and load again when shown; the tab on screen unloads only when no hidden tab holds a page
- Sand: buttons, switch tracks and on-screen keyboard keys are a shade darker
- DOS: buttons are black
- Quick Tabs, Quick Access, Tabs and Activity: the buttons under the lists show as buttons, evenly spaced, with no rule over them
- Button hints draw each button as an outline
- Quick Tabs, Quick Access, Tabs, Activity and Settings: the button hints keep to one line, with B at its left end and A at its right, and a hint with no room is left out; no rule runs over the hints
- Section bars, the space bar and Home's filters sit on one plate, the shown one on a lighter tile, with no rule under them
- Home: no rule over the button hints
- With button hints on, L1 and R1 show at the ends of section bars, the space bar and Home's filters, in place of the section, space and filter hints
- Tabs, Activity and Settings: the close button is drawn as a button, with no outline
- Dialogs, the intro and the update and unloaded-tab cards: the buttons share the card's width, Cancel and Back on the left, and name their pad buttons as outlines; page dialogs name them too and are as wide as the other cards
- Button hints, the shoulders at section bars and the pad buttons on dialogs show only on a device with a pad: a controller, or a handheld's own buttons
- Group heads in Settings, Activity and the Game Mode lists share one look: small capitals in the `heading` color, dim by default
- Settings > Search engines and Game Mode's input maps: New engine and New map are buttons pinned under the list, as New tab is on the Tabs screen
- Engine on Servo `main` as of 2026-12-28

### Removed

- Theme colors `spent` and `spent_ink`: typed hint letters fade instead
- Theme color `control_line`: the close button has no outline

### Fixed

- Android Back went to the game in Game Mode, so a phone keyboard without F keys had no way to Quick Access; Back opens it now
- The toolbar's Quick Tabs or Quick Access button with the other drawer open: with auto-hide on, the drawer opened under the toolbar and stayed there; with it off, the first click only closed the open drawer
- Link hint frames of links partly scrolled under the toolbar were drawn over the toolbar
- Link hints marked links hidden under a sticky header, a banner or a dialog, and picking one clicked what covered it
- Starting on a bookmark (`--open ID`, `--kiosk --open ID`, or a PATH a bookmark matches) crashed at startup
- Audio and video left unpaused at their end, so play did not start them again
- Video freezing on devices too slow to decode it in real time
- A video without sound seeked after its end could end again at once, before the replay
- A dimmed row or button under the cursor was hard to read, and on the retro theme looked the same as an active one
- Canvas `clearRect` under a transform cleared the wrong place
- Canvas `drawImage` with a source rectangle reaching past the image drew it shifted
- Canvas `fillRect`, `strokeRect` and `drawImage` drew nothing while a shadow was set; the shape is drawn now, still without its shadow

## [0.14.0] - 2026-12-22

### Added

- Spaces: up to nine numbered sets of tabs. Quick Tabs shows one space at a time, L1 / R1 or Left / Right stepping them; + past the last opens a tab in a new space; the session keeps them
- Quick Tabs: Y holds a tab to move it, Up / Down within its space, L1 / R1 or Left / Right to another space or a new one; B puts it back
- Quick Tabs: the address row shows the address of the space shown; A there switches to that space's tab to type
- `space_next` / `space_prev` (Select + R2 / L2, `alt+]` / `alt+[`) switch the space; `tab_next` / `tab_prev` stay within it
- Tabs: a screen of its own, out of the Hub, opened from Quick Access's Hub section and the tab count in Quick Tabs: the open tabs a space at a time, L1 / R1 stepping them; + past the last opens a tab in a new space
- Settings > Interface > Spaces (`[interface] space_style`): each space as its number in a circle or as a dot
- Log file on desktop: `retsurf.log` in the data directory, with the run before in `retsurf.prev.log`; Settings > System > Diagnostics > Logs opens their folder
- Settings > System > Diagnostics > Log level (`[debug] log_level`)
- `RETSURF_LOG_FILE=-` writes no log file
- Handheld packages keep the run before's log as `log.prev.txt` next to `log.txt`
- Images a page marks `loading="lazy"` load when scrolled into view

### Changed

- Panics go to the log; `retsurf-panic.log` and `RETSURF_PANIC_FILE` are gone
- Settings > System > Diagnostics: Memory overlay and Memory to log are one Memory use row (`[debug] memory_use`); `memory_overlay` and `memory_log` are ignored
- Quick Tabs lists the tabs in the order they were opened and opens on the shown one
- Closing the shown tab shows the tab shown before it, not its neighbour
- At the tab limit the tab used longest ago closes, not the first opened
- Quick Tabs and the Tabs screen: New tab is a + button pinned under the tabs, labelled on the Tabs screen
- Quick Tabs: beside +, the tab count opens the Tabs screen; Left / Right move between the two
- Quick Access: Settings and Quit are buttons under every section, as + is in Quick Tabs; Left / Right move between the two
- Quick Access sections: Page is Tab, View is Page, More is Hub, Bookmark is Tile
- Quick Access: the Game section shows only in Game Mode; Enter and Exit game mode sit in the Tab section, JS preset in the Page section over a page
- The Hub's lists and the tab grid wrap: Up from the top reaches the bottom row
- The Hub's sections are History and Downloads
- The Hub's sections wrap: past the last section the first one shows
- Settings: sections and rows wrap, as in the Hub and Quick Access
- Bookmarks are a screen of their own, out of the Hub, opened from Quick Access's Hub section: its sections are the filters, Y opens a bookmark's options, X removes it
- Home: X removes the focused bookmark and Y opens its options, as in Bookmarks; Quick Access's Sort row steps the sort
- Tags in a bookmark's Quick Access rows lists every tag, a switch each and New tag to type more, in place of one comma-separated line; X removes a tag from every bookmark, Y renames it on every bookmark, B goes back
- Names typed on the on-screen keyboard, a bookmark's, a tag's, an input map's, a layer's or a search engine's, go into a field in their row, with a caret and the old name selected
- History and Downloads: Clear all and Clear finished sit centred under the list
- Page theme, Font size, User agent, Ad blocker and JS preset apply on a reload: a changed row wears ↻ in Quick Access and Settings, and closing either asks to reload, Later leaving them for the page's next load
- Section bars: the shown section's icon is filled and lit, the others muted; icons are larger
- Bookmarks filters have icons, a tag a #; short of room, a tag keeps its name
- Home: the filters sit on the same bar as on the Bookmarks screen
- What cannot be undone asks in a popup, A pressing the lit button, Left / Right moving it and B cancelling: Clear all, Clear finished, Quit, Reset site settings, Reload over a game, removing a bookmark with tags or settings, Clear browsing data and Restore all defaults
- New tagline: "Web browser for handhelds and beyond", in Settings > About, the package descriptions and the cover
- Toolbar: Back and Forward are dimmed when there is no page to go to
- Memory guard: memory pressure trips it only while the system is swapping, not whenever swap is in use
- Memory guard: the tab stays open with a card in place of its page, saying why it went and what helps, with Try again, Memory settings and Close tab; Reload loads the page again; restarting keeps the card
- Memory guard: the log names the free RAM and swap when it trips
- Engine on Servo `main` as of 2026-12-22

### Removed

- The toolbar's tab count button; the count sits beside + in Quick Tabs

### Fixed

- Scrolling with a touchscreen on desktop selected page text
- `close_tab` closes the highlighted tab in Quick Tabs and on the Tabs screen
- Quick Tabs: `new_tab` opens a tab in the space shown; `tab_next` / `tab_prev` and `space_next` / `space_prev` switch with it open
- Gamepad shortcuts no longer act behind the confirmation popup, the intro and the update notice
- Tab no longer leaves the keyboard stuck on a button until Esc
- Home: Tab / Shift+Tab step the filters from the search field too
- Putting the keyboard away while renaming a bookmark leaves its name as it was, and its Hide key calls off a map's name as B does
- Reset site settings could save the site's values as the global settings
- Game Mode's scaling and controls stayed on after the memory guard closed the game's tab

## [0.13.0] - 2026-12-12

### Added

- Retro theme: a text-mode interface with a VGA font, pixel icons, page icons in the scheme's shades and box-line frames
- Pad cursor shapes for theme files: a ring or an arrow (`cursor`, [Themes](docs/THEMES.md))
- Color schemes (Settings > Interface > Color scheme): each theme has its own; Modern has Night, Dusk, OLED, Sand and Woodgrain; Retro has Surf, Amber, DOS, Shell (black, for OLED screens) and DMG
- Your own themes and color schemes: `themes/<id>.toml` in the data directory, adding to a built-in or starting from one ([Themes](docs/THEMES.md))
- `--check-theme FILE` prints the problems in a theme file
- Max tabs: Auto, the default, holds 1 to 12 tabs by the device's memory and has no limit on desktop and Android
- Settings > Interface > Look: Corners, Selection, Cursor and Drawer opacity over the theme's own (`[interface] corners`, `selection`, `cursor`, `drawer_opacity`)
- Intro at a start: the pad's layout and its A button, the theme, color scheme, interface scale and page theme, and the main controls; each card shows once, and deleting `intro` in the data directory shows them all again

### Changed

- New keyboard defaults: `f` link hints, `h` / `j` / `k` / `l` scroll, `[` / `]` back and forward, `r` reload, `o` address bar, `t` new tab, `ctrl+x` close tab, `shift` + arrows or `h` / `j` / `k` / `l` and `shift+enter` move the cursor and click, with Ctrl and F-key doubles ([Controls](docs/CONTROLS.md)); an existing `bindings.toml` keeps its keys and gains `h` / `j` / `k` / `l`, the cursor keys and `shift+enter` until Settings > Controls > Restore keyboard defaults
- Quick Access, Quick Tabs, the Hub, Settings and Home: the scroll and cursor keys move the selection, as the arrows do
- F keys fire in text fields; `ctrl+x`, `ctrl+c`, `ctrl+v`, `ctrl+a`, `ctrl+z` and `ctrl+y` stay with the field
- In Game Mode a key without Ctrl or Alt goes to the game even when bound to Quick Access or Quit
- New brand colors: a gold-to-rust sun over a teal sea, in the app icon, Night, OLED, Sand and Surf
- Dusk is lilac
- Sand: the surfer on Home's banner is a cream handheld instead of a black one; theme files color it with `brand.mascot`, `mascot_line`, `mascot_screen` and `mascot_face` ([Themes](docs/THEMES.md))
- Night is the default color scheme
- Pad cursor: a white ring with a dark edge and a shadow; while scrolling the page at the screen's edge it keeps showing, with an arrowhead inside
- Pad cursor: over a link the ring grows and the arrow turns into a hand, a press shrinks or dims it and shows it again, and it fades out instead of vanishing
- Quick Tabs and Quick Access: no sun and waves at the bottom
- Settings > Interface > Look: theme, color scheme and the other Look rows apply at once, with Settings still open
- Quick Access: Theme reads Page theme
- Quick Access and Settings: JS engine reads JS preset
- `[interface] page_icons` is `off`, `theme`, `color` or `mono` (Settings > Interface > Page icons); `true` and `false` reset to `theme`
- Max tabs moved to Settings > System > Performance (`[performance] max_tabs`); `[browser] max_tabs` is ignored
- `[interface] theme` is `modern` or `retro`; Dusk, Night, OLED and Sand are Modern's `color_scheme` and DMG is Retro's; a theme set to one of those resets to Modern in Night
- Engine on Servo `main` as of 2026-12-12
- IndexedDB data (some game saves) starts empty; the old copy in `servo/clientstorage/` can be deleted
- HTTP disk cache starts empty; `cache/http-cache.sqlite3` can be deleted

### Fixed

- Toolbar icons were gray in DMG instead of its green
- The address bar lost what was being typed when the page navigated
- WebGL games that draw an OffscreenCanvas into a texture stopped with an error
- WebGL 2 pages crashed uploading images as packed 10-bit or small-float textures

## [0.12.0] - 2026-12-03

### Added

- [Glossary](docs/GLOSSARY.md) of the screens, controls and modes
- WebGL 2 pages can draw into floating-point textures (`EXT_color_buffer_float`)
- Hub Bookmarks filter by kind or tag, as on Home: Y steps through the filters, a click picks one
- Clean links: tracking parameters such as `fbclid`, `gclid` and YouTube's `si` come off page addresses before they load (`[privacy] clean_links`, Settings > Content > Privacy)

### Changed

- The start page is Home and the full-screen tabs, bookmarks, history and downloads are the Hub, in the app and the docs
- `[controls]` keys renamed, old values reset to defaults: `osk_nav_threshold` is `nav_threshold`, `osk_nav_initial_delay_ms` is `nav_initial_delay_ms`, `osk_nav_repeat_ms` is `nav_repeat_ms`, `hint_badges` is `hint_codes` (Settings > Controls > Hint codes)
- Bookmark `launch = "browser"` is `launch = "site"`; files with the old value still open as a site
- The `hints` action is `link_hints`; a binding to the old name is skipped and the action gets its defaults
- The `menu` action is `quick_tabs`; a binding to the old name is skipped and the action gets its defaults
- Settings > Controls: Stick threshold, Repeat delay and Repeat rate are in their own Navigation group
- Settings: the Gaming tab is Game Mode, after Controls, with Picture and Compatibility groups and a line on how to turn the mode on
- Menu is Quick Tabs: it lists the open tabs and does not open in Game Mode
- Quick Tabs opens from a sidebar icon, in the toolbar and on Home's search bar
- Hub: the Tabs icon is a stack of browser windows
- Quick Tabs and Quick Access show a scroll bar when their rows run past the screen
- Quit retsurf is Quit
- Quick Tabs: the address row shows the page's address and site icon and stands in for its tab, which X closes; the tabs listed are the others
- Quick Tabs: a cross on each tab row closes it with a click or a tap
- The UI grows less on larger screens and no longer with a window's width: 1280x720 gets the 640x480 size, 1920x1080 one and a half times it
- Auto-hide toolbar slides in and out (at once with `software_render`); at the top it moves the page down instead of covering it
- Hub rows are two lines: the title over the address, visit time or download status, beside a larger site icon
- Hub section bar and Quick Access show download progress the way the toolbar does; the tab count shows only in the toolbar
- Quick Access: rows in sections on a bar at the top, Menu's former places among them; Launch as is not shown over a game
- One bookmark icon in the Hub and Quick Access, filled for a bookmarked page; Quick Access shows it in place of Saved
- New tab is a plus in the Hub and Quick Tabs
- Hub: New tab, Clear all and Clear finished are one-line rows that stay above the scrolling list; the tab grid has no New tab card
- Quick Access on a Home tile: no Open row
- Quick Access: a tap on the left or right side of the selected value row, such as Font size, steps it down or up
- Engine on Servo `main` as of 2026-12-02
- ResizeObserver always on, `[experimental] resize_observer` removed
- Faster promise chains and async functions, canvas text and PNG decoding
- Faster page scripts and layout on Android
- Faster `%` on fractional numbers in page scripts on Linux and handhelds

### Fixed

- A pad or link-hint click into a page field types there instead of the address bar, and opens the keyboard
- Keys typed into the address bar also reached the page on Android, and on desktop with the mouse over the page
- Restored tabs that crashed the browser crashed it again on every launch; the next launch opens Home with a notice instead
- A crashed page froze its tab, and a reload from the crash page brought the page back without scripts; the crash page now shows at once and a reload restores the page
- Interface text came out stretched and cut off at the bottom with `software_render` at some `[interface] scale` values (Miyoo Mini)
- Arrow keys bound to another action, such as the cursor, did nothing in the Hub, page dialogs, the update notice, link hints and the on-screen keyboard
- Keys bound to `nav_up` / `nav_down` / `nav_left` / `nav_right` did nothing on Home
- A user agent change did not reach a site while its page was still in the cache
- retsurf did not start when a connected gamepad could not be opened

## [0.11.0] - 2026-11-18

### Added

- Start page filter tabs (sites, apps, games, tags) on L1 / R1 and a sort on Y: manual, recent or name
- Start page layouts (`[home.bookmarks] layout`): a grid or a list with each bookmark's site and tags; three sizes (`size`); both in Quick Access
- Start page search field pinned at the bottom (default), at the top or off (`[home] search`)
- Start page without the toolbar (`[home] toolbar`, off by default): Menu and Quick Access at the ends of its search bar, a footer of button hints
- X or right-click on a start page tile opens Quick Access on the bookmark: open, launch as, reader view, rename, tags, move, remove
- Bookmarks that open as an app (no toolbar) or a game (Game Mode, with its own `[game_mode]` settings); Quick Access gets Close while one runs and switches the open page between site, app and game
- Reader view per site: a bookmark's articles open in it, set from Quick Access on the site
- Reload, Zoom and Font size rows in Quick Access on a page
- Page font size (`[browser] page_font_size`, Settings > Browser), also per site; sites that fix their own text sizes keep them
- Stick and D-pad roles on a page (`[controls] left_stick` / `right_stick` / `dpad`): cursor, scroll or none
- Cursor and scroll actions (`cursor_up` ... `scroll_right`) for any button or key, moving while held; unbound by default
- Bookmark row in Game Mode's Quick Access
- `retsurf --open ID` opens a bookmark as it asks
- Button hints under the menus, settings and start page can be turned off (`[interface] button_hints`)
- Start page brand `icon`: the sun over the waves, no wordmark (`[home] brand`)
- Site settings: a bookmark keeps its own user agent, page theme, zoom, ad blocker, data saving, experimental and Game Mode settings, applied while its site is shown and changed from Quick Access
- JS engine presets (auto, fast, lean, safe and your own `[js_presets]`) for the JIT and JS heap, global or per site; Quick Access over a game reopens it to apply one
- Android: flick scrolling, pinch zoom, and touch for sites and web games
- Interface themes (`[interface] theme`): Dusk (the default), Night, OLED, Sand and DMG
- `retsurf --kiosk PATH` (or `--open ID`) runs a game alone: Game Mode with no browser menus, notices, update check, new windows, downloads or other sites
- Start + Select quits, in Game Mode too
- Tab grid (`[interface] tab_layout = "grid"`, Settings > Interface): the lists show the open tabs as cards with a picture of each page under its title and close button
- Search engine choice (`[browser] search_engine`) from a list of ten that can be added to, renamed, edited and deleted (Settings > Browser > Search engines, `[[browser.search_engines]]`); the search icon in the address bar picks one, and the empty address and search fields name it
- Kindle (jailbroken): `retsurf-kindle.zip`, started from KUAL or KOReader, with touch input and swap tuning (`[performance] swap_tuning`) on
- Miyoo Mini: WebGL for pages and games
- WebGL switch (`[performance] webgl`, Settings > System) and the texture units WebGL pages see (`[performance] webgl_texture_units`)
- `gamepad` input map: the whole pad as itself; holding L3 turns the right stick into the cursor
- Input map layers can remap a stick (`[layer.<name>.stick.left]` / `.right`)
- Map editor edits layers: New layer, Held by, Rename, Delete; a row can send Layer
- Map editor: A on a row lists what it can send, grouped; keys picked on the on-screen keyboard; Ctrl, Alt and Shift for a key; stick speed from x0.25 to x2
- Game Mode shader resolution (`[game_mode.view] shader_resolution`): auto, native, 480, 360 or 240 rows; also in Quick Access
- Game Mode texture limit and filter (`[game_mode.view] texture_limit` / `texture_filter`, Settings > Gaming): games too big for the GPU memory still load
- Game Mode cursor switch (`[game_mode.view] cursor`, Settings > Gaming and Quick Access) for games that draw their own
- Game patches (`[game_mode] patches`, on by default): built-in fixes for known games, such as saves in Humble's asm.js ports
- Cursor curve (`[controls] cursor_curve`, Settings > Controls): small stick pushes move the cursor slowly, a full push at the cursor speed
- On-screen keyboard opens by itself when a text field is focused or tapped by touch or pad (`[osk] auto_show`)
- Memory guard also trips when the system stalls while swapping (`[performance] memory_guard_pressure`, Settings > System)

### Changed

- Quick Menu is now Menu
- On ~1 GB boards the `auto` JS preset keeps Ion and wasm Ion on: pages run JS faster, and asm.js and wasm games load without `fast`
- `[performance] worker_pool_max` also caps canvas threads, and boards up to 1 GB start fewer of them
- Software rendering frame cap (`[performance] max_fps`) defaults to 60 fps, 30 on the Miyoo Mini; an existing config keeps its value
- `[controls] dpad` replaces `cursor_mode`, which is no longer read
- `[browser] search_engine` replaces `search_page`, which is no longer read
- `bindings.toml` no longer reads `game_mode` as `quick_access`; a binding to it is dropped
- Interface font: IBM Plex Sans
- Update notice shows the release summary and download size, installs from the notice with its progress and offers Quit to apply
- Quick Access: actions on top and rows in the same place with or without a site's bookmark, the page or bookmark named at the top with its site icon, a footer of button hints (in Menu too)
- Quick Access marks a site's own settings with a dot; X sets one back to the global value, and Reset site settings counts them
- Quick Access on a page: the Page theme row reads Theme
- Menu: the latest tabs with their site icons (X closes one), New tab, Search or address, download progress and the time; no Home row on the start page
- Tabs on the start page are named Start page in the tab lists
- Settings names what the buttons do in a footer, as the other menus do
- Bookmarks in the lists show their tags and whether they open as an app or a game
- Downloads show the kind of each file, a progress bar and the day; a failed one can be tried again
- History is grouped by day with the time of each visit and names pages by their title; the start page is no longer recorded
- The lists (Tabs, Bookmarks, History, Downloads): a footer naming what the buttons do on the selected row, the tab count and download progress on their tabs, New tab and Clear rows like Menu's; the pointer moves the highlight. Tabs opens on the shown tab and marks it with a check
- The start page banner and wordmark are smaller
- Bookmarks and the speed dial are one list: the start page shows the bookmarks as tiles, one file per bookmark in `bookmarks/`; `dial.toml` and `bookmarks.toml` are no longer read
- Removing a bookmark that has tags or settings takes a second press
- `[home]` holds the start page's settings: `page` (was `[browser] home_page`), `brand` (was `[interface] home_style`, `compact` is now `none`), `search`, and `[home.bookmarks] filter` / `sort` / `layout` / `size`
- License: GPL-3.0-or-later with the additional terms in `NOTICE`; the name and logo under `TRADEMARKS.md`
- Every release package carries `LICENSE` and `NOTICE`
- Release files carry build provenance attestations, checked with `gh attestation verify`
- Toolbar downloads button: a progress ring, a count badge for more than one download, a check or a cross for a moment when they end
- A toast when a download finishes or fails
- Android: finished downloads land in the system Downloads folder
- About tab: the app icon and author, the data folder, links to the website, a bug report with the version filled in, Discussions and Ko-fi; License and credits opens `retsurf:about`, which shows the license, the credits and the component versions offline
- History and download times in the device's time zone instead of UTC
- A page a site sends instead of the file, such as a sign-in, opens in the tab instead of being saved as the file
- Android: a finished download opens with the app the system picks for its type
- Engine on Servo `main` as of 2026-11-17
- Handheld packages carry one binary, `retsurf.aarch64`, for every board in place of `retsurf.a35`, `retsurf.a53` and `retsurf.a55`; pages run faster on all of them. The three old binaries can be deleted from the port folder
- A handheld install updated from inside an earlier version does not start: unpack the new package over it, as for a first install
- Built-in input maps follow Steam Input's templates: `keys` sends Z / X / C / Space on A / B / X / Y; `wasd` puts 1-4 on the D-pad, the wheel on the bumpers and Shift on L3; `mouse` right-clicks on X and sends Esc on B; in all three L2 / R2 click right / left, Start is Enter and Select is Esc
- Map list and editor: + New map and + New binding in place of + Add
- Toasts are pills with an icon; button hints show buttons and keys as key caps
- Smaller wheel on-screen keyboard
- Caret in page text fields does not blink
- Android: status and navigation bars stay hidden while the toolbar shows too
- Faster canvas text measuring, canvas pixel reads and writes, and image decoding

### Removed

- The `scroll` action (cursor / scroll toggle); a binding to it is dropped
- Speed-dial editor and the start page's settings tile

### Fixed

- Y on the start page in Tabs bookmarked it, and could remove the bookmark a tab runs
- Enter in the start page's search field, and the arrow key toward the bookmarks out of it
- Searches containing `+`, `&` or `#` reach the search engine whole
- Sites stay logged in after retsurf is closed from Android's recent apps or killed
- Android: Ctrl+C, Ctrl+V and other editing shortcuts from hardware-keyboard input methods such as Pastiera
- Thin white line along the right edge of pages on some high-DPI screens
- Android: keyboard input and paste in fields of sites built with web components, such as Reddit's login
- Tap or click in fields of sites built with web components, such as Reddit's login, places the caret
- Pop-up menus that showed open on pages, such as the ... menus in GitHub's feed (`[experimental] adopted_stylesheets`)
- Quit hanging after sites that use a shared worker, such as GitHub while signed in; on Android the next launch stayed black
- Page icons drawn black instead of in the text color, such as GitHub's in the dark and forced-dark page themes
- Pale text on a white page in the dark page theme, on sites without a dark theme of their own or with one that sets no background
- White flash while a page loads in the dark and forced-dark page themes
- Android: Shift, Ctrl and Alt combos on keyboards whose modifier keys an accessibility service intercepts, such as the Titan 2 with TitanPad
- Shortcuts for Quick Access, Menu, tabs and the page firing while Settings is open
- Links to files typed in the address bar or opened from bookmarks and history showing as a page instead of downloading
- Opening a finished download whose name has `#`, `?` or `%`
- Downloads hanging when the server stops sending, and slow servers failing them as stalled
- Unfinished `.part` files left in the download folder after quitting
- Downloads failing on FAT and exFAT SD cards for names with `:`, `?`, `*` and the like
- Download names cut at a `;` or garbled when the server sends them quoted or in Latin-1
- Save buttons that build the file in the page and click a link outside it, such as FileSaver.js
- Android: the on-screen keyboard covering the page and the field being typed in
- No loading indicator on the start page, in apps and while the toolbar is hidden
- Downloads from sites you are signed in to saving the sign-in page instead of the file
- Android: the screen turning with the phone while auto-rotate is off
- Videos staying blank on some sites, such as portmaster.games
- Some MP4 videos never starting, mostly on fast connections
- Looping videos stopping on their last frame
- Possible crashes and broken pages on handhelds and Android from garbage collection modes the engine does not support
- Miyoo Mini: retsurf failing to start after several launches, until a reboot
- Shift and Caps Lock not capitalizing text typed on a physical keyboard in page fields
- Android: non-Latin text from the system keyboard, such as Cyrillic, not reaching page fields
- Android: Back over a text field not closing the keyboard, which came straight back
- Cookies of signed-in sites written to the log
- On-screen keyboard keys tapped or clicked while typing an address going to the page instead of the address bar
- On-screen keyboard grid running off narrow and portrait screens
- Game Mode: games ignoring punctuation keys from an input map or the on-screen keyboard
- Game Mode: a quick tap of a button that opens Quick Access when held not reaching the game
- Game scaling set before a game loads leaving some games drawn at the wrong size
- Crash on WebGL pages that create and drop many vertex arrays
- WebGL 2 errors on mipmaps of non-power-of-two textures, on unbinding a sampler and on drawing with shaders that use `gl_VertexID`
- Canvas `putImageData` blending translucent pixels instead of replacing them, and drawing stray edges at an offset
- Canvas colors shifting when a page reads pixels and writes them back
- Sites downloading their images and scripts again after a restart with the HTTP disk cache on (`[performance] http_disk_cache_mb`)
- Page zoom changed in Settings applies to the shown page at once

## [0.10.0] - 2026-10-08

### Added

- Game scaling in Game Mode: fit, integer or stretch (`[game_mode.view] scaling`)
- Game Mode shaders: RetroArch single-pass GLSL, ten built in, user files in `shaders/` (`[game_mode.view] shader`)
- Quick Access panel on `start`: Game Mode, bookmark, user agent, ad blocker, reader view, page theme, settings
- Wheel on-screen keyboard (`[osk] style = "wheel"`)
- Pad layout labels and face-button swap (`[controls] pad_layout`, `swap_face_buttons`)
- Edge scrolling: the cursor at a window edge scrolls the page (`[controls] edge_scroll`)
- Page icons in tabs, bookmarks, history and the speed dial (`[interface] page_icons`)
- Start page styles (`[interface] home_style`)
- `retsurf [--game-mode] [PATH]` opens a local game folder or HTML file
- Update notice at startup
- Toast notices, e.g. when a tab is closed at `max_tabs`
- `hold:x` focuses the address bar; reload button in the address field
- Android: share logs from Settings > System
- Splash screen, branded cursor, Junk Surfer on the offline page
- Memory guard: closes the heaviest tab when the system runs out of memory (`[performance] memory_guard`)
- spruceOS, CrossMix-OS, NextUI and NX Redux packages

### Changed

- Config sections renamed, old values reset to defaults: `[input]` is `[controls]`; `scale`, `toolbar_*`, `cursor_linger_ms` moved to `[interface]`, `max_fps` to `[performance]`
- Settings regrouped into Interface, Controls, Gaming and System tabs, with switches
- The Game Mode menu replaced by Quick Access and Settings > Gaming
- Default pad gestures: `start` Quick Access, `select` Quick Menu, `hold:x` address bar, `scroll` unbound; Settings pressed again closes it
- Default keyboard shortcuts moved onto Ctrl
- Taller toolbar
- Swap tuning moved from the launcher into the app (`[performance] swap_tuning`), milder
- CSS Grid always on, `[experimental] grid` removed
- Engine on Servo `main` as of 2026-10-08, with WebGL 2 fixes for Unity and Emscripten games

### Fixed

- "Too many open audio devices" on pages with many sounds
- WebGL on PowerVR (TrimUI Smart Pro)
- A panic in canvas `measureText` with no fonts on the system
- Android: connections through the system proxy
- Pages listening for `gamepadconnected` late never saw the pad; phantom pads after reader view
- Emscripten games stalling on IDBIndex cursors and WebAssembly streaming
- Android: page taps, WebGL after resume, system keyboard under the OSK
- On-screen keyboard: page lift, trigger zoom, pointer clicks
- Cursor and toasts stayed on screen after expiring
- `Ctrl+=`/`Ctrl+-` zoom the page
- Update download progress not redrawn
- Fonts on firmware with fontconfig but no config (spruceOS)
- In-app update on CrossMix-OS installed the generic binary

## [0.9.0] - 2026-09-23

### Added

- **Game Mode: a web game gets the pad and the keyboard, and the browser keeps
  out of the way.** The chrome hides, the keys it would have consumed reach the
  page, and what each button, stick direction and key sends is an *input map*.
  Four ship built in — `keys` (arrows and Z/X, the convention PICO-8 exports and
  js13k entries share), `wasd`, `mouse` (the stick points, A presses) and `pad`
  (the whole pad raw, for a game that reads the Gamepad API itself) — and an
  `input_maps/<id>.toml` in the data dir adds one or replaces a built-in of that
  name. A map sends keys, the mouse buttons at the cursor, a cursor or scroll
  step per frame, a button of the page's own pad, or nothing at all; a held
  button opens a layer that rebinds the rest while it is down. A bound source is
  withheld from the page's raw input, so a button mapped to a key never arrives
  as both.

- **The Game Mode menu is all of that without a keyboard or a file manager**,
  which is the only way to have it on a handheld. `hold:start` on the pad or
  `Ctrl+Alt+G` opens it in or out of the mode, and it leads with Enable or
  Disable, so one gesture is the way in and the way out. The Input map row lists
  every map, marked with the one in use; a map's own screen uses, renames,
  duplicates, deletes or resets it. The editor under that is a row per source the
  map binds — press the button or key you mean, or push the stick, and the list
  of what it can send opens straight away. The on-screen keyboard is a row too,
  for a game that wants text, and its Fn page carries the keys no character grid
  has: Escape, F1-F12, the navigation cluster and the bare modifiers.

- **WebGL in every GPU build, the handhelds included.** The per-core
  aarch64 binaries used to leave the engine's WebGL out altogether: surfman
  opened a second `EGLDisplay` and asked it for a desktop-GL config, which no
  Mali blob offers, so shipping WebGL there would have meant shipping one that
  could never get a connection. The composite path wraps SDL's own EGL display
  and context instead — an `EGLImageKHR` cannot cross displays anyway — and our
  surfman fork asks for a GLES config, so `webgl` is on everywhere but the
  EGL-less `software` build. WebGL 2 is near-complete in the engine: three.js,
  PixiJS, Phaser and published PlayCanvas titles all run.

- **Android gets WebGL too, and loses the system bars.** Its composite path is
  surfman's `hardware_buffer` backend (an `AHardwareBuffer` behind
  `EGL_NATIVE_BUFFER_ANDROID`) over SDL's display, since the free-unix shape does
  not typecheck there — the build carried the `webgl` feature with no path behind
  it, so a page was told there was no context at all. The status and navigation
  bars now hide with the chrome, in Game Mode and while a page holds fullscreen.

- **A page can read the pad** — `navigator.getGamepads()`, `mapping="standard"`,
  17 buttons and 4 axes. The API is polled, so a button drives its binding and
  reaches the page in the same press. Every pad is announced again when a
  document finishes loading: a `gamepadconnected` only reaches the document open
  when it was sent, and on a handheld the pad is plugged in long before the page.

- **A page can rumble the pad**, behind `[input] haptics` (Settings, "Gamepad
  rumble"). The strong magnitude drives the low-frequency motor and a duration is
  capped at 5 s, as Chrome does. With the toggle off the effect list a page sees
  is empty, so `playEffect` rejects cleanly rather than waiting on a motor that
  will never answer.

- **The chrome hides while a page holds the Fullscreen API**, which is what a
  game that fullscreens its canvas expects.

- **IndexedDB and `navigator.storage`** (`[experimental] indexeddb` and
  `storage_manager`, on in every preset). The engine ships the pref off and it
  gates the whole WebIDL surface, so `window.indexedDB` was *absent* rather than
  failing and an app that stores anything died at startup. The backend is real —
  SQLite under `servo/clientstorage/`, surviving a restart — with one gap stated
  in the docs: Clear browsing data has no category to name it by, so a site's
  databases outlive a clear.

- **A nightly channel in the updater** (`[update] channel = "nightly"`): the
  rolling `nightly` pre-release, rebuilt from main once a day and carrying every
  platform's binaries. Its tag holds no version, so that channel compares the
  commit the build records instead. A push now only runs the checks.

- **The PortMaster port carries a fontconfig of its own** — `libfontconfig.so.1`
  with expat and uuid, and a `fonts.conf` naming the fonts it brings — reached by
  the launcher only on a firmware that ships none, which is also a firmware with
  no `/etc/fonts` for fontconfig to read.

### Changed

- **The gamepad layout was reworked, and Game Mode took a gesture with it.** Zoom
  moved off the L1/R1 holds onto the trigger taps (`l2` / `r2`, and `l2+r2` in
  either order resets), which frees `hold:l1` for home and `hold:r1` for reload;
  tabs went onto chords — `select+l1` / `select+r1` step them, `start+l1` closes
  one and `start+r1` opens one, through a new `close_tab` action. `hold:start`
  opens the Game Mode menu, Settings keeps `hold:select` to itself, and `r3`,
  `hold:b`, `select+y` and `select+start` are free. A `bindings.toml` written
  before this release keeps every gesture it spells; the new actions still arrive
  bound, since an action with nothing on a device gets its defaults back at
  startup. The game keeps the button the gesture sits on: a hold and a chord are
  undecided until release, so a short press is handed over then — only a gesture
  that is a bare tap costs the game its button.

- **The Game Mode map editor binds keyboard keys too, by listening for them.**
  Its last row, *Add button or key...*, captures whatever is pressed and opens
  that source's list, so a key is bound exactly the way a pad button is — the
  `[keyboard]` table was a file-only affair before, unreachable on a device with
  no file manager. The screen follows: rows are the sources the map binds (the
  two sticks aside, which are always rows), **X** unbinds the focused one, and
  every row is named for the path the file holds it under — `pad.a`, `key.w`,
  `stick.left.up` — so the three `up`s a map can hold cannot be read for one
  another, in the map file as much as on screen: its key table is `[key]` now,
  and TOML reads `pad.a = "Space"` as the `[pad]` table's `a`. What a row cannot
  hold — a hold, a chord, a modified key, and the button a tapped `game_mode`
  gesture opens the menu with — is refused on the row that asked.

- **A stick in the Game Mode map editor opens what it sends straight from its
  row**, the way every other source does. It used to open a screen of its own
  whose first row was the question the row itself could have asked; the four
  directions a stick read as directions has are now rows under it in the one
  list, named as the file names them.

- **The engine moved up to Servo `main` as of 2026-09-22** (244 upstream
  commits), pinned by the tag `retsurf-main-0.9.0-3`. The bump cost one
  dependency line: Servo took `content-security-policy` to 0.9, and two copies of
  its `Destination` do not interoperate, so the crate we read that enum from moved
  with it.

- **Servo took surfman to 0.14, and our fork of it moved with them.** The fork is
  still needed: the `eglChooseConfig` call that asks for a desktop-GL config, and
  so finds none on a Mali blob, is unchanged there. 0.14 drops the multi-device
  wrapper for adopting an existing context, so the WebGL composite path builds
  that context through the backend device and nests the result itself.

- The engine's patch set is down from eight to five. Three landed upstream: the
  optional surfman connection together with its painter-removal half
  (servo/servo#47803) and the malloc-heap GC thresholds by pref (#47999), whose
  upstream spelling of the pref is `js_mem_gc_malloc_threshold_base_mb`. The
  rooted-handles patch lost its promise half without landing — upstream now holds
  `document.fonts.ready` as a `TracedPromise`, which the GC traces rather than
  roots, so only the event listeners are still ours to release. `patches/` mirrors
  what is left.

- **A screen holds its state only while it is up.** The settings draft, the
  on-screen keyboard's grid, the input-map library and the capture a rebinding
  screen listens with are built when the screen opens and dropped when it closes,
  rather than sitting in memory a 128 MB device needs for the page.

- Bumped rustls past RUSTSEC-2026-0285.

### Fixed

- **Link hints could stay invisible until the next button press.** The badges are
  on screen the frame the page's rects land on.

- **Hint badges no longer mark where the page used to be.** From a scroll until
  the fresh rects land they are neither drawn nor clickable, and every way of
  scrolling schedules that re-collect — a wheel or a touch drag did not.

- **A restored session shows the tab the toolbar names.** Servo builds a webview
  shown, and every shown webview on the shared rendering context is composited,
  in the order of a hash map — so reopening several tabs painted whichever of
  them came last over the one that was active, or blended the two where a page
  had yet to paint its background. A webview is hidden as it is built now, and
  only the tab switched to is shown; a link opened in a background tab could
  cover the page the same way.

- **Any Android page with sound killed the app within a frame or two.** SDL's
  AAudio backend publishes the device before the builder has returned a stream
  and then dereferences that stream on every event pump, and we open a device per
  `AudioContext` from the engine's media threads — so the two raced immediately,
  a SIGSEGV in `libaaudio`. SDL is patched from `android/patches/` at build time
  now; switching to its OpenSL backend was not an option, since that one keeps a
  single player in file-static globals and a second device would clobber the
  first.

- **A game that fullscreens a flex wrapper or its canvas no longer blanks the
  page.** The engine's fullscreen rule restyles the element to `position: fixed`,
  and rebuilding a block-level independent formatting context did not check
  whether the box had just gone out of flow: it was rebuilt in place as an
  in-flow one, its fragment disappeared, and where the lost box was
  viewport-sized everything painted after it stopped reaching the screen as well.
  Ours is patch `0005`, filed upstream as servo/servo#48081.

- **Wheel scrolling missed the page on the Linux builds.** `SDL_MouseWheelEvent`
  has carried the pointer only since SDL 2.26, and those builds link the system
  libsdl2 — 2.0.20 on the distribution the release is built against — so the hit
  test ran against uninitialized coordinates and every wheel event was dropped.
  The position comes from `SDL_GetMouseState` now, which has been there since
  2.0.0.

- **An animating page ran behind the panel.** The loop did not block while a page
  animated, so the pass that found no new frame slept a flat 16 ms and overshot
  the vblank it was aiming at. The wait blocks on an animating page too now — the
  engine rings the event-loop waker on every paint message, so the queue already
  knew — and a present is paced against the panel period read from SDL, which
  also caps the GL path under a driver that accepts the swap interval and ignores
  it. Measured here: 53 to 60 fps at the same CPU.

- **`screen.width`, `screen.height` and their siblings read 0**, and
  `devicePixelRatio` arrived after the page had parsed, so an engine that calls
  `setPixelRatio(devicePixelRatio)` once at startup kept the wrong number for the
  session. The screen is answered from SDL's display bounds, and the ratio is
  seeded from the window before the first tab opens.

- **Games on itch.io could die before drawing anything.** The engine implements
  none of `createScriptProcessor`, `createDynamicsCompressor`, `createDelay`,
  `createWaveShaper` and `createConvolver`, and a PICO-8 export throws on the
  first of them inside its init — the exception kills `callMain`, so the game
  never starts. A user script polyfills the script processor for real (a pump
  that fires `onaudioprocess` ahead of the clock and plays each filled buffer)
  and hands back a pass-through `GainNode` for the rest. It feature-detects, so
  an engine that grows the real nodes turns it into a no-op.

- **An action added in a later release was unreachable** to anyone whose
  `bindings.toml` predated it, because that file is written only when it is
  missing. Any action with nothing bound on a device gets its default gestures
  back at startup, one log line each; a gesture the file already spells is never
  taken back, so a layout you rebound stands.

- **The gamepad cursor pressed where it was drawn** — the press was sent in
  window pixels while the cursor was drawn in page ones, so at any zoom but 1 it
  landed somewhere else.

- **An update download that stalls fails** instead of waiting on a connection
  that has stopped sending.

- **Closing a tab with the X button trims the heap**, as closing it from the menu
  already did.

- **The page no longer shows through a panel for the frame it opens in.**

## [0.8.0] - 2026-09-08

### Added

- **Rendering without a GPU at all.** The new `software` cargo feature replaces
  both renderers with CPU ones: the page is rasterized by swgl (WebRender's own
  software backend) and the chrome is drawn by SDL's 2D renderer into an
  offscreen surface over it, so the composed frame reaches the panel as one
  texture copy and no GL driver is needed anywhere. `[display] software_render`
  (or `RETSURF_SOFTWARE=1`) forces it; a build that has the feature also falls
  back to it on its own when no GL context can be created, so a device with no
  driver lands there without being told to. Nothing paces this path — there is no
  vsync — so `[display] max_fps` (30 by default) caps the whole loop, Servo's
  callbacks included.

- **Allium and OnionOS packages for the Miyoo Mini Plus and Flip** (`allium/`,
  `onionos/`), the first device family with no GPU. `tools/armhf/` cross-builds
  the armv7 binary in a container and assembles both card layouts around it;
  `.github/workflows/build-linux-armhf.yml` is the same recipe in CI. Each
  launcher installs the device's default config once (never over the user's),
  writes the font config, sets the clock before TLS needs a valid `notBefore`,
  and adds a swapfile. The two differ in what the firmware brings: Onion's
  library paths, and MENU taken by the browser rather than by `pressMenu2Kill`,
  which would end it without letting it write its cookies and open tabs.
  `allium/README.md` and `onionos/README.md` document the device side,
  `docs/HANDHELD_PORT.md` the build. The compiler is Ubuntu's
  cross GCC 10 over the Miyoo toolchain's glibc-2.28 sysroot, with libstdc++
  linked statically — the engine's SpiderMonkey 153 requires GCC 10.1 where that
  toolchain's own is 8.3, and no C++ runtime exists that satisfies both it and a
  2.28 loader.

- **A `micro` memory profile for ~128 MB boards**: `embedded` with a quarter of
  the JS heap, no slack before a collection, and no page kept alive for back.
  Both Miyoo packages also ship the per-page image cap on, which is what keeps an
  image-heavy page from taking the device down.

- **The chrome sizes itself to the panel it runs on.** It is drawn against a
  640x480 design and zoomed to fit, so a toolbar keeps its size in thumbs rather
  than in pixels, and the page follows the same zoom as its device pixel ratio.
  `[display] scale` (0.6 to 1.6) is a factor over that fit, so one setting means
  the same thing on a handheld and on a desktop window; `RETSURF_SCALE` replaces
  the fit where the launcher knows better, which is what Android now sets to the
  display density.

- **`[display] dark_last_row`**, for panels that show the screen's last row again
  as the first one (muOS/A133) — a light page used to bleed a band above the
  toolbar.

- **The window reopens at the size it was left at** (`[display] width`/`height`
  are rewritten on exit). Desktop only: a handheld's window is its panel.

- **The Miyoo pad, read from the keys it sends.** That firmware's SDL2 offers no
  controller mapping and sends key presses instead; `RETSURF_KEYMAP=miyoo` feeds
  them to the pad machine, so they answer to the `[gamepad]` table and can be
  rebound like any button.

- Measurement that does not need the overlay on the screen it is measuring:
  `[debug] memory_log` writes the memory report to the log every ten seconds,
  `[debug] frame_timing` logs the per-frame paint cost averaged over a second and
  split by step, and `RETSURF_MEMORY_DETAIL` adds the largest whole report paths
  under the rolled-up groups.

### Changed

- **The engine sits on a fresh upstream**, Servo's `main` at `8ae6b28d707`, and the
  pin is a tag (`retsurf-main-0.8.0`) rather than a rev. The fork's branch is now
  named after the upstream commit it was cut from and a new one is made per sync, so
  no rev a release pinned can be rewritten out from under it — until now every rev
  was held by a single rebased branch. The bump cost one line of code: servo-media's
  `Player` grew `set_download_buffering_enabled`, which our SDL backend accepts and
  ignores, since it asks a gstreamer pipeline we do not have to buffer a download we
  make ourselves.

- **The aarch64 binaries require glibc 2.30 instead of 2.35**, which is what
  brings the port to ArkOS — the RK3326 and RK3566 handhelds it runs on were the
  reason `retsurf.a35` existed in the first place, and none of them could load
  it. No API was given up: every symbol above the new floor came from the build
  host rather than the code (33 of the 45 from glibc's libpthread/libdl merge in
  2.34), and the graph's own highest reference is `gettid@GLIBC_2.30`. CI now
  builds in an `ubuntu:20.04` container on its arm64 runner and
  `tools/arm64/Dockerfile` matches it, both with GCC 10 and libstdc++ linked
  statically, because the devices at the floor carry a GCC-9 C++ runtime — the
  binary now names no C++ runtime at all. `min_glibc` in `portmaster/port.json`
  states the floor rather than leaving PortMaster to find out on the device.

- **SpiderMonkey is compiled here now** (`MOZJS_FROM_SOURCE`). Unset, `mozjs_sys`
  links a prebuilt archive instead of building one, and that archive comes off
  Ubuntu 22.04: it carried most of the references above the floor, and its
  libstdc++ 11 is one a GCC 10 runtime cannot answer. It costs a SpiderMonkey
  build per binary — about twenty minutes on twelve cores.

- The engine's patch set moved. Two are new: WebRender is kept off the two
  paths swgl does not implement (a quad-drawn cache clear and dithering, either
  of which aborted the process), and a painter can be removed when it registered
  no surfman details. The second is not software-only — it is the optional-
  connection patch's missing half, and the same panic waits in every webgl-off
  handheld build. Two others left the set for Servo itself: the containing-block
  walk (servo/servo#47693) and the script-message unwrap (#47686) landed
  upstream, as did the pipeline-exit half of the display-list fix (#47651).
  `patches/` mirrors the set.

- **The chrome is rasterized only where it changed**, and reused as it stands
  while egui draws the same frame. On the software renderer its corners are
  square and egui's feathering is off, both of which cost more than they are
  worth when a CPU tessellates them (`RETSURF_ROUNDING=1`, `RETSURF_FEATHERING=1`
  put them back for a comparison).

- **The malloc heap the JS engine does not count is bounded on the small tiers.**
  Measured on the device, it climbed 2.4 MB a navigation to SpiderMonkey's 38 MB
  default — a third of a Miyoo's RAM — before anything collected it. `micro`
  collects at 6 MB, `embedded` at 12.

- The armhf binary is built for size, and the sizes that follow from that are in
  `tools/armhf/`. `RETSURF_ARM_LTO=thin` links it where RAM is short.

- **A tab the page opens replaces the open one when the cap is one.** Refusing it
  there left a link that did nothing at all.

- **A "Restore all defaults" row** (Settings > Advanced): every settings row, the
  speed-dial pins and the control bindings back to how they ship, on two presses
  like the clear-data row beside it. What you saved — bookmarks, history, tabs —
  is left to that row.

- Bumped `egui-sdl2` to 0.12, and back to a crates.io release from the rev pin
  the damage-rect work needed. egui stays 0.36. The release also lands the
  software renderer's 1:1 texture copies on whole pixels, which is reachable here
  whenever `[display] scale` is not a whole number: SDL resampled a copy it
  should not have, and glyphs lost a row.

### Fixed

- **A manual scroll can leave the highlighted row.** The menu and the settings
  asked egui to centre the highlighted row on every frame, and egui re-applies
  such a request, so a touch drag or a wheel was undone before it was seen. The
  row is centred on the frame the highlight moves and not after.

- **A driver that refuses a GL attribute no longer ends the run** — the window
  falls back to software rendering where the build has it.

- **The frame is drawn when a command changed it**, and the loop no longer
  free-runs when nothing did. The swap-interval result is kept rather than
  assumed, so a driver that ignores the vsync request is paced by the frame cap
  instead of spinning.

- **The panel gets whole frames.** The `mmiyoo` driver misplaces a partial copy,
  so the changed rect is used for the rasterizer's work and not for the upload
  (`RETSURF_PARTIAL_PRESENT=1` sends partial frames on a driver that handles
  them).

- **Triggers wired to keyboard keys reach the on-screen keyboard's shift and
  enter**, which on a device whose pad *is* a keyboard is most of typing.

- The font config is written only when it would change, so a launch no longer
  rebuilds the fontconfig cache for nothing.

- **R2 no longer eats the last letter where the pad arrives as keys.** The Miyoo
  sends R2 as Backspace, and the raw key still reached egui, which deleted a
  character from the focused field before the trigger's Enter submitted it — a
  start-page search for `asd` fetched `as`. Keys that *are* the pad now stop
  before egui, both edges.

- **Reordering the speed dial moves the ⚙ Settings tile too.** The editor used to
  hide it from the pins and always draw it last, so it sat somewhere else on the
  start page and no reorder could shift it. Both screens now show one order, and
  X removes the tile (the trailing "Pin settings" slot puts it back).

## [0.7.0] - 2026-08-31

### Added

- **Swap tuning for memory-starved handhelds.** The PortMaster launcher can add
  a zram device and set the swap sysctls before starting the browser, which is
  what keeps a small board from being killed by an image-heavy page. It stays
  off unless a `swap-tuning.on` file sits next to the script: the change is
  system-wide and outlives the port, and every CFW has its own idea about swap.
  Where the firmware ships zram as a module and never loads it (ROCKNIX) the
  launcher loads it; where there is no swap to tune at all the sysctls are left
  alone rather than written for nothing.

- **`RETSURF_SERVO_PREFS` reaches engine prefs the config does not expose.**
  Comma-separated `name=value` pairs, applied at startup, so a measurement that
  used to need a rebuild — `expose_servointernals_globally=true` for
  `navigator.servo`, say — is now an environment variable. Names are checked
  against Servo's own list first, since its setter panics on an unknown one.

### Changed

- The engine moved up to Servo `main` as of 2026-08-31 (109 upstream commits).
  The patch set retsurf carries on top grew from two to six: alongside the
  optional surfman connection and the containing-block walk, the fork now drops
  a gone pipeline's display list from the WebRender scene, drops a script
  message whose event loop is gone, drops a dying document's rooted callbacks
  and promises, and lets the malloc heap's GC thresholds be set by pref. The
  first three are leaks a long browsing session used to accumulate; `patches/`
  mirrors all six as plain files.

- **The allocator hands memory back.** glibc keeps a closed page's memory
  reserved for reuse rather than returning it, which on a handheld is hundreds
  of MB the browser is not using and the device cannot spare. Navigating now
  schedules a `malloc_trim` five seconds later — long enough for the replaced
  document to have gone away — and the mmap/trim thresholds and arena cap are
  set at startup on every tier but the desktop one (Servo runs 27 threads, and
  glibc would give each its own arena to fragment). `RETSURF_HEAP_TUNE=0|1`
  overrides the tier, which is how the two are compared in one sitting.

- **The default `search_page` is DuckDuckGo's no-JS endpoint**
  (`lite.duckduckgo.com/lite/`), which ships the results in the HTML instead of
  building them with a script — a quarter of the page weight and no wait for JS
  on a slow board. Existing `config.toml` files keep their current value.

- **Fresh speed-dial defaults:** mobile Wikipedia, Retro Handhelds, r/SBCGaming
  on old reddit, the retsurf repository, servo.org and the settings tile. The
  search tile is gone — the start page has a search field, and it goes through
  `search_page` anyway. Only a first run seeds these; an existing `dial.toml` is
  untouched.

- **Closing the last tab opens the home page** instead of doing nothing. The
  closed page's document and history go with it, so the memory does too.

- **The adblock engine parses network rules only.** The hook it drives is a
  request filter, so EasyList's cosmetic half was resident for nothing. The
  cache is named `adblock-net.dat` and the older `adblock.dat` is deleted on
  startup, so an engine built before this is rebuilt rather than loaded.

- **The `tight` tier keeps one document in the back-forward cache**, not three.
  Three was priced on synthetic pages: measured on a 960 MB A55 handheld, two
  navigated-away Wikipedia articles held 54.1 and 53.7 MB of layout tree each
  while GitHub was open, and the kernel OOM-killed the process.

- **Panics append to the panic file** rather than overwriting it, with a
  timestamp per entry — a device that crashes twice in a session should say so,
  and the first crash is usually the one that explains it.

- A new icon, across the desktop, Android and PortMaster packaging.

- The Android JNI library is its own crate (`android/lib`), so the desktop
  builds no longer carry a cdylib target they never load.

- Bumped `egui-sdl2` to 0.11, which brings egui 0.36. `egui-phosphor` comes from
  a fork by rev until upstream releases for 0.36.

- Bumped `rubato` to 5 (audioadapter 5).

- Contributor tooling: `tools/arm64/` cross-builds the aarch64 handheld binaries
  and the PortMaster package in a container, and `tools/memory-gate.sh` scripts
  the memory check.

### Fixed

- **An iframe could spend the page's image budget.** The per-page cap
  (`[data_saving] max_images_per_page`) counted every document's images against
  one budget, so an ad frame could exhaust it and the page it sat in would stop
  loading pictures. Each document now has its own, and gets it back when it goes
  away.

- **The text caret no longer blinks.** It woke the idle loop twice a second and
  had the chrome redrawn to toggle a one-pixel line, which on a handheld is
  battery spent on nothing. It stays solid.

## [0.6.0] - 2026-08-24

### Added

- **Clear browsing data.** A row under **Settings > Advanced > Data** wipes
  history, cookies, localStorage, the HTTP cache, the saved tab session and the
  finished downloads in one go, then closes the open tabs back to the home page
  — no restart, and nothing to delete by hand on the SD card. It takes two
  presses: the first arms the row, the second clears. Bookmarks, speed-dial
  pins, settings and key bindings are left alone.

- **A ceiling on open tabs.** Every tab is a live Servo webview that cannot be
  suspended, so a handful of heavy pages was enough to exhaust a small board.
  Opening past **Settings > Browser > Max tabs** (`[browser] max_tabs`, 8 by
  default, 0 for unlimited) now closes the oldest tab that isn't in view — a cap
  of 1 turns every new tab into a replacement. A tab a *page* opens is refused
  at the cap rather than granted an eviction, so `window.open` can't push out
  what you were reading; a session saved under a looser cap restores its most
  recent tabs, the one that was in view included.

- **The open tabs come back after a restart.** Their URLs and which one was
  shown are kept in `session.toml`, rewritten as the tabs change and at exit, so
  quitting is no longer a way to lose a page you were halfway through — worth
  more on a handheld, where retyping a URL costs a gamepad and an on-screen
  keyboard. Restored tabs are URLs only: scroll position and form contents are
  not saved, and a tab that never finished its first load has nothing to
  restore. Off switch: **Settings > Browser > Restore tabs**
  (`[browser] restore_tabs`); turning it off starts on the home page again and
  deletes the stored session.

- **`<video>` elements play.** Progressive H.264-in-MP4 files decode in software
  (OpenH264) and render through WebRender, synced to the audio track (or a
  wallclock for muted video-only files): playback, seeking, `videoWidth`/
  `videoHeight`, the last frame held at the end. B-frame streams reorder
  correctly; a machine that cannot decode in real time drops video to a
  slideshow while audio stays smooth. No MSE means streaming sites stay dead —
  this is for direct files and embeds. Off switch: **Settings > Content > Video**
  (`[video] enabled`); off returns video files to audio-only. OpenH264 is the
  project's one C dependency, compiled from source.

- **`<audio>` elements play.** A servo-media `Player` backed by symphonia demuxes
  the file as it downloads and plays it through SDL2, so podcast players, audio
  previews and `new Audio(url)` sound effects work: progressive mp3, wav, flac,
  ogg-vorbis and aac/m4a files, with seeking (over HTTP `Range` when the server
  supports it), `currentTime`/`duration`, volume and mute, the `loop` attribute,
  and `canPlayType()` answering honestly (no Opus, no streaming/MSE). Buffered
  input is capped at 16 MB — long files stream through the cap instead of living
  in memory whole. A `<video>` element stays pictureless, but its audio track
  plays. Backgrounding a tab now also pauses its `<audio>` the way it already
  suspended WebAudio. The **Settings > Content > Audio** master switch (renamed
  "Audio output") covers it: off restores the old no-audio fallback behavior.

### Changed

- The engine moved up to Servo `main` as of 2026-08-24 (110 upstream commits).
  Pages get `TextEvent`, autofocus inside `<dialog>`, the `insertLineBreak` and
  `indent` editing commands, `@font-face` descriptors readable from the CSSOM,
  italic synthesized from a variable font's `ital`/`slnt` axis, sticky
  positioning measured against its scroll container's overflow, and SpiderMonkey
  140.14. Upstream also split WebCrypto out into a cargo feature; retsurf keeps
  it compiled in, since it gates the whole of `window.crypto` rather than just
  `crypto.subtle`.

### Fixed

- **Enter no longer activates a settings or menu row twice.** Tab, which switches
  section, also moved egui's own keyboard focus onto a row, so the next Enter
  reached both the overlay and that row — a number stepped by two, and an arm-then-
  confirm row like History's "Clear all" wiped on a single press. The overlays now
  drop egui's focus; they route every key through their own selection.

## [0.5.1] - 2026-08-17

Supersedes 0.5.0, which was pulled over the image-cap bug below; everything it
carried is listed here.

### Added

- **HTTP disk cache**, off by default: **Settings > Advanced > Performance**
  ("HTTP disk cache (MB)", or `[performance] http_disk_cache_mb`) gives Servo's
  new on-disk HTTP cache a budget in MB. It is a spill store rather than a
  second cache level: an entry the in-memory cache evicts lands in
  `cache/http-cache.sqlite3`, and a hit moves it back into memory and off disk —
  so it widens the cache and keeps what spilled across a restart, without
  becoming an archive of everything visited. Every spill is an SD-card write,
  hence opt-in; on the `embedded` and `tight` profiles, which switch the memory
  cache off entirely, turning it on also revives a 16-entry memory cache, since
  otherwise nothing would ever reach the disk.

### Changed

- The per-page image limit (`[data_saving] max_images_per_page`) is off by
  default. Measured over ordinary pages, it cost under 3% of resident memory
  while dropping a third to a half of their pictures: wikipedia and the Steam
  store carry 75 and 84 distinct images, so a cap of 48 blocked 37 and 36 of
  them for 3 MB and 22 MB. It stays available for weak boards and for the
  thumbnail grids it was written for (PortMaster's game list).
- The engine moved up to Servo `main` as of 2026-08-17 (93 upstream commits).
  Pages get `<meta name="color-scheme">` and a Stylo that honours the
  `color-scheme` property, `text-transform: full-width | full-size-kana |
  math-auto`, `<link>` source sets, a synchronous `about:blank`, and a pile of
  layout, script and WebCrypto fixes. Upstream also grew an on-disk HTTP cache;
  retsurf does not turn it on yet.
- WebGL is no longer compiled into the handheld build. Servo made its WebGL
  thread and script API a cargo feature, so the build that can't obtain a
  surfman connection anyway (`--no-default-features`, the handheld and PortMaster
  builds) now leaves both out instead of carrying dead code. Desktop and Android
  builds are unchanged.
- Every chrome icon is now a [Phosphor](https://phosphoricons.com/) glyph (bold
  weight, filled for the "on" half of a pair) instead of whatever icon-ish
  character egui's bundled fonts happened to carry: one optical weight across the
  toolbar, menu, settings and prompts. The hand-painted home button is gone, and
  new icons no longer have to be cmap-checked against three fonts first.
- Input moved onto the [inputbind](https://github.com/mxmgorin/inputbind) crate:
  the gesture machine, `bindings.toml`, gesture capture and the rebinding screen
  now live there instead of in retsurf.
  - The D-pad, L2/R2 and the stick clicks are bindable gestures (`up`, `l2`,
    `l3`, ...) on top of what they already do — the D-pad still drives the aim
    vector, L2/R2 still act as the on-screen keyboard's Shift/Enter. Nothing is
    bound to them by default.
  - **Chords are now ordered**: `select+start` means "hold Select, then press
    Start". The stock layout binds both orders of its two chords, so squeezing
    either way still works, but a hand-written `l1+r1` no longer fires as
    `r1+l1`. Only the leading button's tap is deferred, so the other keeps its
    press edge.
  - The Controls screen is a line per action, opened to show and edit what is
    bound to it, instead of one long flat list. It refuses an edit that would
    leave the gamepad unable to confirm, cancel, or reach settings, and refuses
    a hold or chord on a button whose tap has to fire on the press edge — both
    with a reason, rather than dropping the binding silently at load.
  - Key names come from SDL itself, so any key it can name is bindable
    (`ctrl+f5`, `pagedown`), and a bare modifier can be bound on its own.
  - An empty `[gamepad]` or `[keyboard]` table in a hand-edited `bindings.toml`
    now means "nothing bound" rather than silently falling back to the defaults.
    A missing file still gets the defaults written to it.

- Bookmark and history rows lead with the site name, with the rest of the URL dim
  behind it, instead of the raw `https://...` — the part that distinguishes two
  rows is now the part you read first, and it is the tail that truncates.
- A page that is loading paints an accent line along the toolbar's page-facing
  edge. Static, not a spinner: it costs no repaints of its own.
- The start page's wordmark is a fifth larger. Its wave, tracking and the height
  the page reserves for it all derive from the type size now, so the mark scales
  as one piece.
- The start page hangs off its search field rather than centering everything at
  once: the field keeps the same place on screen (just under a third of the way
  down) and the tiles flow below it. Pinning or unpinning a site used to add a
  grid row and shove the mark and the field with it.
- The start page's field and speed dial are one width now. Columns were counted
  off the field, so the grid landed up to 92px narrower and their edges never
  matched; the field takes the grid's width instead.
- A long speed dial scrolls. Past three rows the tiles used to slide under the
  control hints and then off the page entirely, with no way to reach them: the
  grid now lives in a scroll area that stops above the hints, and moving the
  selection into a hidden tile scrolls it into view.
- A field on the *page* is scrolled clear of the keyboard when it opens, since
  the page is the only one that can move it.
- A modal page prompt recenters above the keyboard while it is up: the dialog
  draws over the keys, so it used to cover the top key row.
- The keyboard has a **Clr** key that empties the field (page fields included),
  instead of holding Backspace down a URL's length.
- Focusing the address bar selects the whole URL, so typing replaces it instead
  of appending to it.
- Clearing history or the finished downloads takes two presses now: the row arms
  first and says so. Neither can be undone.

- A URL row that doesn't fit is now cut in its middle rather than at its end, so
  the part that tells two pages of one site apart survives.
- Speed-dial pins can be reordered: **L1/R1** (Tab / Shift+Tab or Ctrl+arrows on a
  keyboard) move the focused tile in the editor and the selection follows it. The
  order was whatever order things were pinned in.

### Fixed

- A page showed no pictures at all once the image limit was set (the default at
  the time), most visibly on Steam and Reddit. The limit counted image *loads*,
  and Servo fetches once per `<img>` element even when the URL repeats, so a
  page's spacer gifs spent the whole allowance before any real picture was
  reached — on the Steam store one 1x1 `trans.gif` took 30 of 48 slots. It now
  counts distinct images, and a repeat of one already allowed is free.
- The loading edge drew over the menu, settings and every other overlay: a teal
  line struck through their top row while a tab loaded. It painted into a
  `Foreground` layer of its own, above everything; it now goes in the toolbar's
  own layer, so whatever covers the bar covers the line too.
- The address bar was unusable on the start page: its search field claimed egui
  focus back every frame, so a click there did nothing. Typing also blanked the
  start page, because "the tab's URL" and "the address bar's text" were one
  string — they are separate now (which also stops a half-typed address from
  being bookmarked or sent as a Referer).
- Ctrl shortcuts were dead while any text field held focus — egui reports every
  key consumed then, so ctrl+m / ctrl+r / ctrl+, never reached the bindings.
- A bookmark or history row for an address labelled it "0" (`127.0.0.1` has no
  registrable domain to shorten to).
- A tab could stay "loading" forever — reload greyed out for good — on any page
  whose scripts insert a `<body>` after the load: Servo reports that as
  `LoadStatus::HeadParsed`, with no `Complete` to follow (wikipedia does it). The
  flag now follows the document's ready state only, and loads we start ourselves
  arm it directly, since Servo announces `Started` only for page-initiated ones.
- A download that failed before its file existed came back from
  `downloads.toml` nameless; its row now falls back to the URL's name.
- Downloads' "Clear finished" was a bar button, reachable only with a mouse. It
  is now the list's top row, like History's "Clear all".
- Link-hint badges covered the first characters of the element they label; they
  now sit just above it.
- Every toolbar button sat two pixels above the address bar's center, so the
  reader icon inside the field broke the icon row. egui resolves `Align::Center`
  against the row height known so far, and the field — the tallest item — is
  added last, leaving everything before it top-aligned. The row now declares its
  height up front.
- Text in every single-line field (address bar, start page, pin editor, prompts)
  hugged the top of its box rather than its center: egui's TextEdit defaults to
  the top, and these boxes are sized by the icon slot or the frame's margins, not
  by the line.
- The start page and pin editor drew their placeholder in the default text size
  while typing switched to the field's own, so the line grew on the first
  keystroke. Both now take one font.
- A page click held while the bindings were saved, or while binding capture
  opened, could leave the mouse button stuck down on the page: the press was
  sent and its release never was. The gesture machine now closes what it owes.
- Editing a gamepad tunable in settings (dead zone, trigger threshold, hold
  time) no longer discards a gesture in progress — the machines are retuned in
  place rather than rebuilt.

## [0.4.0] - 2026-08-09

### Added

- Page theme (`[browser] page_theme`, also on the settings Browser tab): `dark`
  tells pages to prefer a dark color scheme, so sites that ship one serve it;
  `forced-dark` inverts every page for sites that don't. `light` stays the
  default. Changing it reloads the open tabs.
- Web Audio output: retsurf now registers its own servo-media backend and plays the
  audio graph through SDL2, so oscillators, gain, filters, panners, analysers and
  JS-filled `AudioBuffer`s make sound. Toggle in settings or `[audio] enabled`.
  `<audio>`/`<video>` elements are still unsupported.
- `decodeAudioData()` decodes mp3, wav, flac, ogg/vorbis and aac/m4a, resampling to
  the context's rate. Sound effects and music that pages load as a file and play
  through Web Audio now work; the promise used to never settle. `[audio]
  max_decode_seconds` (default 300) rejects clips too long to fit in memory.

### Fixed

- Links with the `download` attribute now download: plain http(s) links fetch in
  the background under the attribute's name (Servo ignores the attribute and
  navigated instead), and `data:` links (canvas "save as PNG" exports) are saved.
- The download capture now runs as a Servo user script in every document before
  the page's own code, so files built by scripts that run at page load — or by
  clicks before the page finished loading, or inside same-origin iframes — are
  caught; it used to be injected only after the full page load.
- Downloads honor the name the server picks (`Content-Disposition`, or the file a
  mirror redirect lands on) instead of always naming the file after the link URL.
- A download whose connection goes silent now fails with "stalled" after 60 s
  instead of staying active forever, and cancelling one that is stuck no longer
  leaves it in the list as active. Connecting to a dead server times out promptly.
- Downloads send the browser's User-Agent and the linking page as Referer, so
  hosts that reject unknown clients or hotlinking serve the file.
- Turning audio off no longer leaves `decodeAudioData()` hanging: the decoder is
  registered even with no output, so the promise resolves and pages stay silent
  instead of waiting forever.
- A sink with nowhere to send audio (audio off, or a `MediaStreamAudioDestinationNode`)
  no longer keeps Servo's audio render thread busy rendering blocks that are thrown
  away.
- Download buttons that build the file in JavaScript (a `fetch` plus a blob URL,
  as on gettestfiles.com) now save it. Servo has no `download` attribute support,
  so the click used to navigate to the blob and land on a blank error page; the
  file is captured from the page instead and appears in the downloads list.

### Changed

- The engine is now built from unreleased Servo (`main`, past the 0.5 release)
  rather than the published 0.4 crates, picking up its layout, font-shaping and
  HTTP-cache fixes along with several crash fixes — plus, since 0.5, fetch
  `Request` navigation flags, HTTP/2 upload fixes and further layout and GC
  hazard fixes. Unreleased upstream is not curated, so expect rough edges; the
  released line is kept as a fallback.
- Bumped `base64` to 0.23 (the version Servo itself uses) and `egui-sdl2` to 0.8,
  which brings egui 0.35.

## [0.3.1] - 2026-07-28

### Fixed

- Freeze on pages that use `IntersectionObserver` together with
  `display: contents`, reddit among them: Servo's containing-block walk never
  advanced past a boxless ancestor and spun forever in the script thread.
  Patched in `vendor/servo-layout` (see `docs/SERVO_PATCH.md`).
- Crash on pages where a blocked subresource carries an `integrity` attribute
  (e.g. gbatemp.net, whose Cloudflare beacon script is ad-blocked): the blocked
  load now completes with an empty body instead of no body at all.
- Update channel switched in settings is now used by a "Check for updates" made
  in the same visit, instead of only after the overlay is closed.
- Android APK no longer reports a stale `0.1.0` / versionCode 1: both are derived
  from `Cargo.toml`.

## [0.3.0] - 2026-07-27

### Added

- Experimental web-feature toggles, configurable individually or through presets
  (Balanced by default), to enable or disable engine features.
- Per-page image limit (`[data_saving] max_images_per_page`, default 48) to avoid
  freezing on image-heavy pages (e.g. PortMaster).
- Update channel (release, beta, or CI) is now selectable directly in settings.
- Toolbar icon indicating when an update is available.

## [0.2.0] - 2026-07-22

### Added

- In-app self-update with selectable release, beta, and CI channels.
- Automatic update check at startup, with release notes shown in-app.
- Surf wave on the home-screen wordmark.
- Support section in the README.

### Changed

- Bumped `sha2` to 0.11 and `zip` to 8.

### Fixed

- Free disk space before macOS DMG packaging so the release build no longer runs out of space.

## [0.1.0] - 2026-07-18

Initial release. A Servo-based web browser built for handheld and gamepad-first
use (Knulli, muOS, ROCKNIX), with desktop and Android builds.

### Added

- Servo web engine (0.4), multiple tabs, and opening `target=_blank` /
  `window.open` links in new tabs.
- Per-tab real page zoom with a Firefox-style zoom ladder and configurable default.
- Configurable user agent (desktop, mobile, iOS keywords, or a custom string).
- Reader mode via a vendored readability.js with a dark small-screen layout.
- Ad blocker (adblock-rust) with a config toggle, plus a content filter.
- File downloads with a downloads menu section and configurable download directory.
- Native egui start page with speed dial and search, pinned speed-dial tiles,
  and a standalone speed-dial editor.
- Bookmarks, history, and settings overlays with gamepad, mouse, and keyboard
  navigation.
- Vimium-like link-hint navigation, including typed combo hints using a gamepad
  button alphabet, keyboard hint entry, and auto-scroll at the viewport edge.
- Gamepad-driven virtual cursor that can click toolbar UI, auto-hides when idle,
  and is clamped to the web view.
- On-screen keyboard with switchable en/ru layouts, symbols, shift hints, and
  gamepad button shortcuts.
- Rebindable gamepad buttons (with hold and chord gestures) and rebindable
  keyboard shortcuts over shared actions, editable in settings.
- Toolbar position (top or bottom) and auto-hide on scroll.
- Modal overlays for select pickers and JavaScript alert / confirm / prompt dialogs.
- Opt-in usage memory overlay and a `memory_profile` option for Servo engine tuning.
- Persistent site data (cookies, localStorage) across restarts, an organized
  data directory, and a `RETSURF_DATA_DIR` override.
- Brand icon and wordmark (rs monogram with surf wave) and window icon.
- Builds for Linux, Linux ARM, Windows, macOS (DMG), and Android, with
  PortMaster packaging.

### Performance

- LTO, single codegen unit, and target-cpu tuning; Servo thread counts sized to
  available cores.
- Deferred history writes (dirty flag with flush on close, throttle, and shutdown).
- Color-only FBO with in-place readback flip and NEAREST composite.

[0.15.0]: https://github.com/mxmgorin/retsurf/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/mxmgorin/retsurf/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/mxmgorin/retsurf/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/mxmgorin/retsurf/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/mxmgorin/retsurf/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/mxmgorin/retsurf/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/mxmgorin/retsurf/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/mxmgorin/retsurf/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/mxmgorin/retsurf/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/mxmgorin/retsurf/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/mxmgorin/retsurf/compare/v0.4.0...v0.5.1
[0.4.0]: https://github.com/mxmgorin/retsurf/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/mxmgorin/retsurf/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/mxmgorin/retsurf/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/mxmgorin/retsurf/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/mxmgorin/retsurf/releases/tag/v0.1.0
