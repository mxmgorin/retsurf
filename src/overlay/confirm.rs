//! The confirmation popup: a question before something that cannot be undone,
//! answered by the button A presses, the one that does it until a step moves to
//! the one that leaves it; B leaves it from either. It takes the input over
//! whatever opened it; [`crate::ui`] draws it as a modal card.

use crate::browser::PageValue;

/// What reloading a game loses.
const GAME_LOSS: &str = "What the game has not saved is lost.";

/// What a confirmation asks before doing; accepting it runs it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ask {
    ClearHistory,
    ClearDownloads,
    Quit,
    /// Reload the page a game runs in.
    ReloadGame,
    /// Drop the shown site's own settings; `name` is its bookmark's.
    ResetSite {
        name: String,
    },
    /// Remove the bookmark `id`, named `name`, with what it holds beside its
    /// address.
    RemoveBookmark {
        id: String,
        name: String,
    },
    /// Take `tag` off the `count` bookmarks carrying it.
    RemoveTag {
        tag: String,
        count: usize,
    },
    /// Settings' Clear browsing data.
    ClearData,
    /// Settings' Restore defaults.
    RestoreDefaults,
    /// Reload the shown page into the `stale` values it has yet to take;
    /// `game` when a game runs in it.
    ReloadPage {
        stale: Vec<PageValue>,
        game: bool,
    },
}

impl Ask {
    /// The question the popup asks.
    pub fn question(&self) -> String {
        match self {
            Ask::ClearHistory => "Clear all history?".to_string(),
            Ask::ClearDownloads => "Clear finished downloads?".to_string(),
            Ask::Quit => "Quit retsurf?".to_string(),
            Ask::ReloadGame => "Reload the game?".to_string(),
            Ask::ResetSite { name } if name.is_empty() => "Reset the site's settings?".to_string(),
            Ask::ResetSite { name } => format!("Reset the settings of {name}?"),
            Ask::RemoveBookmark { name, .. } => format!("Remove {name}?"),
            Ask::RemoveTag { tag, .. } => format!("Remove tag {tag}?"),
            Ask::ClearData => "Clear browsing data?".to_string(),
            Ask::RestoreDefaults => "Restore the default settings?".to_string(),
            Ask::ReloadPage { .. } => "Reload to apply?".to_string(),
        }
    }

    /// A line more on what the answer does, where worth saying.
    pub fn detail(&self) -> Option<String> {
        let line = match self {
            Ask::ClearHistory => "Bookmarks stay.",
            Ask::ClearDownloads => "The files stay on disk.",
            Ask::ReloadGame => GAME_LOSS,
            Ask::ResetSite { .. } => "The global settings apply again.",
            Ask::RemoveBookmark { .. } => "Its tags and settings go with it.",
            Ask::RemoveTag { count: 1, .. } => "It comes off 1 bookmark.",
            Ask::RemoveTag { count, .. } => {
                return Some(format!("It comes off {count} bookmarks."));
            }
            Ask::ClearData => "History, site data, the cache and the open tabs go; bookmarks stay.",
            Ask::RestoreDefaults => "The settings and controls go back to how they ship.",
            Ask::ReloadPage { stale, game } => {
                let names: Vec<&str> = stale.iter().map(|value| value.label()).collect();
                let names = format!("{}.", names.join(", "));
                return Some(match game {
                    true => format!("{names} {GAME_LOSS}"),
                    false => names,
                });
            }
            Ask::Quit => return None,
        };
        Some(line.to_string())
    }

    /// The verb on the button that does it.
    pub fn verb(&self) -> &'static str {
        match self {
            Ask::ClearHistory | Ask::ClearDownloads => "Clear",
            Ask::Quit => "Quit",
            Ask::ReloadGame => "Reload",
            Ask::ResetSite { .. } => "Reset",
            Ask::RemoveBookmark { .. } | Ask::RemoveTag { .. } => "Remove",
            Ask::ClearData => "Clear",
            Ask::RestoreDefaults => "Restore",
            Ask::ReloadPage { .. } => "Reload",
        }
    }

    /// Whether the answer loses something for good.
    pub fn destructive(&self) -> bool {
        match self {
            Ask::ReloadPage { game, .. } => *game,
            _ => true,
        }
    }

    /// The label on the button that leaves it.
    pub fn cancel(&self) -> &'static str {
        match self {
            Ask::ReloadPage { .. } => "Later",
            _ => "Cancel",
        }
    }
}

/// The popup's state: the question up, if any, and which button A presses.
#[derive(Default)]
pub struct Confirm {
    ask: Option<Ask>,
    /// A presses the button that leaves it.
    on_cancel: bool,
}

impl Confirm {
    pub fn visible(&self) -> bool {
        self.ask.is_some()
    }

    /// The question up, if any.
    pub fn ask(&self) -> Option<&Ask> {
        self.ask.as_ref()
    }

    /// Put `ask` up in place of any question before it, A on the button that
    /// does it.
    pub fn open(&mut self, ask: Ask) {
        self.ask = Some(ask);
        self.on_cancel = false;
    }

    /// Whether A presses the button that leaves it.
    pub fn on_cancel(&self) -> bool {
        self.on_cancel
    }

    /// Move A to the other button.
    pub fn step(&mut self) {
        self.on_cancel = !self.on_cancel;
    }

    /// Take the question down; returns it.
    pub fn close(&mut self) -> Option<Ask> {
        self.ask.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A starts on the button that does it, a step moves it, and a new
    /// question starts it over.
    #[test]
    fn a_steps_between_the_buttons() {
        let mut confirm = Confirm::default();
        confirm.open(Ask::ClearHistory);
        assert!(!confirm.on_cancel());
        confirm.step();
        assert!(confirm.on_cancel());
        confirm.open(Ask::ClearHistory);
        assert!(!confirm.on_cancel());
    }
}
