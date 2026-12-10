//! How the chrome is drawn apart from its colors: the face, the icons and the
//! shapes every widget takes from one [`Style`].

use egui_sdl2::egui;
use std::borrow::Cow;

/// How the chrome is drawn: a theme's half besides its colors.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub font: Font,
    pub icons: Icons,
    /// Each element's corner radius, as a share of the one it is designed with.
    pub corners: f32,
    pub frames: Frames,
    pub shadows: Shadows,
    pub selection: Selection,
    pub switch: Switch,
    pub logo: Logo,
    pub cursor: Cursor,
    pub page_icons: PageIconStyle,
    /// The edge drawers' fill opacity over the page.
    pub drawer_opacity: f32,
}

/// A style choice a theme file names by text.
pub(super) trait Named: Copy + 'static {
    /// Each variant with its name.
    const NAMES: &'static [(&'static str, Self)];
}

/// Declares a [`Named`] enum whose every variant carries its name.
macro_rules! named {
    ($(#[$meta:meta])* $name:ident {
        $($(#[$variant_meta:meta])* $variant:ident = $text:literal,)+
    }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$variant_meta])* $variant,)+
        }

        impl Named for $name {
            const NAMES: &'static [(&'static str, Self)] = &[$(($text, Self::$variant),)+];
        }
    };
}

named! {
    /// The text face.
    Font {
        /// IBM Plex Sans, set at any size.
        Plex = "plex",
        /// VGA text mode's 8x16 face: crisp only on its cell grid.
        Vga = "vga",
    }
}

/// The VGA face's cell height: it draws crisp only at whole multiples of it.
const VGA_CELL_H: f32 = 16.0;
/// One cell of the VGA face.
pub const VGA_CELL: egui::Vec2 = egui::vec2(VGA_CELL_H / 2.0, VGA_CELL_H);

impl Font {
    /// The grid the face draws crisp on, if it has one.
    pub fn cell(self) -> Option<egui::Vec2> {
        match self {
            Font::Plex => None,
            Font::Vga => Some(VGA_CELL),
        }
    }
}

named! {
    /// The icon set.
    Icons {
        /// Phosphor's outlines.
        Phosphor = "phosphor",
        /// Phosphor redrawn on the VGA cell grid.
        Pixel = "pixel",
    }
}

named! {
    /// The line boxing a surface.
    Frames {
        None = "none",
        /// The single-line frame VGA text mode draws.
        Single = "single",
    }
}

named! {
    /// What lifts a surface off what it covers.
    Shadows {
        /// Blurred shadows and hairline edges.
        Soft = "soft",
        /// A solid shadow a cell across, as text mode darkens the cells beside a window.
        Hard = "hard",
    }
}

named! {
    /// How a selection reads.
    Selection {
        /// A translucent accent wash ringed by the accent.
        Wash = "wash",
        /// A solid accent bar; what sits on it takes `on_accent`.
        Bar = "bar",
    }
}

/// How an on/off row shows its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Switch {
    /// A sliding toggle.
    Toggle,
    /// Text marks for on and off.
    Marks {
        on: Cow<'static, str>,
        off: Cow<'static, str>,
    },
}

named! {
    /// The pad cursor's shape.
    Cursor {
        /// A ring that clicks at its center.
        Disc = "disc",
        /// An arrow that clicks at its tip, in pixels with the pixel icons.
        Arrow = "arrow",
    }
}

named! {
    /// How the brand mark is drawn.
    Logo {
        /// The sun-and-waves artwork.
        Art = "art",
        /// The sun and the wordmark in pixels over pixel waves.
        Block = "block",
    }
}

named! {
    /// How page icons are drawn.
    PageIconStyle {
        /// In their own colors.
        Color = "color",
        /// As pixel art in the scheme's `border`, `muted`, `accent` and `ink`.
        Mono = "mono",
    }
}
