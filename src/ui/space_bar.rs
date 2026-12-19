//! Rendering of a space bar ([`crate::overlay::space_bar`]): each space by its
//! number, then the `+` while there is room for one more.

use super::hub::NEW_TAB_ICON;
use super::panel::{self, BarItem, BarRoom};
use crate::overlay::space_bar::{SpaceStop, has_plus, space_label};
use egui_sdl2::egui;

/// A bar of `count` spaces and the `+` past them in `room`, `shown` lit;
/// returns the stop clicked.
pub(super) fn add_space_bar(
    ui: &mut egui::Ui,
    room: BarRoom,
    count: usize,
    shown: SpaceStop,
) -> Option<SpaceStop> {
    let labels: Vec<String> = (0..count).map(space_label).collect();
    let spaces = labels.iter().map(|label| BarItem {
        label,
        icon: None,
        mark: None,
    });
    let new = BarItem {
        label: "",
        icon: Some(NEW_TAB_ICON),
        mark: None,
    };
    let new = has_plus(count).then_some(new);
    let items: Vec<BarItem> = spaces.chain(new).collect();
    let clicked = panel::section_bar_of(ui, room, &items, shown.place(count))?;
    Some(SpaceStop::at(clicked, count))
}
