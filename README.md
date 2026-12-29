<p align="center">
  <img src="resources/images/retsurf-banner.png" alt="retsurf" width="420">
</p>

<div align="center">
  <a href="https://github.com/mxmgorin/retsurf/releases/latest"><img src="https://img.shields.io/github/v/release/mxmgorin/retsurf?style=flat-square&labelColor=0d191e&color=20ccb1&label=release&cacheSeconds=180" alt="Latest release"></a>
  <a href="https://github.com/mxmgorin/retsurf/releases/tag/nightly"><img src="https://img.shields.io/badge/dynamic/regex?url=https%3A%2F%2Fapi.github.com%2Frepos%2Fmxmgorin%2Fretsurf%2Freleases%2Ftags%2Fnightly&search=%22published_at%22%3A%22(%5Cd%7B4%7D-%5Cd%7B2%7D-%5Cd%7B2%7D)&replace=%241&label=nightly&style=flat-square&labelColor=0d191e&color=20ccb1&cacheSeconds=3600" alt="Nightly build date"></a>
  <a href="https://github.com/mxmgorin/retsurf/releases"><img src="https://img.shields.io/github/downloads/mxmgorin/retsurf/total?style=flat-square&labelColor=0d191e&color=20ccb1&label=downloads&cacheSeconds=180" alt="Downloads"></a>
  <!-- The check workflow, not a platform build: it is the one a push and a pull request run, and it carries the tests and clippy. -->
  <a href="https://github.com/mxmgorin/retsurf/actions/workflows/check.yml"><img src="https://img.shields.io/github/actions/workflow/status/mxmgorin/retsurf/check.yml?branch=main&style=flat-square&labelColor=0d191e&color=20ccb1&logo=githubactions&logoColor=white&label=ci&cacheSeconds=180" alt="CI"></a>
</div>

<p align="center">
  <a href="https://retsurf.app/">Website</a> &middot;
  <a href="#install">Install</a> &middot;
  <a href="#controls">Controls</a> &middot;
  <a href="https://github.com/mxmgorin/retsurf/discussions">Discussions</a> &middot;
  <a href="https://github.com/mxmgorin/retsurf/issues/new/choose">Report a problem</a>
</p>

retsurf is a web browser designed for hardware beyond the desktop. It brings full web browsing to low-powered and unconventional devices such as retro handhelds, QWERTY phones, and e-readers, without compromising on web features.

Its interface is optimized for small screens and gamepad navigation, with support for touch and keyboard input. Gaming features like customizable input mapping and shaders also make it well suited for browser-based games.

