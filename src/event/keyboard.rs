//! Translates raw keyboard input into [`AppCommand`]s — the keyboard
//! counterpart of [`crate::event::gamepad`]. It applies the firing rules over
//! the `[keyboard]` table: `nav_*` steps need an open overlay (and auto-repeat
//! while held), plain shortcuts (no Ctrl/Alt) are muted while anything editable
//! has focus, and the Hub and link hints get their fixed keys first. Whatever
//! isn't consumed is forwarded to the page as a Servo keyboard event.

use crate::browser::{AppBrowser, BrowserCommand};
use crate::command::{AppCommand, HubAction, InputCommand};
use crate::event::bindings::Action;
use crate::ui::{AppUi, Focus};
use inputbind::sdl::{key_code, mods_for};
use inputbind::Bindings;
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
    if key.pressed && navigable(ui.focus(), typing(ui, browser)) && arrows_move(key, commands) {
        return;
    }

    // A modal page prompt or the update notice captures the keyboard first, muting
    // everything but Enter, Esc and the `nav_*` bindings, so no shortcut fires under it.
    // The intro mutes the same.
    if matches!(
        ui.focus(),
        Focus::Prompt | Focus::Intro | Focus::UpdateNotice
    ) {
        if key.pressed {
            match key.kc {
                Keycode::Return | Keycode::KpEnter => {
                    commands.push(AppCommand::Input(InputCommand::Confirm(true)))
                }
                Keycode::Escape => commands.push(AppCommand::Input(InputCommand::Cancel)),
                _ => {
                    if let Some(action) = lookup(key, bindings, true, true) {
                        if action.is_nav() {
                            action.push_tap(commands);
                        }
                    }
                }
            }
        }
        return;
    }

    // While the Hub is open it captures the keyboard wholesale — both edges, so
    // no stray release reaches the page either.
    if ui.hub.visible {
        if key.pressed {
            on_hub_key(key, bindings, commands);
        }
        return;
    }

    // Game Mode's own screens capture it the same way. Keyed on the focus, not
    // visibility: the keyboard opens over the editor and owns the keys there.
    if ui.focus().is_game_screen() {
        if key.pressed {
            on_game_screen_key(key, bindings, commands);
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

/// Quick Access, the map list and the map editor: Enter activates, Esc goes
/// back, Tab / Shift+Tab step a section. Everything else goes through the
/// bindings, which Game Mode has already narrowed to its own.
fn on_game_screen_key(key: &KeyEvent, bindings: &Bindings<Action>, commands: &mut Vec<AppCommand>) {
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

/// Plain arrows as overlay Nav; Ctrl'd ones fall through to the bindings
/// (`prev`/`next`). `false` = not a plain arrow.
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

/// Whether what has `focus` takes overlay navigation: anything but the page, and
/// Home while nothing is `typing`.
fn navigable(focus: Focus, typing: bool) -> bool {
    match focus {
        Focus::Page => false,
        Focus::Home => !typing,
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
        if ui.hints.is_keyboard() && ui.hints.show_codes && !key.repeat && !modified {
            if let Some(c) = letter_of(key.kc) {
                commands.push(AppCommand::Input(InputCommand::HintKey(c)));
                return;
            }
        }
    }

    // Home routes the gamepad's own intents. While its search field
    // holds focus the editor keeps them, and the arrow toward the grid leaves it.
    if ui.focus() == Focus::Home {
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
            // Tab / Shift+Tab cycle the grid's filter, as L1/R1 do.
            if tab_step(key, commands) {
                return;
            }
        }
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
/// open overlay and auto-repeat while held; a plain binding (no Ctrl/Alt) is
/// muted while anything editable has focus, so it can't hijack typing.
fn lookup(
    key: &KeyEvent,
    bindings: &Bindings<Action>,
    overlay: bool,
    typing: bool,
) -> Option<Action> {
    let mods = mods_for(key.kc, key.keymod);
    let action = bindings.key(key_code(key.kc), mods)?;
    let plain = mods.is_plain();
    let fire = if action.is_nav() {
        overlay
    } else {
        !key.repeat && (!plain || !typing)
    };
    fire.then_some(action)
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
}
