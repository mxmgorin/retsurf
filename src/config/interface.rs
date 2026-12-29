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
    /// Corner rounding over the theme's.
    pub corners: CornerMode,
    /// How a selection reads, over the theme's.
    pub selection: SelectionMode,
    /// The pad cursor's shape, over the theme's.
    pub cursor: CursorMode,
    /// The drawers' opacity over the page, over the theme's.
    pub drawer_opacity: DrawerOpacity,
    /// Site icons on tabs, bookmarks, history and Home: off, or drawn as the
    /// theme draws them or in a style of their own. Servo fetches them either
    /// way; shown, a 32 px copy is kept per tab and per host.
    pub page_icons: PageIconMode,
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
    /// On a device with a pad, name what its buttons do at the foot of the Hub,
    /// the settings, the Home and the edge drawers, the shoulders beside the
    /// section bars and the buttons on cards.
    pub button_hints: bool,
    /// How the tabs screen shows the open tabs: rows, or cards with a picture of each
    /// page, kept from when it was last on screen.
    pub tab_layout: TabLayout,
    /// How the space bars mark each space.
    pub space_style: SpaceStyle,
}

impl Default for InterfaceConfig {
    fn default() -> Self {
        Self {
            scale: 1.0,
            theme: crate::ui::theme::DEFAULT.to_string(),
            color_scheme: crate::ui::theme::DEFAULT_SCHEME.to_string(),
            corners: CornerMode::Theme,
            selection: SelectionMode::Theme,
            cursor: CursorMode::Theme,
            drawer_opacity: DrawerOpacity::Theme,
            page_icons: PageIconMode::Theme,
            cursor_linger_ms: 1500,
            toolbar_position: ToolbarPosition::Top,
            toolbar_autohide: false,
            button_hints: true,
            tab_layout: TabLayout::List,
            space_style: SpaceStyle::Numbers,
        }
    }
}

pub use corner_mode::CornerMode;
pub use cursor_mode::CursorMode;
pub use page_icon_mode::PageIconMode;
pub use selection_mode::SelectionMode;
pub use space_style::SpaceStyle;
pub use tab_layout::TabLayout;

/// The drawers' opacity: the theme's, or its own share of full. Written as
/// [`Self::THEME`] or the share; any other value reads as the theme's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DrawerOpacity {
    #[default]
    Theme,
    Share(f32),
}

impl DrawerOpacity {
    /// [`DrawerOpacity::Theme`] as the file spells it.
    pub const THEME: &str = "theme";

    /// The share this puts over the theme's; `None` keeps the theme's.
    pub fn share(self) -> Option<f32> {
        match self {
            Self::Theme => None,
            Self::Share(share) => Some(share),
        }
    }
}

impl Serialize for DrawerOpacity {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Theme => s.serialize_str(Self::THEME),
            Self::Share(share) => s.serialize_f32(*share),
        }
    }
}

impl<'de> Deserialize<'de> for DrawerOpacity {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match toml::Value::deserialize(d)? {
            toml::Value::Float(share) => Self::Share(share as f32),
            toml::Value::Integer(share) => Self::Share(share as f32),
            _ => Self::Theme,
        })
    }
}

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

mod corner_mode {
    use crate::config::token_enum::token_enum;

    token_enum! {
        /// Corner rounding: the theme's, square, or as each element is designed.
        /// An unknown value falls back to `Theme`.
        pub enum CornerMode {
            default Theme;
            Theme => "theme", "Theme",
            Square => "square", "Square",
            Round => "round", "Round",
        }
    }

    impl CornerMode {
        /// The share of the designed radius this puts over the theme's; `None`
        /// keeps the theme's.
        pub fn share(self) -> Option<f32> {
            match self {
                Self::Theme => None,
                Self::Square => Some(0.0),
                Self::Round => Some(1.0),
            }
        }
    }
}

mod selection_mode {
    use crate::config::token_enum::token_enum;
    use crate::ui::theme::Selection;

    token_enum! {
        /// How a selection reads: the theme's, or one of its own. An unknown
        /// value falls back to `Theme`.
        pub enum SelectionMode {
            default Theme;
            Theme => "theme", "Theme",
            /// Tinted and outlined.
            Wash => "wash", "Wash",
            /// A solid bar.
            Bar => "bar", "Bar",
        }
    }

    impl SelectionMode {
        /// The selection this puts over the theme's; `None` keeps the theme's.
        pub fn style(self) -> Option<Selection> {
            match self {
                Self::Theme => None,
                Self::Wash => Some(Selection::Wash),
                Self::Bar => Some(Selection::Bar),
            }
        }
    }

    impl From<Selection> for SelectionMode {
        fn from(selection: Selection) -> Self {
            match selection {
                Selection::Wash => Self::Wash,
                Selection::Bar => Self::Bar,
            }
        }
    }
}

mod cursor_mode {
    use crate::config::token_enum::token_enum;
    use crate::ui::theme::Cursor;

    token_enum! {
        /// The pad cursor's shape: the theme's, or one of its own. An unknown
        /// value falls back to `Theme`.
        pub enum CursorMode {
            default Theme;
            Theme => "theme", "Theme",
            /// Clicks at its center.
            Ring => "ring", "Ring",
            /// Clicks at its tip.
            Arrow => "arrow", "Arrow",
        }
    }

    impl CursorMode {
        /// The shape this puts over the theme's; `None` keeps the theme's.
        pub fn style(self) -> Option<Cursor> {
            match self {
                Self::Theme => None,
                Self::Ring => Some(Cursor::Ring),
                Self::Arrow => Some(Cursor::Arrow),
            }
        }
    }

    impl From<Cursor> for CursorMode {
        fn from(cursor: Cursor) -> Self {
            match cursor {
                Cursor::Ring => Self::Ring,
                Cursor::Arrow => Self::Arrow,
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

mod space_style {
    use crate::config::token_enum::token_enum;

    token_enum! {
        /// How a space bar marks each space. Serializes to its lowercase name in
        /// TOML; an unknown value falls back to `Numbers`.
        pub enum SpaceStyle {
            default Numbers;
            /// Its number in a circle (the default).
            Numbers => "numbers", "Numbers",
            /// A dot.
            Dots => "dots", "Dots",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawer_opacity_reads_the_theme_word_or_a_share() {
        let read = |text: &str| {
            toml::from_str::<InterfaceConfig>(text)
                .expect("one bad key keeps the parse")
                .drawer_opacity
        };
        assert_eq!(read("drawer_opacity = \"theme\""), DrawerOpacity::Theme);
        assert_eq!(read("drawer_opacity = 0.8"), DrawerOpacity::Share(0.8));
        assert_eq!(read("drawer_opacity = 1"), DrawerOpacity::Share(1.0));
        assert_eq!(read("drawer_opacity = true"), DrawerOpacity::Theme);
        for opacity in [DrawerOpacity::Theme, DrawerOpacity::Share(0.7)] {
            let config = InterfaceConfig {
                drawer_opacity: opacity,
                ..InterfaceConfig::default()
            };
            let text = toml::to_string(&config).expect("serializes");
            assert_eq!(read(&text), opacity, "{text}");
        }
    }
}
