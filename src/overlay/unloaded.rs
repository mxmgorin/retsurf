//! The card over a tab whose page was unloaded to free memory (see
//! [`crate::browser::pages::unloaded`]): shown while the shown tab is on a
//! placeholder, it names the page and offers to load it again, open the memory
//! settings or close the tab. [`crate::ui::unloaded`] draws it.

use crate::browser::Unloaded;

/// A button on the card.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Choice {
    /// Load the page again in the tab.
    #[default]
    TryAgain,
    /// Open the settings on the memory rows.
    Settings,
    /// Close the tab.
    Close,
}

/// The card's buttons, left to right.
pub const CHOICES: [Choice; 3] = [Choice::TryAgain, Choice::Settings, Choice::Close];

/// The card's state: the page the shown tab's placeholder stands for, and
/// which button A presses.
#[derive(Default)]
pub struct UnloadedCard {
    page: Option<Unloaded>,
    focus: Choice,
}

impl UnloadedCard {
    /// Follow the shown tab's placeholder, `None` off one; a new page starts on
    /// the first button. Returns whether the card changed.
    pub fn sync(&mut self, page: Option<Unloaded>) -> bool {
        if page == self.page {
            return false;
        }
        self.page = page;
        self.focus = Choice::default();
        true
    }

    pub fn visible(&self) -> bool {
        self.page.is_some()
    }

    /// The page the shown tab's placeholder stands for.
    pub fn page(&self) -> Option<&Unloaded> {
        self.page.as_ref()
    }

    /// The button A presses.
    pub fn selected(&self) -> Choice {
        self.focus
    }

    pub fn focus(&mut self, choice: Choice) {
        self.focus = choice;
    }

    /// Move the focus `dx` buttons along, past either end to the other.
    pub fn move_sel(&mut self, dx: i32) {
        let at = CHOICES.iter().position(|&c| c == self.focus).unwrap_or(0);
        self.focus = CHOICES[crate::data::list::wrap(at, dx, CHOICES.len())];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::UnloadReason;

    fn page(url: &str) -> Unloaded {
        Unloaded {
            url: url.to_string(),
            title: String::new(),
            reason: UnloadReason::Pressure,
        }
    }

    #[test]
    fn a_new_page_starts_on_the_first_button() {
        let mut card = UnloadedCard::default();
        assert!(card.sync(Some(page("https://a.test/"))));
        card.move_sel(1);
        assert!(!card.sync(Some(page("https://a.test/"))));
        assert_eq!(card.selected(), Choice::Settings);
        assert!(card.sync(Some(page("https://b.test/"))));
        assert_eq!(card.selected(), Choice::TryAgain);
        assert!(card.sync(None));
        assert!(!card.visible());
    }

    #[test]
    fn the_focus_wraps() {
        let mut card = UnloadedCard::default();
        card.move_sel(-1);
        assert_eq!(card.selected(), Choice::Close);
        card.move_sel(1);
        assert_eq!(card.selected(), Choice::TryAgain);
    }
}
