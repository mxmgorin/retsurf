//! Translates raw keyboard input into [`AppCommand`]s — the keyboard
//! counterpart of [`crate::event::gamepad`]. It applies the firing rules over
//! the `[keyboard]` table: `nav_*` steps need an open overlay (and auto-repeat
//! while held), keys a text field claims are muted while anything editable has
//! focus, and the Hub and link hints get their fixed keys first. Whatever
//! isn't consumed is forwarded to the page as a Servo keyboard event.

use crate::app::command::{AppCommand, HubAction, InputCommand};
use crate::browser::{AppBrowser, BrowserCommand};
use crate::event::bindings::Action;
use crate::ui::{AppUi, Focus};
use inputbind::sdl::{key_code, mods_for};
use inputbind::{Bindings, Mods};
use sdl2::keyboard::{Keycode, Mod, Scancode};

/// One key edge as SDL reports it, bundled for resolution.
pub struct KeyEvent {
    pub kc: Keycode,
    pub sc: Scancode,
    pub keymod: Mod,
    pub repeat: bool,
    pub pressed: bool,
}

/// Resolve one key edge: overlay fixed keys first, then the shortcut table, and
/// finally fall through to the page.
pub fn on_key(
    key: &KeyEvent,
    bindings: &Bindings<Action>,
    ui: &AppUi,
    browser: &AppBrowser,
    commands: &mut Vec<AppCommand>,
) {
    // Android's hardware Back arrives as AC_BACK. Mapped to the focus-aware
    // Cancel, and both edges swallowed so nothing leaks to the page.
    if key.kc == Keycode::AcBack {
        if key.pressed && !key.repeat {
            commands.push(AppCommand::Input(InputCommand::Cancel));
        }
        return;
    }

    // Over an overlay the plain arrows navigate, whatever they are bound to.
    // Keyboard hint mode types its codes, so its letters never step.
    let typing = typing(ui, browser);
    if key.pressed && navigable(ui.focus(), typing) {
        let codes = ui.hints.visible && ui.hints.is_keyboard() && ui.hints.show_codes;
        if arrows_move(key, commands) || (!codes && motion_steps(key, bindings, typing, commands)) {
            return;
        }
    }

    // A modal page prompt or the update notice captures the keyboard first, muting
    // everything but Enter, Esc and the `nav_*` bindings, so no shortcut fires under it.
    // The intro mutes the same.
    if matches!(
        ui.focus(),
        Focus::Prompt | Focus::Confirm | Focus::Intro | Focus::UpdateNotice
    ) {
        if key.pressed {
            match key.kc {
                Keycode::Return | Keycode::KpEnter => {
                    commands.push(AppCommand::Input(InputCommand::Confirm(true)))
                }
                Keycode::Escape => commands.push(AppCommand::Input(InputCommand::Cancel)),
                _ => {
                    if let Some(action) = lookup(key, bindings, true, true)
                        && action.is_nav()
                    {
                        action.push_tap(commands);
                    }
                }
            }
        }
        return;
    }

    // While the Hub is open it captures the keyboard wholesale — both edges, so
    // no stray release reaches the page either.
    // By the focus: a drawer opens over it to set a bookmark.
    if ui.focus() == Focus::Hub {
        if key.pressed {
            on_hub_key(key, bindings, commands);
        }
        return;
    }

    // The drawers and Game Mode's own screens capture it the same way, by focus:
    // the keyboard opens over the editor and owns the keys there.
    if ui.focus().is_game_screen() || ui.focus() == Focus::Drawer {
        if key.pressed {
            on_panel_key(key, bindings, commands);
        }
        return;
    }

    if key.pressed {
        on_key_down(key, bindings, ui, browser, commands);
    } else if ui.hints.visible && matches!(key.kc, Keycode::Return | Keycode::KpEnter) {
        // Hint mode times Enter as tap-vs-hold, so the router decides on the
        // release edge instead of passing it to the page.
        commands.push(AppCommand::Input(InputCommand::Confirm(false)));
    } else {
        browser.handle_input(servo::InputEvent::Keyboard(into_servo(key)));
    }
}

