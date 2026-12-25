use serde::{Deserialize, Serialize};

/// Link hints' settings (`[link_hints]`): how they mark the page's clickable
/// elements.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LinkHintsConfig {
    /// Whether link-hint mode shows hint codes and routes the gamepad
    /// buttons as combo symbols. Off restores plain spatial hopping: the D-pad
    /// (and stick) hop the selection again and the buttons keep their normal
    /// meaning. See [`crate::overlay::hints`].
    pub codes: bool,
}

impl Default for LinkHintsConfig {
    fn default() -> Self {
        Self { codes: true }
    }
}
