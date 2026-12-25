use crate::config::token_enum::token_enum;
use serde::{Deserialize, Serialize};

pub use colors::HintColors;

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
    /// What marks each hint's element on the page.
    pub targets: HintTargets,
    /// What colors the hint codes take.
    pub colors: HintColors,
}

impl Default for LinkHintsConfig {
    fn default() -> Self {
        Self {
            codes: true,
            targets: HintTargets::default(),
            colors: HintColors::default(),
        }
    }
}

token_enum! {
    /// What marks a link hint's element; the selected one is outlined as well.
    pub enum HintTargets {
        default Wash;
        /// A tint of the accent over it.
        Wash => "wash", "Wash",
        /// An outline around it.
        Frame => "frame", "Frame",
        /// Nothing: only the selected one is marked.
        None => "none", "None",
    }
}

// Own module: a file holds one `token_enum!`, whose tests take a fixed name.
mod colors {
    use crate::config::token_enum::token_enum;

    token_enum! {
        /// The colors a hint code is drawn in; the selected hint's is the accent.
        pub enum HintColors {
            default Accent;
            /// The theme's accent.
            Accent => "accent", "Accent",
            /// Its element's own: the page's text over the page's ground, or
            /// the accent where those read poorly together.
            Page => "page", "Page",
        }
    }
}