/// The Hub owns the keyboard: Esc closes, Enter opens, Delete removes;
/// navigation and shortcuts go through the bindings.
fn on_hub_key(key: &KeyEvent, bindings: &Bindings<Action>, commands: &mut Vec<AppCommand>) {
    // The Hub covers everything, so nothing editable can hold focus —
    // `typing` is moot here.
    if let Some(action) = lookup(key, bindings, true, false) {
        action.push_tap(commands);
        return;
    }
    match key.kc {
        // Tab / Shift+Tab switch section (the Shoulder intent L1/R1 emit),
        // mirroring the settings overlay; one section per press.
        Keycode::Tab if !key.repeat => {
            let shift = key.keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
            commands.push(AppCommand::Input(InputCommand::Shoulder(if shift {
                -1
            } else {
                1
            })));
        }
        Keycode::Escape => commands.push(AppCommand::Hub(HubAction::Close)),
        Keycode::Return | Keycode::KpEnter => {
            commands.push(AppCommand::Hub(HubAction::OpenSelected))
        }
        Keycode::Delete | Keycode::Backspace => {
            commands.push(AppCommand::Hub(HubAction::RemoveSelected))
        }
        // P is Y's role: bookmark the selected History or Tabs entry.
        Keycode::P => commands.push(AppCommand::Input(InputCommand::Hints)),
        _ => {}
    }
}

/// A drawer, the map list and the map editor: Enter activates, Esc goes
/// back, Tab / Shift+Tab step a section. Everything else goes through the
/// bindings, which Game Mode has already narrowed to its own.
fn on_panel_key(key: &KeyEvent, bindings: &Bindings<Action>, commands: &mut Vec<AppCommand>) {
    if tab_step(key, commands) {
        return;
    }
    match key.kc {
        Keycode::Return | Keycode::KpEnter => {
            if !key.repeat {
                commands.push(AppCommand::Input(InputCommand::Confirm(true)));
            }
        }
        Keycode::Escape => commands.push(AppCommand::Input(InputCommand::Cancel)),
        _ => {
            if let Some(action) = lookup(key, bindings, true, false) {
                action.push_tap(commands);
            }
        }
    }
}

/// Tab / Shift+Tab as the Shoulder intent (L1/R1's role, one step per press;
/// a repeat is consumed without another step). `false` = not Tab.
fn tab_step(key: &KeyEvent, commands: &mut Vec<AppCommand>) -> bool {
    if !matches!(key.kc, Keycode::Tab) {
        return false;
    }
    if !key.repeat {
        let shift = key.keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
        let delta = if shift { -1 } else { 1 };
        commands.push(AppCommand::Input(InputCommand::Shoulder(delta)));
    }
    true
}

/// Plain arrows as overlay Nav; Ctrl'd ones fall through to the bindings.
/// `false` = not a plain arrow.
fn arrows_move(key: &KeyEvent, commands: &mut Vec<AppCommand>) -> bool {
    if key.keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) {
        return false;
    }
    let Some((dx, dy)) = arrow_nav(key.kc) else {
        return false;
    };
    commands.push(AppCommand::Input(InputCommand::Nav(dx, dy)));
    true
}

/// A key bound to a cursor or scroll motion as an overlay step in its direction,
/// repeating while held; a key a focused field claims stays the field's.
/// `false` = not such a key.
fn motion_steps(
    key: &KeyEvent,
    bindings: &Bindings<Action>,
    typing: bool,
    commands: &mut Vec<AppCommand>,
) -> bool {
    let mods = mods_for(key.kc, key.keymod);
    let Some((_, (dx, dy))) = bindings
        .key(key_code(key.kc), mods)
        .and_then(Action::motion)
    else {
        return false;
    };
    if typing && claimed_by_field(key.kc, mods) {
        return false;
    }
    commands.push(AppCommand::Input(InputCommand::Nav(dx as i32, dy as i32)));
    true
}

