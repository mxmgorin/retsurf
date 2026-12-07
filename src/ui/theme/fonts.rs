//! The chrome's faces on an egui context: the style's text face, the icon
//! fonts in both weights, and the text sizes its cell grid allows.

use super::{style, text_size, Font, Icons};
use egui_phosphor::Variant;
use egui_sdl2::egui;

/// The Phosphor weight the chrome icons are drawn in. Bold holds up at the icon
/// sizes a handheld runs; the lighter weights wash out under 20px.
const ICON_VARIANT: Variant = Variant::Bold;

/// Family holding Phosphor's filled weight (see [`icon_fill`]). A named family,
/// not another fallback in `Proportional`: both weights map a glyph to the same
/// code point, so the solid one would shadow the outlined one.
const FILL_FAMILY: &str = "phosphor-fill";

/// The UI's text face. It leads the proportional family, so its metrics set
/// the rows; it maps U+ECE0, so Phosphor's `DOT_OUTLINE` would draw as its
/// glyph instead.
const UI_FONT: &str = "IBMPlexSans-Regular";

/// VGA text mode's face; see [`Font::Vga`].
const VGA_FONT: &str = "PxPlus-IBM-VGA-8x16";

/// retsurf's own icons on Phosphor's metrics, from `tools/brand-icons.py`.
const BRAND_ICONS: &str = "RetsurfIcons";

/// The code points of [`BRAND_ICONS`]' glyphs, set like Phosphor's constants.
pub mod brand_icons {
    /// The logo's striped sun.
    pub const SUN: &str = "\u{F0000}";
    /// The logo's sun in outline, setting over the sea's bands.
    pub const SUNSET: &str = "\u{F0001}";
}

/// The pixel icons, outlined and filled: Phosphor on the VGA face's cell
/// grid, from `tools/pixel-icons.py`.
const PIXEL_ICONS: &str = "PhosphorPixel-Bold";
const PIXEL_ICONS_FILL: &str = "PhosphorPixel-Fill";

/// Icon size for buttons and rows. Phosphor draws its artwork inset in the em
/// box, so an icon needs a few points over the body text to match it optically.
pub const ICON_SIZE: f32 = 15.0;

/// Install the style's faces, the icon fonts and the text sizes on `ctx`.
pub(super) fn install(ctx: &egui::Context) {
    let style = style();
    let (face, bytes): (&str, &'static [u8]) = match style.font {
        Font::Vga => (
            VGA_FONT,
            include_bytes!("../../../resources/fonts/PxPlus_IBM_VGA_8x16.ttf"),
        ),
        Font::Plex => (
            UI_FONT,
            include_bytes!("../../../resources/fonts/IBMPlexSans-Regular.ttf"),
        ),
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert(face.to_owned(), egui::FontData::from_static(bytes).into());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, face.to_owned());
    // A face on a cell grid is a monospace one.
    if style.font.cell().is_some() {
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, face.to_owned());
    }
    // `add_to_fonts` puts Phosphor *second*: the UI face keeps the family's
    // metrics, and Phosphor still wins the private-use range the emoji faces map.
    egui_phosphor::add_to_fonts(&mut fonts, ICON_VARIANT);
    fonts.font_data.insert(
        BRAND_ICONS.to_owned(),
        egui::FontData::from_static(include_bytes!("../../../resources/fonts/RetsurfIcons.ttf"))
            .into(),
    );
    // Right after Phosphor, whose code points it leaves alone.
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(2, BRAND_ICONS.to_owned());
    fonts
        .font_data
        .insert(FILL_FAMILY.to_owned(), Variant::Fill.font_data().into());
    // The UI face leads this family too, so a filled icon lays out identically
    // to the outlined one it swaps with.
    let mut fill = vec![face.to_owned(), FILL_FAMILY.to_owned()];
    if style.icons == Icons::Pixel {
        for (name, bytes) in [
            (
                PIXEL_ICONS,
                &include_bytes!("../../../resources/fonts/PhosphorPixel-Bold.ttf")[..],
            ),
            (
                PIXEL_ICONS_FILL,
                &include_bytes!("../../../resources/fonts/PhosphorPixel-Fill.ttf")[..],
            ),
        ] {
            fonts
                .font_data
                .insert(name.to_owned(), egui::FontData::from_static(bytes).into());
        }
        // Ahead of Phosphor, which still draws an icon they lack.
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(1, PIXEL_ICONS.to_owned());
        fill.insert(1, PIXEL_ICONS_FILL.to_owned());
    }
    fonts
        .families
        .insert(egui::FontFamily::Name(FILL_FAMILY.into()), fill);
    ctx.set_fonts(fonts);
    let defaults = egui::Style::default().text_styles;
    ctx.all_styles_mut(|egui_style| {
        for (text_style, font) in egui_style.text_styles.iter_mut() {
            if let Some(default) = defaults.get(text_style) {
                font.size = text_size(default.size);
            }
        }
    });
}

/// An icon glyph (one of [`egui_phosphor::bold`]'s constants) as widget text at
/// [`ICON_SIZE`]. Callers add color like any other [`egui::RichText`].
pub fn icon(glyph: &str) -> egui::RichText {
    egui::RichText::new(glyph).size(text_size(ICON_SIZE))
}

/// The filled counterpart of [`icon`], for the "on" half of a pair (a saved
/// bookmark against an unsaved one). Takes an [`egui_phosphor::fill`] constant.
pub fn icon_fill(glyph: &str) -> egui::RichText {
    egui::RichText::new(glyph)
        .size(text_size(ICON_SIZE))
        .family(egui::FontFamily::Name(FILL_FAMILY.into()))
}