Built on [Servo](https://servo.org/), retsurf is an open-source, privacy-focused browser.

> **Work in progress.** Early development — expect bugs. See [Limitations](#limitations).

<p align="center">
  <img src="resources/images/retsurf-devices.webp" alt="retsurf on eight devices: an Anbernic RG Cube searching Google with the on-screen keyboard, a Kindle Paperwhite on servo.org, a Unihertz Titan 2 on the retsurf website, a Miyoo Flip on Wikipedia, a Miyoo Mini Flip and an Anbernic RG35XX SP on Home, a TrimUI Smart Pro S with Quick Access over the WebGL racer HexGL, and a Miyoo Mini Plus on get.webgl.org reporting WebGL support">
</p>

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="resources/images/retsurf-game-mode.png" alt="Quick Access over the WebGL racer HexGL through the zfast CRT shader, the browser chrome hidden, on its Game section: scaling, shader, shader resolution, cursor, JS preset and the input map in use"></td>
    <td width="50%"><img src="resources/images/retsurf-hints.webp" alt="Vimium-style link hints over Wikipedia's Servo article: every link is tinted and tagged at its corner with the gamepad buttons that open it, pressing Y hides the codes that do not start with Y, and Up completes the Rust link's code, which opens the Rust article"></td>
  </tr>
  <tr>
    <td width="50%"><img src="resources/images/retsurf-themes.webp" alt="Home cycling through the color schemes: Surf, DOS, Amber, Shell and DMG in the Retro theme with its VGA font and block logo, then Sand, Woodgrain, Night, Dusk and OLED in the Modern theme with the sun setting; each shows the retsurf banner over a bar of filters, a grid of bookmarks marked as sites, apps or games, and the search field and button hints at the bottom"></td>
    <td width="50%"><img src="resources/images/retsurf-quick-access.png" alt="Quick Access at the right edge over Hacker News on its Page section: the reader view switch, page theme, zoom, font size, user agent, the ad blocker switch, JS preset and launch mode, under a bar of the Tab and Page sections, with Settings, Quit and button hints below"></td>
  </tr>
</table>

More screenshots and device photos are on the [website](https://retsurf.app/).

## Why?

retsurf aims to bring modern web browsing to overlooked devices, including retro handhelds, e-readers, and other hardware that lacks a modern browser.

It also aims to make web games feel native by supporting fullscreen browser games, local game folders, and dedicated controls.

Beyond the browser itself, retsurf is a way to help diversify the web engine ecosystem by improving Servo through real-world testing, bug fixes, and upstream contributions.

## Features

- **Gamepad-first interface**<br>
  Navigate the entire browser with a gamepad or keyboard: virtual cursor, Vimium-style link hints, on-screen keyboard with grid and wheel layouts. Rebind any action to a tap, hold, or button combination.

- **Home as a launcher**<br>
  Open each bookmark as a site, as an app without browser UI, or as a game in Game Mode. Filter by type or tag, sort, and switch between grid and list. Keep per-bookmark settings such as user agent and dark mode.

- **Game Mode**<br>
  Hide the browser UI and send input straight to the page. Remap buttons and sticks to keys, mouse, or raw gamepad input in the in-app editor. Run games on their own with `--kiosk` ([Command line](docs/CLI.md)).

- **Scaling and shaders**<br>
  Fit a game to the screen with integer scaling or stretching. Apply CRT, LCD, and upscaling shaders, including RetroArch's single-pass GLSL shaders. See [Shaders](docs/SHADERS.md).

- **Built for small screens**<br>
  Zoom pages with reflow, per tab. Strip pages down to the article with reader view, built on Mozilla's [Readability](https://github.com/mozilla/readability). Force dark mode on pages without a dark theme.

- **Broad device support**<br>
  Runs on 128 MB handhelds, e-ink Kindles, phones, and desktops, with or without a GPU, and without X11 or Wayland.

- **Themes**<br>
  Choose Modern or Retro, a DOS-style text mode, each with its own color schemes, or make your own. See [Themes](docs/THEMES.md).

- **Privacy**<br>
  Block ads and trackers with Brave's [`adblock-rust`](https://github.com/brave/adblock-rust) and EasyList and EasyPrivacy filters. Strip tracking parameters such as `fbclid` from links. No telemetry; [Privacy](PRIVACY.md) lists every connection retsurf makes itself.

- **In-app updates**<br>
  Update in place on Linux from the stable, beta, or nightly channel.

## Controls

The stock layout on a page. Every action can be rebound in Settings; see [Controls](docs/CONTROLS.md).

| Effect | Gamepad | Keyboard and mouse |
| --- | --- | --- |
| move the cursor | Left stick, D-pad | mouse, `shift` + arrows or `h` / `j` / `k` / `l` |
| click | A | click, `shift+enter` |
| scroll | Right stick | wheel, `h` / `j` / `k` / `l` |
| back / forward | B, L1 / R1 | `[` / `]` |
| Home / reload | hold L1 / hold R1 | `b` / `r` |
| on-screen keyboard | X | |
| address field | hold X | `o` |
| link hints | Y, L3 | `f` |
| bookmark the page | hold Y | `shift+m` |
| zoom out / in / reset | L2 / R2 / both | `-` / `=` / `0` |
| Quick Tabs | Select | `shift+t` |
| previous / next tab in the space | Select + L1 / R1 | `shift+[` / `shift+]` |
| previous / next space | Select + L2 / R2 | `alt+[` / `alt+]` |
| Quick Access | Start | `shift+;`, `shift+backspace`, `f10` |
| close / new tab | Start + L1 / R1 | `ctrl+x` / `t` |
| reader view | | `shift+r` |
| Settings | | `,` |
| quit | Select + Start | `ctrl+q` |

Letter and symbol keys work while no text field has focus; [Controls](docs/CONTROLS.md) lists
their Ctrl and F-key doubles. In Game Mode the buttons and keys go to the game; holding Start, `shift+backspace`, `f10`
or Back on Android opens Quick Access.

## Limitations

| Area | Limitation |
| --- | --- |
| Site compatibility | Servo does not support every web feature yet: some sites render incorrectly or break. |
| Streaming video | No Media Source Extensions: Twitch and similar streaming players do not play. |
| Media formats | No WebM, VP9, AV1 or HEVC video. No Opus audio. |
| DRM | No Encrypted Media Extensions: Netflix, Spotify and other DRM services do not play. |
| Video calls | No WebRTC. |
| Extensions | Browser extensions are not supported. |
| Low-end devices | Heavy sites load slowly and can run out of memory on 128 MB devices. |
| Security | All sites run in one process, with no site isolation. |

## Install

retsurf runs on the platforms below; download the package for yours. All builds are available on
[Releases](https://github.com/mxmgorin/retsurf/releases). Nightly builds from `main` use
the same file names under the rolling
[`nightly`](https://github.com/mxmgorin/retsurf/releases/tag/nightly) tag.

| Platform | Package | Where it goes |
| --- | --- | --- |
| [PortMaster](https://portmaster.games/supported-devices.html): muOS, Knulli, ROCKNIX and others | [`retsurf-portmaster.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-portmaster.zip) | ports folder, e.g. `/roms/ports/` |
| [OnionOS](https://onionui.github.io/) | [`retsurf-onionos.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-onionos.zip) | `App/Retsurf/` on the SD card |
| [Allium](https://github.com/goweiwen/Allium) | [`retsurf-allium.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-allium.zip) | `Apps/Retsurf.pak/` on the SD card |
| [spruceOS](https://github.com/spruceUI/spruceOS) | [`retsurf-spruceos-aarch64.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-spruceos-aarch64.zip), [`retsurf-spruceos-armhf.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-spruceos-armhf.zip) (Miyoo Mini) | root of the SD card |
| [NextUI](https://github.com/LoveRetro/NextUI), [NX Redux](https://github.com/mohammadsyuhada/nx-redux) | [`retsurf-nextui.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-nextui.zip) | root of the SD card, lands in `Tools/` |
| [CrossMix-OS](https://github.com/cizia64/CrossMix-OS) | [`retsurf-crossmix.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-crossmix.zip) | root of the SD card |
| Kindle (jailbroken) | [`retsurf-kindle.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-kindle.zip) | root of the Kindle's USB storage |
| Android | [`retsurf-android-arm64.apk`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-android-arm64.apk) | sideload it |
| Linux | [`retsurf-linux-x86_64.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-linux-x86_64.zip), [`retsurf-linux-aarch64.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-linux-aarch64.zip) | unpack and run |
| Windows | [`retsurf-windows-x86_64.zip`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-windows-x86_64.zip) | unpack and run |
| macOS | [`retsurf-macos-aarch64.dmg`](https://github.com/mxmgorin/retsurf/releases/latest/download/retsurf-macos-aarch64.dmg) | open it and run `Retsurf.app` |

Where it starts and how to quit it:

| Device | Start | Quit |
| --- | --- | --- |
| Miyoo Mini: OnionOS, Allium, spruceOS | **Apps** | **MENU** |
| spruceOS on aarch64 handhelds, CrossMix-OS | **Apps** | **Select + Start** |
| Kindle | KUAL: **Retsurf > Start Retsurf**, or KOReader: **Tools > Retsurf browser** | **Quit** in the menu at the top left; returns to where it was started |

Devices people have run it on are collected in [Tested devices](https://github.com/mxmgorin/retsurf/discussions/78).

## Building

`cargo run`, once Servo's build dependencies are installed. See **[Building from
source](docs/BUILDING.md)** for the prerequisites on each OS, the Cargo features,
Android, and the handheld cross-builds.

## Configuration

Files are stored in the user data directory (`SDL_GetPrefPath`, e.g. `~/.local/share/mxmgorin/retsurf/` on Linux).
Templates with the defaults are written on first run. See **[Configuration](docs/CONFIGURATION.md)** for all options, **[Controls](docs/CONTROLS.md)** for bindings and Game Mode input maps, **[Command line](docs/CLI.md)** for arguments and environment variables, **[Shaders](docs/SHADERS.md)** for Game Mode shaders, **[Themes](docs/THEMES.md)** for theme files, and **[Glossary](docs/GLOSSARY.md)** for the names of screens and controls.

## How to help

If you find the project useful, here is how you can help:

- **Tell other people about it.** Sharing the project helps it reach more users.
- **Report bugs and request features** in [Issues](https://github.com/mxmgorin/retsurf/issues). Feedback is welcome.
- **Star the repo.** It helps the project get noticed and keeps me motivated.
- **[Buy me a coffee](https://ko-fi.com/mxmgorin)** on Ko-fi.

## Credits

- Web rendering by [Servo](https://servo.org)
- [SDL2](https://libsdl.org) through [rust-sdl2](https://github.com/Rust-SDL2/rust-sdl2)
  for window, input and audio
- [egui](https://github.com/emilk/egui) draws every overlay, with icons from
  [Phosphor](https://phosphoricons.com/) and text in [IBM Plex Sans](https://github.com/IBM/plex);
  the Retro theme uses PxPlus IBM VGA 8x16 from VileR's
  [Ultimate Oldschool PC Font Pack](https://int10h.org/oldschool-pc-fonts/)
- Blocking by Brave's [adblock-rust](https://github.com/brave/adblock-rust), over
  [EasyList](https://easylist.to/) and EasyPrivacy
- Reader view by Mozilla's [Readability](https://github.com/mozilla/readability)
- Media by [Symphonia](https://github.com/pdeljanov/Symphonia) and
  [openh264](https://github.com/ralfbiedert/openh264-rs) over Cisco's codec
- TLS by [rustls](https://github.com/rustls/rustls)
- SDL2 for the Miyoo Mini by [Steward Fu](https://github.com/steward-fu/sdl2)
- Game Mode shaders from libretro's [glsl-shaders](https://github.com/libretro/glsl-shaders):
  zfast_crt by Greg Hogan, crt-pi by davej, crt-lottes by Timothy Lottes, xBR by Hyllian
  and sharp-bilinear by rsn8887; OmniScale and the LCD shaders from
  [SameBoy](https://github.com/LIJI32/SameBoy) by Lior Halphon

## License

Copyright (C) 2025-2026 Maxim Gorin. retsurf is free software under the
[GNU General Public License v3.0 or later](LICENSE), with the additional terms in
[NOTICE](NOTICE). The name, logo and icons: [TRADEMARKS.md](TRADEMARKS.md).
