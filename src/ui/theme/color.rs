//! Color math for deriving a theme's roles: hex text, mixing in OKLab, and
//! WCAG contrast. Colors are opaque unless written with an alpha.

use egui_sdl2::egui::Color32;

/// `text` as a color: `#rrggbb` or `#rrggbbaa` with an unmultiplied alpha; the
/// `#` may be left out. `None` when it is neither.
pub fn parse_hex(text: &str) -> Option<Color32> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Color32::from_hex(&format!("#{digits}")).ok()
}

/// A color in OKLab: lightness, then the green-red and blue-yellow axes.
type Lab = [f32; 3];

fn linear(channel: u8) -> f32 {
    let c = channel as f32 / 255.0;
    match c <= 0.04045 {
        true => c / 12.92,
        false => ((c + 0.055) / 1.055).powf(2.4),
    }
}

fn gamma(linear: f32) -> u8 {
    let c = match linear <= 0.003_130_8 {
        true => linear * 12.92,
        false => 1.055 * linear.powf(1.0 / 2.4) - 0.055,
    };
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn to_lab(color: Color32) -> Lab {
    let [r, g, b] = [color.r(), color.g(), color.b()].map(linear);
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn from_lab([l, a, b]: Lab) -> Color32 {
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    Color32::from_rgb(
        gamma(4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_),
        gamma(-1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_),
        gamma(-0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_),
    )
}

/// OKLab lightness, from black at zero to white at one.
pub fn lightness(color: Color32) -> f32 {
    to_lab(color)[0]
}

/// `from` moved toward `to` by `t` in OKLab; past either end when `t` leaves
/// the unit range.
pub fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let (a, b) = (to_lab(from), to_lab(to));
    from_lab([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t))
}

/// `color` with `hue`'s two hue axes, moved by `t`; its lightness stays.
pub fn tint(color: Color32, hue: Color32, t: f32) -> Color32 {
    let (c, h) = (to_lab(color), to_lab(hue));
    from_lab([c[0], c[1] + (h[1] - c[1]) * t, c[2] + (h[2] - c[2]) * t])
}

/// `color` lightened in OKLab by `dl`, darkened below zero.
pub fn lighten(color: Color32, dl: f32) -> Color32 {
    let [l, a, b] = to_lab(color);
    from_lab([(l + dl).clamp(0.0, 1.0), a, b])
}

/// `color` at `alpha` over whatever is below it.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn luminance(color: Color32) -> f32 {
    let [r, g, b] = [color.r(), color.g(), color.b()].map(linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG 2's contrast ratio between two opaque colors, from one to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// OKLab lightness a step of [`lift`] moves by.
const LIFT_STEP: f32 = 0.01;

/// `color` moved in OKLab lightness away from `over` until their contrast
/// reaches `floor`, or as far as it goes.
pub fn lift(color: Color32, over: Color32, floor: f32) -> Color32 {
    let dl = match lightness(over) < lightness(color) {
        true => LIFT_STEP,
        false => -LIFT_STEP,
    };
    let mut out = color;
    while contrast(out, over) < floor {
        let next = lighten(out, dl);
        if next == out {
            break;
        }
        out = next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_reads_with_and_without_alpha() {
        assert_eq!(
            parse_hex("#16171a"),
            Some(Color32::from_rgb(0x16, 0x17, 0x1a))
        );
        assert_eq!(
            parse_hex("#0000008c"),
            Some(Color32::from_black_alpha(0x8c))
        );
        assert_eq!(parse_hex("16171a"), parse_hex("#16171a"));
        assert_eq!(parse_hex("#fff"), None);
        assert_eq!(parse_hex("#gggggg"), None);
    }

    #[test]
    fn oklab_round_trips() {
        for color in [
            Color32::BLACK,
            Color32::WHITE,
            Color32::from_rgb(0x3f, 0xb8, 0xa0),
        ] {
            assert_eq!(mix(color, color, 0.5), color);
        }
    }

    #[test]
    fn contrast_spans_black_to_white() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert_eq!(contrast(Color32::WHITE, Color32::WHITE), 1.0);
    }

    #[test]
    fn lift_reaches_the_floor() {
        let over = Color32::from_rgb(0x16, 0x17, 0x1a);
        let dim = Color32::from_rgb(0x30, 0x30, 0x30);
        assert!(contrast(lift(dim, over, 4.5), over) >= 4.5);
    }
}
