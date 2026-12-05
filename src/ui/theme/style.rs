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
    /// The edge drawers' fill opacity over the page.
    pub drawer_opacity: f32,
}

/// The text face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// IBM Plex Sans, set at any size.
    Plex,
    /// VGA text mode's 8x16 face: crisp only on its cell grid.
    Vga,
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

/// The icon set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icons {
    /// Phosphor's outlines.
    Phosphor,
    /// Phosphor redrawn on the VGA cell grid.
    Pixel,
}

/// The line boxing a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frames {
    None,
    /// The single-line frame VGA text mode draws.
    Single,
}

/// What lifts a surface off what it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shadows {
    /// Blurred shadows and hairline edges.
    Soft,
    /// A solid shadow a cell across, as text mode darkens the cells beside a window.
    Hard,
}

/// How a selection reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    /// A translucent accent wash ringed by the accent.
    Wash,
    /// A solid accent bar; what sits on it takes `on_accent`.
    Bar,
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

/// How the brand mark is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logo {
    /// The sun-and-waves artwork.
    Art,
    /// The wordmark in block characters over a pixel horizon.
    Block,
}

/// Rounded panels in a proportional face.
pub const MODERN: Style = Style {
    font: Font::Plex,
    icons: Icons::Phosphor,
    corners: 1.0,
    frames: Frames::None,
    shadows: Shadows::Soft,
    selection: Selection::Wash,
    switch: Switch::Toggle,
    logo: Logo::Art,
    // Enough to read rows over any page.
    drawer_opacity: 0.92,
};

/// DOS text mode: the VGA face, box-line frames, a solid selection bar.
pub const RETRO: Style = Style {
    font: Font::Vga,
    icons: Icons::Pixel,
    corners: 0.0,
    frames: Frames::Single,
    shadows: Shadows::Hard,
    selection: Selection::Bar,
    switch: Switch::Marks {
        on: Cow::Borrowed("[x]"),
        off: Cow::Borrowed("[ ]"),
    },
    logo: Logo::Block,
    drawer_opacity: 1.0,
};
