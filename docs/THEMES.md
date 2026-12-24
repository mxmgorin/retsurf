# Themes

A theme sets how the browser's own screens look; its color schemes set their colors. Pick
them in Settings > Interface > Theme and Color scheme, or with `[interface] theme` and
`color_scheme` ([configuration](CONFIGURATION.md)).

The same group has Corners, Selection, Cursor, Drawer opacity and Page icons: any value but
Theme wins over the theme's own.

| Theme | Look | Color schemes |
| --- | --- | --- |
| `modern` | Rounded panels in a proportional font | `night` (default), `dusk`, `oled`, `sand`, `woodgrain` |
| `retro` | A text-mode interface: VGA font, pixel icons, box-line frames, a solid selection bar | `surf` (default), `amber`, `dos`, `shell`, `dmg` |

| Color scheme | Colors |
| --- | --- |
| `night` | The brand's dark slate |
| `dusk` | Dark lilac |
| `oled` | Black, for OLED screens |
| `sand` | Light: dark ink on sand |
| `woodgrain` | Seventies: cream on dark wood |
| `surf` | The brand's teal and orange on its dark slate |
| `amber` | An amber monochrome monitor |
| `dos` | DOS: cyan on blue, as in Norton Commander |
| `shell` | A white monochrome monitor on black, for OLED screens |
| `dmg` | Light: the original Game Boy's four greens |

The built-ins' files are in [`resources/themes`](../resources/themes).

## Your own

Put `<id>.toml` in the `themes` folder of the data directory (next to `config.toml`). It
shows in the Theme list by its `name`. An edited file loads when Settings closes, or on
restart.

A file named after a built-in theme adds to it. Color schemes for Retro:

```toml
# themes/retro.toml
base = "retro"

[schemes.gruvbox]
name = "Gruvbox"
background = "#282828"
text = "#ebdbb2"
accent = "#fe8019"

[schemes.amber]
accent = "#ffff55"
```

`gruvbox` joins Retro's schemes, and `amber` changes only its accent.

A scheme can start from another and swap its palette:

```toml
# themes/retro.toml
base = "retro"

[schemes.green]
name = "Green"
base = "amber"

[schemes.green.palette]
peak = "#b3ffb3"
glow = "#33ff33"
faint = "#1f991f"
line = "#1a661a"
raised = "#062406"
ground = "#031203"

[schemes.green.wheel]
rim = "#031403e0"
core = "#093909a0"
```

A theme of its own starts from another and keeps its color schemes:

```toml
# themes/soft-retro.toml
base = "retro"

[meta]
name = "Soft Retro"

[style]
corners = 0.5
```

A scheme can start from another theme's:

```toml
# themes/retro-dusk.toml
[meta]
name = "Retro Dusk"

[style]
base = "retro"

[schemes.dusk]
base = "modern/dusk"
```

Problems in a file show in a notice when the theme is applied, and go to the log; the
rest of the file still applies. `retsurf --check-theme FILE` lists them
([command line](CLI.md)).

## File

| Key | Value |
| --- | --- |
| `base` | Id of the theme to start from, its style and color schemes; a file's own id means the built-in |
| `format` | Format version, `1` |
| `[meta]` | About the theme |
| `[style]` | How it is drawn; `base` here takes another theme's style alone |
| `[schemes.<id>]` | A color scheme, listed in the order the file writes them; the first is the default |

A scheme of the same id as one from `base` changes it key by key; a new id adds a scheme.

### `[meta]`

| Key | Value |
| --- | --- |
| `name` | Name in the Theme list; the id when left out |
| `author` | Who made it |
| `license` | Its license, as an SPDX id such as `CC0-1.0` |
| `description` | One line about it |
| `version` | Release number, a whole number |
| `upstream` | Where it comes from, a URL |

### `[style]`