/// Whether what has `focus` takes overlay navigation: anything but the page, and
/// Home or the card over an unloaded page while nothing is `typing`.
fn navigable(focus: Focus, typing: bool) -> bool {
    match focus {
        Focus::Page => false,
        Focus::Home | Focus::Unloaded => !typing,
        _ => true,
    }
}

/// Whether a text field takes typed keys: the page's, the address bar or Home's
/// search.
fn typing(ui: &AppUi, browser: &AppBrowser) -> bool {
    browser.text_input_focused() || ui.address_bar_focused() || ui.home_field_editing()
}

/// A non-repeat Enter as the Confirm intent. `false` = not that edge.
fn enter_confirms(key: &KeyEvent, commands: &mut Vec<AppCommand>) -> bool {
    if key.repeat || !matches!(key.kc, Keycode::Return | Keycode::KpEnter) {
        return false;
    }
    commands.push(AppCommand::Input(InputCommand::Confirm(true)));
    true
}

fn on_key_down(
    key: &KeyEvent,
    bindings: &Bindings<Action>,
    ui: &AppUi,
    browser: &AppBrowser,
    commands: &mut Vec<AppCommand>,
) {
    // Hint mode's fixed keys (its navigation comes from the `nav_*` bindings).
    // Enter is timed as tap-vs-hold, so only its first edge counts.
    if ui.hints.visible {
        match key.kc {
            Keycode::Return | Keycode::KpEnter => {
                if !key.repeat {
                    commands.push(AppCommand::Input(InputCommand::Confirm(true)));
                }
                return;
            }
            Keycode::Escape => {
                commands.push(AppCommand::Input(InputCommand::Cancel));
                return;
            }
            _ => {}
        }
        // Keyboard-opened hint mode types the hint code, so every letter is
        // captured before the shortcut table; a modified key falls through.
        let modified = key
            .keymod
            .intersects(Mod::LCTRLMOD | Mod::RCTRLMOD | Mod::LALTMOD | Mod::RALTMOD);
        if ui.hints.is_keyboard()
            && ui.hints.show_codes
            && !key.repeat
            && !modified
            && let Some(c) = letter_of(key.kc)
        {
            commands.push(AppCommand::Input(InputCommand::HintKey(c)));
            return;
        }
    }

    // Home routes the gamepad's own intents. While its search field
    // holds focus the editor keeps them, and the arrow toward the grid leaves it.
    if ui.focus() == Focus::Home {
        // Tab / Shift+Tab cycle the grid's filter, as L1/R1 do.
        if tab_step(key, commands) {
            return;
        }
        if ui.home_field_editing() {
            // The field answers these itself, so they only stay off the page.
            if matches!(
                key.kc,
                Keycode::Up | Keycode::Down | Keycode::Return | Keycode::KpEnter
            ) {
                return;
            }
        } else {
            if enter_confirms(key, commands) {
                return;
            }
        }
    }

    // The card over an unloaded page presses its button, unless the address bar types.
    if ui.focus() == Focus::Unloaded && !typing(ui, browser) && enter_confirms(key, commands) {
        return;
    }

    if ui.focus() == Focus::Settings {
        if tab_step(key, commands) {
            return;
        }
        if enter_confirms(key, commands) {
            return;
        }
        if matches!(key.kc, Keycode::Escape) {
            commands.push(AppCommand::Input(InputCommand::Cancel));
            return;
        }
    }

    // Esc leaves fullscreen, as it does in every desktop browser — and only
    // then, since on a page of its own Esc is not a Back key.
    if key.pressed && matches!(key.kc, Keycode::Escape) && browser.is_fullscreen() {
        commands.push(AppCommand::Browser(BrowserCommand::ExitFullscreen));
        return;
    }

    let typing = typing(ui, browser);
    // Overlays whose navigation comes from the `nav_*` bindings, so a rebound
    // key moves them too.
    let overlay = navigable(ui.focus(), typing);
    // The on-screen keyboard: Enter presses the selected key, Esc hides it. Not
    // while a field has focus, where a real keyboard types into it.
    if ui.focus() == Focus::Osk && !typing {
        if enter_confirms(key, commands) {
            return;
        }
        if matches!(key.kc, Keycode::Escape) {
            commands.push(AppCommand::Input(InputCommand::Cancel));
            return;
        }
    }
    if let Some(action) = lookup(key, bindings, overlay, typing) {
        if ui.focus() != Focus::Settings || action.fires_in_settings() {
            action.push_tap(commands);
        }
        return;
    }

    browser.handle_input(servo::InputEvent::Keyboard(into_servo(key)));
}

