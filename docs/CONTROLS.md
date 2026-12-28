# Controls

`bindings.toml` maps gamepad and keyboard gestures to browser actions; input maps in
`input_maps/` decide what reaches a web game in Game Mode. Both live in the data dir next to
`config.toml` and are editable in Settings (Controls and Game Mode sections).

## Bindings (`bindings.toml`)

```toml
[gamepad]
a = "confirm"              # tap: fires on press
"hold:r1" = "reload"       # hold for [controls] hold_ms
"l2+r2" = "zoom_reset"     # chord: press one while holding the other
y = "none"                 # unbind

[keyboard]
"ctrl+r" = "reload"        # Ctrl, Alt and F keys fire in a text field too
f = "link_hints"           # other keys fire only while no text field has focus
"shift+h" = "prev"
```

**Gamepad buttons**: `a b x y l1 r1 l2 r2 l3 r3 start select`. The D-pad is not bindable.
What the D-pad and each stick do on a page is set by `[controls] dpad` / `left_stick` /
`right_stick` ([configuration](CONFIGURATION.md)). While the on-screen keyboard is open, L2/R2 act as Shift and Enter. A button
with a hold or chord fires its tap on release, and `confirm` takes no hold or chord, since
clicks and drags need its press.

**Keyboard**: any key with optional `ctrl`, `alt`, `shift`, matched exactly. A key without
Ctrl or Alt, other than F1 to F24, fires only while no text field has focus, and in Game Mode
goes to the game, except `shift` with Backspace, Delete, Enter, Tab, Esc, Insert, Home, End,
Page Up / Down or an arrow. On Android, Back opens Quick Access in Game Mode. In a text field
`ctrl+x`, `ctrl+c`, `ctrl+v`, `ctrl+a`, `ctrl+z` and `ctrl+y` stay with the field. The defaults:

| Action | Key | With Ctrl | F key |
| --- | --- | --- | --- |
| link hints | `f` | | `f7` |
| back / forward | `[` / `]` | | |
| scroll left / down / up / right, while held | `h` / `j` / `k` / `l` | | |
| cursor up / down / left / right, while held | `shift+k` / `shift+j` / `shift+h` / `shift+l`, `shift` + arrows | | |
| click at the cursor | `shift+enter` | | |
| reload | `r` | `ctrl+r` | `f5` |
| address bar | `o` | `ctrl+o` | `f6` |
| new tab | `t` | `ctrl+t` | |
| close tab | | `ctrl+x` | `ctrl+f4` |
| next / previous tab in the space | `shift+]` / `shift+[` | | |
| next / previous space | `alt+]` / `alt+[` | | |
| Quick Tabs | `shift+t` | | `f2` |
| Quick Access | `shift+;`, `shift+backspace` | | `f10` |
| Home | `b` | | `f4` |
| bookmark | `shift+m` | | `f8` |
| reader view | `shift+r` | | `f9` |
| zoom in / out / reset | `=` / `-` / `0` | `ctrl+=` / `ctrl+-` / `ctrl+0` | |
| settings | `,` | `ctrl+,` | |
| quit | | `ctrl+q` | |
| overlay navigation | arrows | | |

In an open overlay and on Home the plain arrows always navigate, whatever they are bound to, and
the keys bound to scroll or cursor actions navigate too.

