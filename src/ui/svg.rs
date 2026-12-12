//! A bundled SVG drawn at one logical height, rasterized for the current pixel
//! density on first use and again only when the density or the palette changes.
//! Its brand colors follow the palette (see [`recolor`]).

use super::theme::{self, Palette};
use egui_sdl2::egui;

/// An SVG and the texture it last rasterized to.
pub(super) struct SvgTexture {
    /// The egui texture name, also the log's name for the image.
    name: &'static str,
    svg: &'static [u8],
    /// Drawn height (logical px); the width follows the SVG's aspect.
    height: f32,
    /// The diameter of its `id="sun"` group in the SVG's units, for the palette to
    /// move; `None` keeps the sun where it is drawn.
    sun_diameter: Option<f32>,
    /// The texture, and the pixel density and palette it was drawn for.
    texture: Option<(f32, &'static Palette, egui::TextureHandle)>,
    /// The SVG would not rasterize; not retried every frame.
    failed: bool,
}

impl SvgTexture {
    pub const fn new(
        name: &'static str,
        svg: &'static [u8],
        height: f32,
        sun_diameter: Option<f32>,
    ) -> Self {
        Self {
            name,
            svg,
            height,
            sun_diameter,
            texture: None,
            failed: false,
        }
    }

    /// The texture for `ctx`'s pixel density; `None` when the SVG does not rasterize.
    pub fn texture(&mut self, ctx: &egui::Context) -> Option<&egui::TextureHandle> {
        let ppp = ctx.pixels_per_point();
        let palette = theme::palette();
        if self.failed {
            return None;
        }
        let stale =
            |(at, drawn, _): &(f32, &Palette, _)| *at != ppp || !std::ptr::eq(*drawn, palette);
        if self.texture.as_ref().is_none_or(stale) {
            let svg = recolor(self.svg, self.sun_diameter);
            let Some(image) = rasterize(&svg, (self.height * ppp).round() as u32) else {
                log::warn!("{}: the SVG did not rasterize", self.name);
                self.failed = true;
                return None;
            };
            let texture = ctx.load_texture(self.name, image, egui::TextureOptions::LINEAR);
            self.texture = Some((ppp, palette, texture));
        }
        self.texture.as_ref().map(|(_, _, t)| t)
    }
}

/// `svg` at `height` px, its width to the SVG's aspect.
fn rasterize(svg: &[u8], height: u32) -> Option<egui::ColorImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let scale = height as f32 / size.height();
    let width = (size.width() * scale).round() as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(egui::ColorImage::from_rgba_premultiplied(
        [width as usize, height as usize],
        pixmap.data(),
    ))
}

/// The brand colors the bundled brand SVGs are drawn in, as lowercase `#rrggbb`.
mod drawn {
    use egui_sdl2::egui::Color32;
    pub const BACKGROUND: Color32 = Color32::from_rgb(0x0d, 0x19, 0x1e);
    pub const INK: Color32 = Color32::from_rgb(0xf0, 0xec, 0xe5);
    pub const ACCENT: Color32 = Color32::from_rgb(0x20, 0xcc, 0xb1);
    pub const WARM: Color32 = Color32::from_rgb(0xf4, 0x81, 0x35);
    pub const FAR_WAVE: Color32 = Color32::from_rgb(0x01, 0x5b, 0x57);
    pub const SUN_TOP: Color32 = Color32::from_rgb(0xf9, 0xc6, 0x47);
    pub const SUN_BOTTOM: Color32 = Color32::from_rgb(0xa8, 0x37, 0x2a);
    pub const MID_WAVE: Color32 = Color32::from_rgb(0x0b, 0x8f, 0x80);
    /// The mascot, in a light theme's plastic: apart from the colors above, so it
    /// recolors on its own.
    pub const MASCOT: Color32 = Color32::from_rgb(0xdc, 0xd6, 0xc8);
    pub const MASCOT_LINE: Color32 = Color32::from_rgb(0x8c, 0x87, 0x7b);
    pub const MASCOT_SCREEN: Color32 = Color32::from_rgb(0x4d, 0x53, 0x63);
    pub const MASCOT_FACE: Color32 = Color32::from_rgb(0x5c, 0xe1, 0xcc);
}

/// `svg` with each of its drawn brand colors swapped for the palette in force's,
/// and its sun, of `sun_diameter` in the SVG's units, moved by the palette's drop.
/// The sun is the group with `id="sun"` and a `translate(x y)` first in its transform.
fn recolor(svg: &[u8], sun_diameter: Option<f32>) -> std::borrow::Cow<'_, [u8]> {
    let p = theme::palette();
    let swaps = [
        (drawn::BACKGROUND, p.background),
        (drawn::INK, p.ink),
        (drawn::ACCENT, p.accent),
        (drawn::WARM, p.brand.warm),
        (drawn::FAR_WAVE, p.brand.far_wave),
        (drawn::SUN_TOP, p.brand.sun_top),
        (drawn::SUN_BOTTOM, p.brand.sun_bottom),
        (drawn::MID_WAVE, p.brand.mid_wave),
        (drawn::MASCOT, p.brand.mascot),
        (drawn::MASCOT_LINE, p.brand.mascot_line),
        (drawn::MASCOT_SCREEN, p.brand.mascot_screen),
        (drawn::MASCOT_FACE, p.brand.mascot_face),
    ];
    if p.brand.sun_drop == 0.0 && swaps.iter().all(|(from, to)| from == to) {
        return std::borrow::Cow::Borrowed(svg);
    }
    let svg = match sun_diameter {
        Some(d) if p.brand.sun_drop != 0.0 => {
            std::borrow::Cow::Owned(drop_sun(svg, p.brand.sun_drop * d))
        }
        _ => std::borrow::Cow::Borrowed(svg),
    };
    let swaps = swaps.map(|(from, to)| (hex(from), hex(to)));
    // One pass, so a color swapped in is never swapped again.
    let mut out = Vec::with_capacity(svg.len());
    let mut rest: &[u8] = &svg;
    while let Some(at) = rest.iter().position(|&b| b == b'#') {
        out.extend_from_slice(&rest[..at]);
        rest = &rest[at..];
        match swaps
            .iter()
            .find(|(from, _)| rest.starts_with(from.as_bytes()))
        {
            Some((from, to)) => {
                out.extend_from_slice(to.as_bytes());
                rest = &rest[from.len()..];
            }
            None => {
                out.push(b'#');
                rest = &rest[1..];
            }
        }
    }
    out.extend_from_slice(rest);
    std::borrow::Cow::Owned(out)
}

/// `svg` with the sun group's translation moved down by `dy`; unchanged without one.
fn drop_sun(svg: &[u8], dy: f32) -> Vec<u8> {
    const MARK: &str = r#"id="sun" transform="translate("#;
    let text = String::from_utf8_lossy(svg);
    let Some(at) = text.find(MARK).map(|i| i + MARK.len()) else {
        return svg.to_vec();
    };
    let Some(len) = text[at..].find(')') else {
        return svg.to_vec();
    };
    let mut xy = text[at..at + len].split_whitespace().map(str::parse::<f32>);
    let (Some(Ok(x)), Some(Ok(y))) = (xy.next(), xy.next()) else {
        return svg.to_vec();
    };
    format!("{}{x} {}{}", &text[..at], y + dy, &text[at + len..]).into_bytes()
}

/// `color` as SVG writes it: lowercase `#rrggbb`.
fn hex(color: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}
