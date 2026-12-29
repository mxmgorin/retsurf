# Configuration

Settings live in `config.toml` in the user data dir (e.g. `~/.local/share/mxmgorin/retsurf/`
on Linux), or wherever `RETSURF_CONFIG` points. A template with the defaults is written on
first run; missing keys take their defaults, so a partial file is valid. Most settings are
also in Settings in the app.

Controls and Game Mode input maps are in [Controls](CONTROLS.md), environment variables in
[Command line](CLI.md#environment-variables).

The data dir also holds history, bookmarks (`bookmarks/`), the saved session, site data
(`servo/`), caches (`cache/`, safe to delete) and the [logs](#logs).

- **Settings > System > Clear browsing data** wipes history, cookies, site storage, the cache,
  the saved session and finished downloads, and closes the tabs. Bookmarks, settings and
  bindings stay. IndexedDB is not cleared yet; delete `servo/client-storage-v1/` by hand.
- **Settings > System > Restore all defaults** resets settings and bindings, and leaves
  bookmarks, history and tabs alone.

Both take two presses. Rows marked `*` need a restart.

## `config.toml`

```toml
[browser]
search_engine = "DuckDuckGo Lite"   # the name of an engine below
# Empty = the default; "desktop", "mobile" (or "android") or "ios" pretend to be that
# browser. "mobile" gets phone layouts, which suit a small screen.
user_agent = ""
persist_site_data = true       # stay logged in across restarts
restore_tabs = true            # reopen last session's tabs
start_page = "retsurf:home"    # what a new tab opens: Home or any URL
page_zoom = 1.0                # default page zoom
# Text size in px (10-32). Sites that fix their own text sizes keep them. A page takes it
# when it loads.
page_font_size = 16
# "light", "dark" (sites with a dark theme use it) or "forced-dark" (every page inverted,
# photos kept; slower). Reloads the open tabs.
page_theme = "light"

# One table per search engine, in the order Settings lists them
[[browser.search_engines]]
name = "DuckDuckGo Lite"
url = "https://lite.duckduckgo.com/lite/?q=%s"   # %s = the query

[experimental]
# Web features Servo ships off. Settings' "Web features" row sets them as a
# preset: off, minimal, balanced (the default) or full. On 1 GB devices prefer minimal.
# Applies on the next page load.
columns = true                # CSS multi-column                 minimal
container_queries = true      # CSS @container                   minimal
fontface = true               # web fonts                        minimal
intersection_observer = true  # IntersectionObserver             minimal
indexeddb = true              # IndexedDB                        minimal
storage_manager = true        # navigator.storage                minimal
adopted_stylesheets = true    # adoptedStyleSheets               minimal
webgl2 = true                 # WebGL 2                          balanced
offscreen_canvas = true       # OffscreenCanvas                  balanced
webgpu = false                # WebGPU                           full
notification = false          # Web Notifications                full
async_clipboard = false       # Async Clipboard API              full
permissions = false           # Permissions API                  full

[interface]
theme = "modern"           # "modern", "retro" (text mode: VGA font, box-line frames)
                           # or the id of a themes/<id>.toml (see THEMES.md)
color_scheme = "night"     # one of the theme's: modern has "night", "dusk" (lilac), "oled" (black),
                           # "sand" (light) and "woodgrain" (seventies); retro has "surf" (brand teal
                           # and orange), "amber", "dos" (cyan on blue), "shell" (black) and "dmg" (light)
corners = "theme"          # "theme", "square" or "round"
selection = "theme"        # selected row: "theme", "wash" (tinted and outlined) or "bar" (solid)
cursor = "theme"           # pad cursor: "theme", "ring" or "arrow"
drawer_opacity = "theme"   # Quick Tabs and Quick Access over the page: "theme" or 0 to 1
page_icons = "theme"       # site icons in tabs, bookmarks, history and Home: "off", "theme", "color" or "mono"
scale = 1.0                # UI size, 0.6 to 1.6
toolbar_position = "top"   # "top" or "bottom"
toolbar_autohide = false   # hide on scroll down, show on scroll up
button_hints = true        # on a device with a pad, name its buttons in Tabs, Activity, Settings, Home, Quick Access, Quick Tabs and dialogs
tab_layout = "list"        # open tabs on the Tabs screen: "list" (rows) or "grid" (cards with a picture of each page)
space_style = "numbers"    # spaces in Quick Tabs and Tabs: "numbers" or "dots"
cursor_linger_ms = 1500    # how long the cursor stays visible after moving or clicking

[home]
toolbar = false            # the toolbar on Home
brand = "banner"           # Home's header: "banner", "wordmark", "icon" or "none"
search = "bottom"          # the search field: "top", "bottom" (pinned above the footer) or "off"

[home.bookmarks]
filter = "all"             # "all", "sites", "apps", "games" or a tag
sort = "manual"            # "manual", "recent" (last opened first) or "name"
layout = "grid"            # "grid" or "list" (name, site, tags)
size = "medium"            # tiles and rows: "small", "medium" or "large"

[link_hints]
codes = true               # link hints show button combos; off = move between them
targets = "wash"           # what marks each element: "wash" (tint), "frame" (outline) or "none"
colors = "accent"          # codes in "accent" or in each element's own "page" colors

[controls]
deadzone = 0.25            # stick deflection treated as centered
cursor_speed = 600.0       # cursor speed at full deflection
cursor_curve = 2.0         # 1 to 6; 1 = linear, higher = slower small pushes, same top speed
scroll_speed = 1600.0      # scroll speed at full deflection
trigger_threshold = 0.5    # pull at which L2/R2 count as pressed
nav_threshold = 0.5        # stick deflection that steps through an overlay
nav_initial_delay_ms = 350 # delay before held navigation repeats
nav_repeat_ms = 140        # repeat interval
hold_ms = 400              # press length for a "hold:" gesture
dpad = "cursor"            # on a page: "cursor", "scroll" or "none"
left_stick = "cursor"      # on a page: "cursor", "scroll" or "none"
right_stick = "scroll"     # on a page: "cursor", "scroll" or "none"
edge_scroll = true         # cursor at a window edge scrolls (not in Game Mode)
pad_layout = "nintendo"    # button labels shown: "nintendo", "xbox" or "playstation"
swap_face_buttons = false  # swap A/B and X/Y, for pads that report them swapped
system_keyboard = true     # Android: show the system keyboard for text fields
haptics = true             # let pages rumble the pad

[osk]
style = "grid"             # "grid" (D-pad over keys) or "wheel" (stick picks, buttons type)
layouts = ["en", "ru"]     # cycled by the Lang key
auto_show = true           # open when a text field is focused by touch or pad

[performance]
# Memory budget, restart to apply. Lower tiers use less RAM and run slower; auto picks by
# device. micro (~128 MB, Miyoo Mini), embedded (~512 MB), tight (~1 GB), balanced
# (~2 GB), generous (~4 GB), android, desktop.
memory_profile = "auto"
# Tabs kept loaded: "auto" (by the memory profile: 1 on micro, 2 embedded, 3 tight,
# 6 balanced, 12 generous, all on android and desktop), a number, or 0 = all.
# Past it the hidden tab used longest ago unloads; it loads again when shown.
loaded_tabs = "auto"
cpu_boost_on_load = false  # full CPU speed while a page loads (needs root)
swap_tuning = false        # zram + swap sysctls on boards up to 1.5 GB (Linux, root); restart
memory_guard = true        # unload hidden tabs, then the shown one, when the system runs out of memory (Linux)
memory_guard_floor_mb = 0  # free RAM + swap that trips it, 0 = a fifth of RAM (max 512); restart
memory_guard_pressure = 10 # PSI % that trips it while swapping, 0 = off; restart
layout_threads = 0         # 0 = the memory profile's choice
worker_pool_max = 0        # 0 = the memory profile's choice
http_disk_cache_mb = 0     # keep cached pages on disk across restarts, 0 = off; restart
max_fps = 60               # frame cap for software rendering, 0 = none
webgl_texture_units = 0    # texture units WebGL pages see, 0 = 8 on a software GL; restart
webgl = true               # WebGL for pages; off loads no GL for it; restart
js_preset = "auto"         # JS engine preset: "auto", "fast", "lean", "safe" or a [js_presets] id

[js_presets.fast]          # a built-in's keys override it; a new id adds a preset
heap = 3.0

[display]
width = 640                # desktop window size, remembered on exit
height = 480
use_gles = true            # OpenGL ES (required on handheld GPUs)
software_render = false    # render without the GPU (see below)
dark_last_row = false      # black last row, for panels that repeat it at the top

[history]
enabled = true             # false stops recording; existing entries stay
max_entries = 25

[downloads]
dir = ""                   # empty = the system download folder
extensions = ["zip", "7z", "rar", "iso", "chd", "pdf", "gba", "sfc", "nes"]   # downloaded, not opened

[update]
channel = "release"        # "release", "beta" or "nightly" (daily builds from main)
auto_check = true          # check once a day at startup

[adblock]
enabled = true
lists = [                  # EasyList-syntax filter lists
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
]
update_days = 7            # list refresh interval, 0 = never

[privacy]
clean_links = true         # remove trackers (fbclid, gclid, YouTube's si, ...) from page addresses

[data_saving]
block_images = false       # applies on the next load, like the two below
block_media = false
block_fonts = false
max_images_per_page = 0    # stop loading images past this many, 0 = no limit

[audio]
enabled = true             # off silences pages; restart
max_decode_seconds = 300   # longest audio clip a page may decode, 0 = no limit

[video]
enabled = true             # H.264 MP4 video, no streaming sites; off = audio only; restart

[game_mode]
# The map Game Mode uses: "keys", "wasd", "mouse", "gamepad", "none" (input reaches the game as is)
# or the id of an input_maps/<id>.toml (see CONTROLS.md).
input_map = "keys"
patches = true             # built-in fixes for known games (saves of Humble's asm.js ports)

[game_mode.view]
# "none", "fit" (the game's canvas, aspect kept), "integer" (whole multiples, sharp) or
# "stretch".
scaling = "none"
# "none", a built-in or the id of a shaders/<id>.glsl (see SHADERS.md).
shader = "none"
# Rows the shader sees the game in: "auto" (the scale each shader is made for: 3 screen px a
# row for scanlines and grid, 4 for CRT, 5 for SameBoy LCD, the game's own for upscalers),
# "native", "480", "360" or "240".
shader_resolution = "auto"
# Largest texture side a game keeps: "full", "1024", "512" or "256". Larger ones are halved
# until they fit, so a game too big for the GPU memory still loads; reload the game after
# changing it.
texture_limit = "full"
# How they are shrunk: "smooth" (averaged, drawn with linear filtering) or "sharp" (every other
# pixel, drawn as the game asks, for pixel art).
texture_filter = "smooth"
cursor = true              # draw the pad cursor over the game; off for one that draws its own

[debug]
log_level = "info"         # "error", "warn", "info" or "debug"
memory_use = "off"         # the engine's memory use: "off", "screen", "log" (every ten seconds) or "both"
frame_timing = false       # log the time per frame
thread_cpu = false         # log CPU time per thread
```

## Search engines

Text typed in the address bar or Home's search field that is not an address is
searched with `search_engine`. **Settings > Browser > Search engine** or the search icon in
the address bar and Home's field picks one, **Search engines** adds, renames, edits
and deletes them.

| Engine | URL |
|---|---|
| DuckDuckGo Lite (the default) | `https://lite.duckduckgo.com/lite/?q=%s` |
| DuckDuckGo | `https://duckduckgo.com/?q=%s` |
| Google | `https://www.google.com/search?q=%s` |
| Bing | `https://www.bing.com/search?q=%s` |
| Brave | `https://search.brave.com/search?q=%s` |
| Startpage | `https://www.startpage.com/do/search?q=%s` |
| Ecosia | `https://www.ecosia.org/search?q=%s` |
| Qwant | `https://lite.qwant.com/?q=%s` |
| Mojeek | `https://www.mojeek.com/search?q=%s` |
| Wikipedia | `https://en.m.wikipedia.org/w/index.php?search=%s` |

- `%s` marks where the query goes; a URL without it gets the query at the end.
- `[[browser.search_engines]]` in `config.toml` is the whole list: an engine left out is gone.
- The last engine cannot be deleted.

## Interface scale

The UI is sized to the screen's short edge: larger on a larger screen, but slower than
the screen grows, and a wider window keeps its size. `[interface] scale` makes it larger
or smaller from there, and pages follow it.

## Software rendering

`software_render` draws everything without the GPU, for devices that have none (the Miyoo
Mini). It needs a build with the `software` feature, which also switches to it on its own
when the GPU cannot be used.

## Bookmarks

Bookmarks are Home's tiles. Each is one file,
`bookmarks/<id>.toml` in the data dir:

```toml
name = "Wikipedia"                       # shown on the tile; without it, the site
url = "https://en.wikipedia.org"
order = 1                                # position; lower first, unset after the rest
tags = ["reference"]                     # groups for Home's filter
launch = "site"                          # "site", "app" (no toolbar) or "game" (Game Mode too)
reader = false                           # open the site's articles in reader view; not for a game
last_opened = 2026-10-21T09:12:00Z       # written by retsurf

[browser]                                # the site's own settings, see below
page_theme = "forced-dark"

[game_mode.view]
scaling = "fit"
```

An app or a game opens without the toolbar and keeps it hidden through its own links;
Quick Access's Tab section ends in **Close** and the bookmark's name, back to Home. A bookmark
made in Game Mode is a game.

### Site settings

A bookmark can override these settings for its site:

| Section | Keys |
|---|---|
| `[browser]` | `user_agent`, `page_theme`, `page_zoom`, `page_font_size` |
| `[adblock]` | `enabled` |
| `[data_saving]` | any |
| `[experimental]` | any |
| `[game_mode]` | any |
| `[performance]` | `js_preset` |

They apply while the shown tab is on the bookmark's site: the bookmark it runs as an app or
a game, else the bookmark of the same host with the longest matching path, else the first
bookmark of that host. Other keys in a bookmark file are ignored.

While they apply, Quick Access shows these rows:

| Row | Section | Effect |
|---|---|---|
| **Launch as** | Page | site, app or game; the open page switches at once |
| **Reader view** | Page | the site's articles open in reader view, the open page included |
| these settings | Page, Game | a change here or in Settings is written to the bookmark, not to `config.toml`; a dot marks the site's own value, X sets it back to the global one |
| **Reset site settings** | Page; over a game, Game | drops the overrides and turns Reader view off; names how many, shown only when there are some |

On Home L1 / R1 step the filter and Quick Access's Sort row the sort; both are
saved to `[home.bookmarks]`.

The id is the file name and never changes. A file that does not parse is skipped. Removing
a bookmark that has tags or other settings asks first.

## JS engine presets

A preset sets the JS engine's JIT and heap size. A page takes the preset in force when it
opens. After a change in Quick Access, closing it asks to reload, which reopens the page in a
fresh tab state, history dropped. An app or a game with a preset other than `auto` always
opens that way.

| Preset | `ion` | `wasm_ion` | `baseline_jit` | `offthread_compilation` | `heap` |
|---|---|---|---|---|---|
| `auto` | profile | profile | profile | profile | profile |
| `fast` | true | true | true | true | 2.0 |
| `lean` | false | false | true | profile | 0.5 |
| `safe` | false | false | false | profile | profile |

"profile" is the memory profile's value; `heap` multiplies the profile's JS heap ceiling.
A `[js_presets.<id>]` table sets any of these keys: with a built-in's id it overrides those
keys, with a new id it adds a preset that keeps the profile's value for the keys it leaves out.

## Page icons

`page_icons` shows the icon a site declares (not `/favicon.ico`) beside its tab, bookmark and
history row and on its Home tile; sites without one get a globe. Icons are kept in
`page_icons/` in the data dir for bookmarked, visited and open sites. SVG icons
appear from the second visit in a session.

| Value | Icons |
| --- | --- |
| `off` | None |
| `theme` | As the theme draws them: Modern in color, Retro in mono |
| `color` | In their own colors |
| `mono` | As pixel art in the color scheme's shades |

## Logs

| Platform | Log | The run before |
|---|---|---|
| Desktop | `retsurf.log` in the data dir; **Settings > System > Diagnostics > Logs** opens the folder | `retsurf.prev.log` |
| Android | **Settings > System > Diagnostics > Logs** shares it | shared with it |
| PortMaster | `log.txt` in the port folder | `log.prev.txt` |
| OnionOS | `log.txt` in `App/Retsurf/` | `log.prev.txt` |
| Allium | `log.txt` in `Apps/Retsurf.pak/` | `log.prev.txt` |
| spruceOS | `log.txt` in `App/Retsurf/retsurf/`, or `App/RetsurfMini/` on a Miyoo Mini | `log.prev.txt` |
| CrossMix-OS | `log.txt` in `Apps/Retsurf/retsurf/` | `log.prev.txt` |
| NextUI, NX Redux | `log.txt` in `Tools/tg5040/Retsurf.pak/` | `log.prev.txt` |
| Kindle | `log.txt` in `retsurf/` | `log.prev.txt` |

**Settings > System > Diagnostics > Log level** sets how much they keep (`[debug] log_level`);
`RETSURF_LOG_LEVEL` and `RETSURF_LOG_FILE` are in [Command line](CLI.md#environment-variables).