**Actions**: `confirm`, `cancel`, `quick_tabs` (Quick Tabs), `quick_access` (Quick Access, the way
in and out of Game Mode), `settings`, `osk` (on-screen keyboard), `quit`, `prev` / `next`
(a section in History, Settings or Quick Access, else history), `home`, `address`, `link_hints`, `nav_up` / `nav_down` / `nav_left` / `nav_right`
(a step in the open overlay or on Home, else the key goes to the page), `cursor_up` / `cursor_down` /
`cursor_left` / `cursor_right` and `scroll_up` / `scroll_down` / `scroll_left` /
`scroll_right` (move the cursor or scroll the page while held; on the keyboard only by default), `reload`, `reader`,
`bookmark`, `zoom_in` / `zoom_out` / `zoom_reset`, `tab_next` / `tab_prev` (within the space),
`space_next` / `space_prev` (the space's tab shown last), `new_tab` / `close_tab`, `none`.

Invalid entries are logged and skipped. An action with nothing bound gets its defaults back
at startup, so actions added in a later release reach old files; to disable an action, bind
it to a gesture you never press.

## Quick Tabs

| Pad | Mouse | Effect |
| --- | --- | --- |
| A on a tab | click | show it |
| X on a tab | the cross on the row | close it |
| Y on a tab | | hold it to move: Up / Down within the space, L1 / R1 or Left / Right to another space or a new one; A or Y drops it, B puts it back |
| L1 / R1 or Left / Right | click a space | previous / next space |
| A on New tab | click it | new tab in the space shown |
| A on New space | click it | new tab in a new space, up to nine |
| Left / Right on New tab or New space | | the other one |
| A on Home | click it | Home |
| A on Back / Forward | click it | previous / next page |
| A on Reload | click it | reload the page |
| Left / Right on Home, Back, Forward or Reload | | the next one along |
| A on Activity | click it | the Activity screen |
| A on the tab count | click it | the Tabs screen |

## Tabs and Activity

| Pad | Mouse | Effect |
| --- | --- | --- |
| A | click | open |
| X | the cross on the row | remove; close a tab, cancel a download |
| Y | | bookmark a tab or a history entry; retry a failed download |
| L1 / R1 or Left / Right | click a section | previous / next section; in Tabs, space |
| B | the close button | back |
| A on New tab | click it | in Tabs, new tab in the space shown |
| A on New space | click it | in Tabs, new tab in a new space, up to nine |
| Left / Right on New tab or New space | | in Tabs, the other one |

In the tab grid Left / Right move across the cards.

## Home

| Pad | Mouse | Effect |
| --- | --- | --- |
| A on a tile | click | open the bookmark |
| X on a tile | Remove in its options | remove the bookmark |
| Y on a tile | right-click | Quick Access on the bookmark: launch as, reader view, rename, tags, move left / right, remove |
| L1 / R1 | click a filter | previous / next filter |

Move left / right shows only in the manual sort. Quick
Access on Home opens on the focused bookmark's rows; its Home section holds Sort, Layout
and Size. Without the toolbar
(`[home] toolbar = false`) the ends of the search bar (of the filters, with no search
field) open Quick Tabs and Quick Access; with a pad, the footer names what the buttons do.

Tags in Quick Access on a bookmark lists every tag in place of its rows:

| Pad | Mouse | Effect |
| --- | --- | --- |
| A on a tag | click | put it on the bookmark or take it off |
| X on a tag | | remove it from every bookmark |
| Y on a tag | | rename it on every bookmark |
| A on New tag | click | type tags to put on the bookmark, comma-separated |
| B | click Tile | back to the bookmark's rows |

## Game Mode input maps (`input_maps/*.toml`)

An input map is what each button, stick and key sends to the page in Game Mode.
`[game_mode] input_map` picks one by id. Built in:

| id | name | the game gets |
| --- | --- | --- |
| `keys` | Keyboard (arrows and Z/X) | arrows, A / B / X / Y as Z / X / C / Space; the retro and jam-game convention |
| `wasd` | Keyboard (WASD) | Steam Input's WASD template: WASD on the left stick, Space / E / R / F, 1-4 on the D-pad, wheel on the bumpers, Shift on L3 |
| `gamepad` | Gamepad and mouse | the whole pad as itself; holding L3 turns the right stick into the cursor, with L2 / R2 as right / left click |
| `mouse` | Mouse only | left stick moves the cursor, A / X click left / right, B is Esc, right stick and bumpers scroll |

`none` maps nothing: the game reads the pad and keys itself, with no cursor. There is no
first-person map: Servo has no Pointer Lock. In `keys`, `wasd` and `mouse` L2 clicks right, R2 clicks
left, Start is Enter and Select is Esc; in the first two the right stick moves the cursor.

`input_maps/<id>.toml` in the data dir adds a map, or replaces the built-in of that id until
the file is deleted. Files are read at startup; a bad entry is logged and skipped.

### In the app

The **Input map** row (Quick Access's Game section, or Settings > Game Mode) lists the maps.
**+ New map** creates an empty one (everything passes through), and **A** on a map offers *Use
this map*, *Edit*, *Rename*, *Duplicate*, *Delete*, or *Reset to default* for an edited
built-in.

The editor has a row per bound source, grouped as *Sticks*, *Gamepad* and *Keyboard*. **A**
opens what the source can send, on what it sends now; *Remove* (or **X**) unbinds it, **B**
saves. *Keyboard* picks the key on the on-screen keyboard (Shift and Caps there are keys too);
a row that sends a key also has *Modifiers*, a list of Ctrl, Alt and Shift to send with it. A
stick that moves the cursor or scrolls shows its speed (`x1`); **Left**/**Right** step it from
x0.25 to x2. **+ New binding** listens for the button, key or stick to bind; it refuses holds,
chords and modified keys, and gives up after six seconds. Editing a built-in writes the file
that replaces it.

Under *Layers* comes a row per layer and what holds it open. **A** opens the same editor for
that layer, with *Held by*, *Rename* and *Delete* after its rows. *Held by* listens for the
button or key that will hold the layer open, replacing any other (**X** clears it); deleting
a layer also unbinds whatever held it. **+ New layer** names a new one on the on-screen
keyboard. A base row can also hold a layer open by sending **Layer**; a stick direction is
not offered a layer that remaps a stick.

### File format

```toml
name = "Vampire Survivors"    # shown in the map list; the file name is the id

[pad]                         # buttons and D-pad, by the bindings.toml names
up = "key.ArrowUp"
a = "key.Space"
x = { to = "key.x", code = "KeyY", shift = true }   # when key and code differ
y = "key.Shift"
r2 = "mouse.left"             # click at the cursor; also .right and .middle
l3 = "mouse.scroll.down"      # scroll while held
down = "mouse.cursor.down"    # move the cursor while held
select = "pad.start"          # a button of the page's Gamepad API
l2 = "passthrough"            # reaches the page as itself
r1 = "none"                   # inert
l1 = "layer:aim"              # holds the layer open

[stick.left]                  # four directions, past [controls] deadzone
up = "key.ArrowUp"
down = "key.ArrowDown"
left = "key.ArrowLeft"
right = "key.ArrowRight"

[stick.right]
analog = "mouse.cursor"       # or mouse.scroll, or none

[key]                         # physical keys; unlisted ones pass through
w = "key.ArrowUp"

[layer.aim.pad]               # while l1 is held
a = "key.Shift"
[layer.aim.key]
w = "key.ArrowDown"
[layer.aim.stick.right]       # replaces [stick.right] while l1 is held
analog = "mouse.scroll"
```

**Targets**: `key.<name>` (one character, or a standard name like `ArrowUp`, `Enter`,
`Escape`, `Shift`), `pad.<button>`, `mouse.left` / `.right` / `.middle`,
`mouse.scroll.<dir>`, `mouse.cursor.<dir>`, `mouse.cursor` / `mouse.scroll` for a whole
stick, `passthrough`, `none`, `layer:<name>`. The table form adds `code`, `shift` / `ctrl`
/ `alt` and `speed`. A `pad.<button>` from the keyboard goes to an extra pad, "retsurf
mapped pad", announced while such a map runs.

**Rules**:

- A bound source is withheld from the page; only `passthrough` reaches it as itself. A stick
  read as directions withholds its whole axis.
- The button of the `quick_access` gesture: a bare tap opens Quick Access and never reaches the
  game. Under a hold or chord it is the map's, sent on release.
- Layers apply while held and do not nest. A stick a layer names (`[layer.<name>.stick.right]`)
  replaces the base one while it is held: a stick the game was reading drops to centre, and
  comes back where it is when the layer lets go. A stick direction cannot open a layer that
  remaps a stick. A key
  stays held until its source is released, even if the layer closes first.