/// The cursor or scroll action a key press holds on the page, if it is bound
/// to one and nothing editable mutes it.
pub fn motion_of(
    key: &KeyEvent,
    bindings: &Bindings<Action>,
    ui: &AppUi,
    browser: &AppBrowser,
) -> Option<Action> {
    lookup(key, bindings, false, typing(ui, browser)).filter(|action| action.motion().is_some())
}

/// Resolve a key event against the `[keyboard]` bindings: `nav_*` steps need an
/// open overlay and auto-repeat while held; a key a text field claims (see
/// [`claimed_by_field`]) is muted while anything editable has focus.
fn lookup(
    key: &KeyEvent,
    bindings: &Bindings<Action>,
    overlay: bool,
    typing: bool,
) -> Option<Action> {
    let mods = mods_for(key.kc, key.keymod);
    let action = bindings.key(key_code(key.kc), mods)?;
    let fire = if action.is_nav() {
        overlay
    } else {
        !key.repeat && !(typing && claimed_by_field(key.kc, mods))
    };
    fire.then_some(action)
}

/// Whether a focused text field keeps this key from the shortcut table: one that
/// types, or an editing chord (cut, copy, paste, select all, undo, redo).
fn claimed_by_field(kc: Keycode, mods: Mods) -> bool {
    let edits = mods.contains(Mods::CTRL)
        && !mods.contains(Mods::ALT)
        && matches!(
            kc,
            Keycode::X | Keycode::C | Keycode::V | Keycode::A | Keycode::Z | Keycode::Y
        );
    edits || types_text(kc, mods)
}

/// Whether a key types into a text field: any key without Ctrl or Alt except a
/// function key. Game Mode gives such a key to the game (see [`reaches_out_of_game`]).
pub fn types_text(kc: Keycode, mods: Mods) -> bool {
    mods.is_plain() && !is_function_key(kc)
}

/// Whether a key reaches the bindings in Game Mode, where the keys that type go
/// to the game: Shift on an editing or moving key types nothing.
pub fn reaches_out_of_game(kc: Keycode, mods: Mods) -> bool {
    !types_text(kc, mods) || (mods.contains(Mods::SHIFT) && is_editing_key(kc))
}

/// Whether `kc` edits or moves rather than printing a character.
fn is_editing_key(kc: Keycode) -> bool {
    matches!(
        kc,
        Keycode::Backspace
            | Keycode::Delete
            | Keycode::Return
            | Keycode::KpEnter
            | Keycode::Tab
            | Keycode::Escape
            | Keycode::Insert
            | Keycode::Home
            | Keycode::End
            | Keycode::PageUp
            | Keycode::PageDown
            | Keycode::Up
            | Keycode::Down
            | Keycode::Left
            | Keycode::Right
    )
}

/// Whether `kc` is one of F1..F24, which SDL numbers in two contiguous runs.
pub(super) fn is_function_key(kc: Keycode) -> bool {
    let code = kc.into_i32();
    [(Keycode::F1, Keycode::F12), (Keycode::F13, Keycode::F24)]
        .into_iter()
        .any(|(first, last)| (first.into_i32()..=last.into_i32()).contains(&code))
}

pub(super) fn into_servo(key: &KeyEvent) -> servo::KeyboardEvent {
    super::sdl2_servo::into_keyboard_event(key.kc, key.sc, key.keymod, key.pressed, key.repeat)
}