| Key | Values | Effect |
| --- | --- | --- |
| `font` | `plex`, `vga` | Text font; VGA keeps text, keys and marks on its character grid |
| `icons` | `phosphor`, `pixel` | Icon set |
| `corners` | `0` to `1` | Corner rounding, from square to as designed |
| `frames` | `none`, `single` | Box-line frame around panels and the focused field |
| `shadows` | `soft`, `hard` | Blurred shadows and thin outlines, or solid offset shadows |
| `selection` | `wash`, `bar` | Selected row tinted and outlined, or a solid bar |
| `switch` | `"toggle"`, or two marks such as `["[x]", "[ ]"]` | On/off rows: a toggle, or the on and off text |
| `logo` | `art`, `block` | Logo on Home and the splash: the sun over waves, smooth or in pixels |
| `cursor` | `ring`, `arrow` | Pad cursor: a ring that clicks at its center, or an arrow that clicks at its tip, in pixels with `icons = "pixel"` |
| `page_icons` | `color`, `mono` | Page icons in their own colors, or as pixel art in the scheme's `border`, `muted`, `accent` and `ink` |
| `drawer_opacity` | `0` to `1` | Opacity of Quick Tabs and Quick Access over the page |

### `[schemes.<id>]`

| Key | Value |
| --- | --- |
| `name` | Name in the Color scheme list; the id when left out |
| `base` | Scheme to start from: an id in this theme, or `theme/scheme` |
| `palette` | Named colors, used in the scheme's colors as `"$name"` |
| `brand` | Logo art colors (below) |
| `wheel` | Wheel keyboard colors (below) |
| `light` | `true` or `false`: light or dark built-in controls; from `background` when left out |

The rest of the keys are colors: `"#rrggbb"`, `"#rrggbbaa"` or `"$name"`. `background`,
`text` and `accent` are required, in the scheme or its base; every other color is
optional. Text and controls left out are made readable against what they sit on; ones set
too faint are reported.

| Key | Colors |
| --- | --- |
| `background` | Home and the page backdrop |
| `text` | Text on Tabs, Activity, Settings, drawers and dialogs |
| `accent` | Selection, links, the caret and active controls |
| `panel` | Tabs, Activity, Settings, drawers and dialogs |
| `window` | Behind lists and fields inside panels |
| `surface` | Raised areas on Home: the search bar, cards |
| `field` | Text fields |
| `border` | Lines and outlines on Home |
| `button`, `button_hover` | Buttons and switch tracks, at rest and under the pointer |
| `key` | On-screen keyboard keys |
| `spent`, `spent_ink` | A link hint already typed, and its text |
| `hairline` | Thin outlines of cards and panels |
| `control_line`, `control_ink` | Pointer-only controls such as close buttons: outline and mark |
| `icon` | Icons on buttons, such as the toolbar's |
| `disabled` | Rows and actions not available now |
| `muted` | Secondary text on Home |
| `dim` | Secondary text in panels |
| `cap` | Button names in button hints |
| `ink` | Text on Home |
| `frame` | Box-line frames |
| `heading` | Group headings in Settings |
| `on_accent` | Text on the accent: hint codes, the selection bar |
| `warn` | Warnings and actions that delete |
| `scrim` | Shade behind dialogs |

`brand`:

| Key | Colors |
| --- | --- |
| `warm` | The sun and the warm end of the name |
| `sun_top` | The top of the sun |
| `sun_bottom` | The bottom of the sun; `accent` when left out |
| `far_wave`, `mid_wave` | The far and middle waves of the `art` logo; the near one and all `block` logo waves are `accent`. `far_wave` also shadows the `block` logo |
| `sea` | The sea under the waves |
| `mascot`, `mascot_line` | The surfing handheld's body, and its arms, legs and outline; `ink` on a dark scheme, cream plastic on a light one |
| `mascot_screen`, `mascot_face` | The handheld's screen and the face on it; `background` and `accent` on a dark scheme |
| `sun_drop` | How low the sun sits, as a share of its size; below `0` it rises |

`wheel`:

| Key | Colors |
| --- | --- |
| `rim`, `core` | The ring and its center |
| `group`, `aimed` | A group of characters, and the one the stick points at |
| `face_idle` | Face buttons outside the aimed group |
| `tab`, `tab_action` | A tab and its action |
| `core_dim` | Center marks while a group is aimed |
