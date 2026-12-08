//! The intro: a few cards shown at a start, each setting something a first run
//! likely wants changed or naming something new. A card shows once: moving past
//! it, or finishing or skipping the intro, records its id in [`SEEN_FILE`], and a
//! start offers only the device's cards ([`steps`]) not recorded there. Rows edit
//! the live config through the settings rows of the same names, so a change shows
//! on the screen behind.

use crate::config::{self, AppConfig};
use crate::event::bindings::Action;
use crate::overlay::settings::{self, Settings};
use inputbind::{Pad, PadGesture};

/// One card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// Which pad this is, and whether its printed A arrives as B.
    Pad,
    /// How the browser and pages look.
    Look,
    /// The gestures that reach the rest of the browser.
    Controls,
}

impl Step {
    /// The settings rows the card edits, by label, top to bottom.
    pub fn rows(self) -> &'static [&'static str] {
        match self {
            Step::Pad => &["Gamepad layout"],
            Step::Look => &["Theme", "Color scheme", "Interface scale", "Page theme"],
            Step::Controls => &[],
        }
    }

    /// The card's id in [`SEEN_FILE`]; a card changed enough to show again takes
    /// a new one.
    pub fn id(self) -> &'static str {
        match self {
            Step::Pad => "pad",
            Step::Look => "look",
            Step::Controls => "controls",
        }
    }
}

/// The file in the data directory listing the ids of the cards seen, one a line.
const SEEN_FILE: &str = "intro";