/// The lowercase letter `a`..=`z` a keycode stands for, else `None`. SDL letter
/// keycodes are their ASCII lowercase value, so the range maps straight across.
fn letter_of(kc: Keycode) -> Option<char> {
    let v = kc.into_i32();
    (('a' as i32)..=('z' as i32))
        .contains(&v)
        .then_some(v as u8 as char)
}

/// The (dx, dy) overlay-navigation step an arrow keycode stands for, else `None`.
fn arrow_nav(kc: Keycode) -> Option<(i32, i32)> {
    match kc {
        Keycode::Up => Some((0, -1)),
        Keycode::Down => Some((0, 1)),
        Keycode::Left => Some((-1, 0)),
        Keycode::Right => Some((1, 0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_overlay_navigates_and_home_until_typing() {
        let overlays = [
            Focus::Osk,
            Focus::Prompt,
            Focus::Confirm,
            Focus::Intro,
            Focus::UpdateNotice,
            Focus::Hub,
            Focus::Drawer,
            Focus::GameInputMaps,
            Focus::GameMapEdit,
            Focus::Settings,
            Focus::Hints,
            Focus::Home,
        ];
        assert!(overlays.into_iter().all(|focus| navigable(focus, false)));
        assert!(!navigable(Focus::Page, false));
        assert!(!navigable(Focus::Home, true));
    }

    #[test]
    fn a_motion_key_steps_an_overlay_unless_a_field_claims_it() {
        let bindings = crate::event::bindings::build(
            &crate::event::bindings::default_store(),
            crate::event::test_key_names(),
        );
        let press = |kc, sc, keymod| KeyEvent {
            kc,
            sc,
            keymod,
            repeat: true,
            pressed: true,
        };
        let mut commands = vec![];
        assert!(motion_steps(
            &press(Keycode::J, Scancode::J, Mod::NOMOD),
            &bindings,
            false,
            &mut commands
        ));
        assert!(motion_steps(
            &press(Keycode::H, Scancode::H, Mod::LSHIFTMOD),
            &bindings,
            false,
            &mut commands
        ));
        assert!(matches!(
            commands[..],
            [
                AppCommand::Input(InputCommand::Nav(0, 1)),
                AppCommand::Input(InputCommand::Nav(-1, 0))
            ]
        ));
        assert!(!motion_steps(
            &press(Keycode::J, Scancode::J, Mod::NOMOD),
            &bindings,
            true,
            &mut commands
        ));
        assert!(!motion_steps(
            &press(Keycode::R, Scancode::R, Mod::NOMOD),
            &bindings,
            false,
            &mut commands
        ));
    }

    #[test]
    fn a_field_claims_typing_and_editing_but_not_function_keys() {
        assert!(claimed_by_field(Keycode::R, Mods::NONE));
        assert!(claimed_by_field(Keycode::H, Mods::SHIFT));
        assert!(claimed_by_field(Keycode::X, Mods::CTRL));
        assert!(!claimed_by_field(Keycode::R, Mods::CTRL));
        assert!(!claimed_by_field(Keycode::F5, Mods::NONE));
        assert!(!claimed_by_field(Keycode::F24, Mods::SHIFT));
    }

    /// A game keeps its typing keys, Shift on them included; the way out needs
    /// a key that types nothing, which a keyboard without function keys has too.
    #[test]
    fn shift_on_an_editing_key_reaches_out_of_a_game() {
        assert!(reaches_out_of_game(Keycode::Backspace, Mods::SHIFT));
        assert!(reaches_out_of_game(Keycode::F10, Mods::NONE));
        assert!(reaches_out_of_game(Keycode::G, Mods::CTRL));
        assert!(!reaches_out_of_game(Keycode::Backspace, Mods::NONE));
        assert!(!reaches_out_of_game(Keycode::G, Mods::SHIFT));
        assert!(!reaches_out_of_game(Keycode::Semicolon, Mods::SHIFT));
        // The field keeps it: Shift on Backspace still deletes there.
        assert!(claimed_by_field(Keycode::Backspace, Mods::SHIFT));
    }
}
