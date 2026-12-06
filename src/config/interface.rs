use crate::config::token_enum::token_enum;
use serde::{Deserialize, Serialize};

/// The browser's own chrome (`[interface]` in the config): its scale, the
/// toolbar and cursor-visibility timing.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InterfaceConfig {
    /// UI zoom over the scale the panel's own size asks for, so one setting means
    /// the same thing on a handheld and on a desktop window. The page follows it.
    pub scale: f32,
    /// How the chrome is drawn: Home, the toolbar and every overlay. A built-in's
    /// id or a `themes/<id>.toml` in the data dir.
    pub theme: String,
    /// The theme's colors: the id of one of its color schemes.
    pub color_scheme: String,
    /// How long the virtual cursor stays visible after the last movement, in ms.
    /// It hides when idle (nothing to hover) but lingers so you can see where it
    /// landed before clicking.
    pub cursor_linger_ms: u64,
    /// Which edge the toolbar (address bar + nav buttons) sits on.
    pub toolbar_position: ToolbarPosition,
    /// Hide the toolbar while scrolling down, reveal it on scrolling up. Floats
    /// over the page on either edge: a strip that came and went would resize the
    /// web view, reflowing the page mid-scroll.
    pub toolbar_autohide: bool,
    /// Site icons on tabs, bookmarks, history and Home: off, or drawn as the
    /// theme draws them or in a style of their own. Servo fetches them either
    /// way; shown, a 32 px copy is kept per tab and per host.
    pub page_icons: PageIconMode,
    /// Name what the buttons do at the foot of the Hub, the settings, the
    /// Home and the edge drawers, and the shoulders beside its filters.
    pub button_hints: bool,
    /// How the Hub shows the open tabs: rows, or cards with a picture of each
    /// page, kept from when it was last on screen.
    pub tab_layout: TabLayout,
}

impl Default for InterfaceConfig {
    fn default() -> Self {
        Self {
            scale: 1.0,
            theme: crate::ui::theme::DEFAULT.to_string(),
            color_scheme: crate::ui::theme::DEFAULT_SCHEME.to_string(),
            cursor_linger_ms: 1500,
            toolbar_position: ToolbarPosition::Top,
            toolbar_autohide: false,
            page_icons: PageIconMode::Theme,
            button_hints: true,
            tab_layout: TabLayout::List,
        }
    }
}

pub use page_icon_mode::PageIconMode;
pub use tab_layout::TabLayout;

// Own modules: a file holds one `token_enum!`, whose tests take a fixed name.
mod page_icon_mode {
    use crate::config::token_enum::token_enum;
    use crate::ui::theme::PageIconStyle;

    token_enum! {
        /// Whether page icons show, and in which style. An unknown value falls
        /// back to `Theme`.
        pub enum PageIconMode {
            default Theme;
            Off => "off", "Off",
            /// In the theme's style.
            Theme => "theme", "Theme",
            Color => "color", "Color",
            Mono => "mono", "Mono",
        }
    }

    impl PageIconMode {
        /// Whether icons show at all.
        pub fn shown(self) -> bool {
            self != Self::Off
        }

        /// The style this mode puts over the theme's; `None` keeps the theme's.
        pub fn style(self) -> Option<PageIconStyle> {
            match self {
                Self::Color => Some(PageIconStyle::Color),
                Self::Mono => Some(PageIconStyle::Mono),
                Self::Off | Self::Theme => None,
            }
        }
    }

    impl From<PageIconStyle> for PageIconMode {
        fn from(style: PageIconStyle) -> Self {
            match style {
                PageIconStyle::Color => Self::Color,
                PageIconStyle::Mono => Self::Mono,
            }
        }
    }
}

mod tab_layout {
    use crate::config::token_enum::token_enum;

    token_enum! {
        /// How the Hub shows the open tabs. Serializes to its lowercase name in
        /// TOML; an unknown value falls back to `List`.
        pub enum TabLayout {
            default List;
            /// A row per tab (the default).
            List => "list", "List",
            /// A card per tab with a picture of its page.
            Grid => "grid", "Grid",
        }
    }
}

token_enum! {
    /// Which window edge the toolbar sits on. Serializes to `"top"` / `"bottom"`
    /// in TOML; an unknown value falls back to `Top`.
    pub enum ToolbarPosition {
        default Top;
        /// At the top of the window, above the page (the default).
        Top => "top", "Top",
        /// At the bottom of the window, below the page — handy when the device's
        /// face buttons sit low and a top bar is a reach.
        Bottom => "bottom", "Bottom",
    }
}
