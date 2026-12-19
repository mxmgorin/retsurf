//! Rendering of a space bar ([`crate::overlay::space_bar`]): each space by its
//! mark, then the `+` while there is room for one more.

use super::panel::{self, BarItem, BarRoom};
use crate::browser::MAX_SPACES;
use crate::config::SpaceStyle;
use crate::overlay::space_bar::{SpaceStop, has_plus};
use egui_phosphor::bold;
use egui_sdl2::egui;

/// The `+` that opens a tab in a new space.
pub(super) const NEW_SPACE_ICON: &str = bold::PLUS_CIRCLE;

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

/// A bar of `count` spaces marked in `style` and the `+` past them in `room`,
/// `shown` lit; returns the stop clicked.
pub(super) fn add_space_bar(
    ui: &mut egui::Ui,
    room: BarRoom,
    count: usize,
    shown: SpaceStop,
    style: SpaceStyle,
) -> Option<SpaceStop> {
    let spaces = (0..count).map(|number| BarItem {
        label: "",
        icon: Some(space_glyph(number, style)),
        mark: None,
    });
    let new = BarItem {
        label: "",
        icon: Some(NEW_SPACE_ICON),
        mark: None,
    };
    let new = has_plus(count).then_some(new);
    let items: Vec<BarItem> = spaces.chain(new).collect();
    let clicked = panel::section_bar_of(ui, room, &items, shown.place(count))?;
    Some(SpaceStop::at(clicked, count))
}

/// The mark of the space numbered `number`, below [`MAX_SPACES`], in `style`.
fn space_glyph(number: usize, style: SpaceStyle) -> &'static str {
    match style {
        SpaceStyle::Numbers => NUMBERED[number],
        SpaceStyle::Dots => bold::CIRCLE,
    }
}