/// The ids of the cards seen, as [`SEEN_FILE`] lists them; none when it is missing.
pub fn load_seen() -> Vec<String> {
    std::fs::read_to_string(format!("{}{SEEN_FILE}", config::data_dir()))
        .map(|text| {
            text.lines()
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Writes `seen` to [`SEEN_FILE`]; best-effort, as a failure only shows the cards again.
pub fn save_seen(seen: &[String]) {
    let text: String = seen.iter().map(|id| format!("{id}\n")).collect();
    let path = format!("{}{SEEN_FILE}", config::data_dir());
    if let Err(e) = crate::data::write_atomic(&path, &text) {
        log::warn!("intro: could not write {SEEN_FILE}: {e}");
    }
}

/// The actions the Controls card names, top to bottom; one without a gesture
/// is left out.
pub const SHORTCUTS: [Action; 5] = [
    Action::QuickTabs,
    Action::QuickAccess,
    Action::LinkHints,
    Action::Osk,
    Action::Address,
];

/// A gesture as the Controls card names it.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesture {
    Pad(PadGesture),
    /// As `bindings.toml` spells it.
    Key(String),
}

/// The cards a device gets: Pad where SDL reads its face buttons, Controls
/// where there are gestures to name.
pub fn steps(controller: bool, shortcuts: bool) -> Vec<Step> {
    let mut steps = Vec::with_capacity(3);
    if controller {
        steps.push(Step::Pad);
    }
    steps.push(Step::Look);
    if shortcuts {
        steps.push(Step::Controls);
    }
    steps
}

/// The gesture of `gestures` the Controls card names: a face button's tap
/// before another tap, a tap before a hold, a hold before a chord.
pub fn simplest(gestures: impl Iterator<Item = PadGesture>) -> Option<PadGesture> {
    gestures.min_by_key(|gesture| match gesture {
        PadGesture::Tap(pad) if is_face(*pad) => 0,
        PadGesture::Tap(_) => 1,
        PadGesture::Hold(_) => 2,
        PadGesture::Chord(..) => 3,
    })
}

fn is_face(pad: Pad) -> bool {
    matches!(pad, Pad::A | Pad::B | Pad::X | Pad::Y)
}

/// Whether a pad whose printed A arrives as `face` reads A/B and X/Y across;
/// `None` for a button that is neither A nor B.
pub fn swap_for(face: Pad) -> Option<bool> {
    match face {
        Pad::A => Some(false),
        Pad::B => Some(true),
        _ => None,
    }
}

/// The index of the settings row labelled `label`.
pub fn field_index(label: &str) -> usize {
    Settings::fields()
        .iter()
        .position(|field| field.label == label)
        .expect("Step::rows names settings rows; a test checks each")
}

/// Where a card change leaves the intro.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    /// On another card.
    Shown,
    /// Past either end: finished, or skipped from the first card.
    Done,
}

/// The intro's state; shown while it has cards.
#[derive(Default)]
pub struct Intro {
    steps: Vec<Step>,
    at: usize,
    /// The focused row of the card.
    row: usize,
    /// The rows' values as they read, refreshed by [`Self::refresh`].
    values: Vec<String>,
    /// Whether the Pad card got a face button other than A or B.
    missed: bool,
    /// What the Controls card names, read when the intro opened.
    pub shortcuts: Vec<(Gesture, Action)>,
    /// Whether the device has a pad, whose buttons the cards then name.
    pub pad: bool,
    /// The ids of the cards seen, ones no longer offered included.
    seen: Vec<String>,
    /// Whether no card had been seen when it opened.
    pub first_start: bool,
}

impl Intro {
    /// Open on the first of `steps` whose id is not in `seen`; stays closed when
    /// every one is.
    pub fn open(
        &mut self,
        mut steps: Vec<Step>,
        seen: Vec<String>,
        pad: bool,
        shortcuts: Vec<(Gesture, Action)>,
    ) {
        steps.retain(|step| !seen.iter().any(|id| id == step.id()));
        *self = Self {
            steps,
            pad,
            shortcuts,
            first_start: seen.is_empty(),
            seen,
            ..Self::default()
        };
    }

    /// Close it with every card it offered recorded as seen.
    pub fn finish(&mut self) {
        for step in std::mem::take(&mut self.steps) {
            self.mark_seen(step);
        }
    }

    /// The ids of the cards seen, to keep in [`SEEN_FILE`].
    pub fn seen(&self) -> &[String] {
        &self.seen
    }

    fn mark_seen(&mut self, step: Step) {
        if !self.seen.iter().any(|id| id == step.id()) {
            self.seen.push(step.id().to_string());
        }
    }

    pub fn visible(&self) -> bool {
        !self.steps.is_empty()
    }

    /// The card shown; `None` while closed.
    pub fn step(&self) -> Option<Step> {
        self.steps.get(self.at).copied()
    }

    /// The card shown and how many there are, counting from one.
    pub fn progress(&self) -> (usize, usize) {
        (self.at + 1, self.steps.len())
    }

    pub fn first(&self) -> bool {
        self.at == 0
    }

    pub fn last(&self) -> bool {
        self.at + 1 >= self.steps.len()
    }

    /// Move to the next card, or past the last; the card left counts as seen.
    pub fn next(&mut self) -> Turn {
        if let Some(step) = self.step() {
            self.mark_seen(step);
        }
        self.turn(self.at + 1)
    }

    /// Move to the previous card, or past the first.
    pub fn back(&mut self) -> Turn {
        match self.at.checked_sub(1) {
            Some(at) => self.turn(at),
            None => Turn::Done,
        }
    }

    fn turn(&mut self, at: usize) -> Turn {
        if at >= self.steps.len() {
            return Turn::Done;
        }
        (self.at, self.row, self.missed) = (at, 0, false);
        Turn::Shown
    }

    /// The card's rows, by settings label.
    pub fn rows(&self) -> &'static [&'static str] {
        self.step().map_or(&[], Step::rows)
    }

    /// The focused row.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The focused row's settings label; `None` on a card without rows.
    pub fn field(&self) -> Option<&'static str> {
        self.rows().get(self.row).copied()
    }

    pub fn select(&mut self, row: usize) {
        if row < self.rows().len() {
            self.row = row;
        }
    }

    /// Move the focus `dy` rows, stopping at either end.
    pub fn move_sel(&mut self, dy: i32) {
        let last = self.rows().len().saturating_sub(1) as i32;
        self.row = (self.row as i32 + dy).clamp(0, last) as usize;
    }

    /// Re-read the card's values from `config`.
    pub fn refresh(&mut self, config: &AppConfig) {
        self.values = self
            .rows()
            .iter()
            .map(|label| settings::value_of(&Settings::fields()[field_index(label)].kind, config))
            .collect();
    }

    /// Row `row`'s value as of the last [`Self::refresh`].
    pub fn value(&self, row: usize) -> &str {
        self.values.get(row).map_or("", String::as_str)
    }

    /// Whether a press of `pad` answers the Pad card, read before any swap.
    pub fn takes_face(&self, pad: Pad) -> bool {
        self.step() == Some(Step::Pad) && is_face(pad)
    }

    pub fn miss(&mut self) {
        self.missed = true;
    }

    pub fn missed(&self) -> bool {
        self.missed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(steps: Vec<Step>) -> Intro {
        seen_before(steps, &[])
    }

    fn seen_before(steps: Vec<Step>, seen: &[&str]) -> Intro {
        let mut intro = Intro::default();
        let seen = seen.iter().map(|id| id.to_string()).collect();
        intro.open(steps, seen, true, vec![]);
        intro
    }

    #[test]
    fn a_start_offers_only_the_cards_not_seen() {
        let intro = seen_before(vec![Step::Pad, Step::Look, Step::Controls], &["look"]);
        assert_eq!(intro.steps, [Step::Pad, Step::Controls]);
        assert!(!intro.first_start);
        assert!(opened(vec![Step::Look]).first_start);
        assert!(!seen_before(vec![Step::Look], &["look"]).visible());
    }

    #[test]
    fn next_records_the_card_left_and_finish_every_card_offered() {
        let mut intro = seen_before(vec![Step::Pad, Step::Look, Step::Controls], &["gone"]);
        assert_eq!(intro.next(), Turn::Shown);
        assert_eq!(intro.seen(), ["gone", "pad"]);
        intro.finish();
        assert!(!intro.visible());
        assert_eq!(intro.seen(), ["gone", "pad", "look", "controls"]);
    }

    #[test]
    fn every_row_is_a_settings_row() {
        for step in [Step::Pad, Step::Look, Step::Controls] {
            for label in step.rows() {
                let named = Settings::fields().iter().filter(|f| f.label == *label);
                assert_eq!(named.count(), 1, "{label}");
            }
        }
    }

    #[test]
    fn a_device_gets_the_cards_it_has_something_for() {
        use Step::*;
        assert_eq!(steps(true, true), [Pad, Look, Controls]);
        assert_eq!(steps(false, true), [Look, Controls]);
        assert_eq!(steps(false, false), [Look]);
    }

    #[test]
    fn printed_a_as_b_swaps_and_x_or_y_answers_nothing() {
        assert_eq!(swap_for(Pad::A), Some(false));
        assert_eq!(swap_for(Pad::B), Some(true));
        assert_eq!(swap_for(Pad::X), None);
        assert_eq!(swap_for(Pad::Y), None);
    }

    #[test]
    fn the_card_names_the_simplest_gesture() {
        use PadGesture::*;
        let named = |gestures: &[PadGesture]| simplest(gestures.iter().copied());
        assert_eq!(named(&[Tap(Pad::L3), Tap(Pad::Y)]), Some(Tap(Pad::Y)));
        assert_eq!(
            named(&[Chord(Pad::Start, Pad::L1), Hold(Pad::X)]),
            Some(Hold(Pad::X))
        );
        assert_eq!(named(&[]), None);
    }

    #[test]
    fn back_from_the_first_card_and_next_from_the_last_are_done() {
        let mut intro = opened(vec![Step::Look, Step::Controls]);
        assert_eq!(intro.back(), Turn::Done);
        assert_eq!(intro.next(), Turn::Shown);
        assert_eq!(intro.step(), Some(Step::Controls));
        assert_eq!(intro.next(), Turn::Done);
        assert_eq!(intro.back(), Turn::Shown);
        assert_eq!(intro.step(), Some(Step::Look));
    }

    #[test]
    fn a_new_card_focuses_its_first_row_and_forgets_a_miss() {
        let mut intro = opened(vec![Step::Pad, Step::Look]);
        intro.miss();
        assert_eq!(intro.next(), Turn::Shown);
        intro.move_sel(9);
        assert_eq!(intro.field(), Some("Page theme"));
        assert_eq!(intro.back(), Turn::Shown);
        assert_eq!(intro.field(), Some("Gamepad layout"));
        assert!(!intro.missed());
    }

    #[test]
    fn only_the_pad_card_takes_face_buttons() {
        let mut intro = opened(vec![Step::Pad, Step::Look]);
        assert!(intro.takes_face(Pad::B));
        assert!(!intro.takes_face(Pad::Start));
        intro.next();
        assert!(!intro.takes_face(Pad::A));
    }
}
