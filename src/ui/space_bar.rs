//! Rendering of a space bar ([`crate::overlay::space_bar`]): each space by its
//! mark.

use super::panel::{self, BarItem, BarRoom};
use crate::browser::MAX_SPACES;
use crate::config::SpaceStyle;
use egui_phosphor::bold;
use egui_sdl2::egui;

/// The glyph of what opens a tab in a new space: a column added on the right,
/// as spaces run left to right.
pub(super) const NEW_SPACE_ICON: &str = bold::COLUMNS_PLUS_RIGHT;

/// Each space's mark under [`SpaceStyle::Numbers`], by number.
const NUMBERED: [&str; MAX_SPACES] = [
    bold::NUMBER_CIRCLE_ONE,
    bold::NUMBER_CIRCLE_TWO,
    bold::NUMBER_CIRCLE_THREE,
    bold::NUMBER_CIRCLE_FOUR,
    bold::NUMBER_CIRCLE_FIVE,
    bold::NUMBER_CIRCLE_SIX,
    bold::NUMBER_CIRCLE_SEVEN,
    bold::NUMBER_CIRCLE_EIGHT,
    bold::NUMBER_CIRCLE_NINE,
];

/// A bar of `count` spaces marked in `style` in `room`, the one numbered
/// `shown` lit; returns the number of the space clicked.
pub(super) fn add_space_bar(
    ui: &mut egui::Ui,
    room: BarRoom,
    count: usize,
    shown: usize,
    style: SpaceStyle,
) -> Option<usize> {
    let items: Vec<BarItem> = (0..count)
        .map(|number| BarItem {
            label: "",
            icon: Some(space_glyph(number, style)),
            mark: None,
        })
        .collect();
    panel::section_bar_of(ui, room, &items, shown.min(count.saturating_sub(1)))
}

/// The mark of the space numbered `number`, below [`MAX_SPACES`], in `style`.
fn space_glyph(number: usize, style: SpaceStyle) -> &'static str {
    match style {
        SpaceStyle::Numbers => NUMBERED[number],
        SpaceStyle::Dots => bold::CIRCLE,
    }
}
