//! A theme's colors: the [`Palette`] every widget reads, and the registry of
//! roles a theme file sets by key. A role a file leaves out is derived from the
//! roles before it in [`ROLES`], so the registry's order is its dependency order.

use super::color;
use egui_sdl2::egui::Color32;
use std::collections::BTreeMap;

/// The chrome's colors under one theme.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Palette {
    /// The brand accent: selected/active emphasis across the UI.
    pub accent: Color32,
    /// Chrome panel fill, shared by the Hub / settings / prompt overlays.
    pub panel: Color32,
    /// Secondary / label text: hints, dates, statuses, mouse-only actions.
    pub dim: Color32,
    /// A heading over a group of rows.
    pub heading: Color32,
    /// Backdrop under something that blocks: what it covers reads as inactive.
    pub scrim: Color32,
    /// A refused or destructive action: the success accent cannot read as either.
    pub warn: Color32,
    // The Home palette.
    pub background: Color32,
    pub surface: Color32,
    pub border: Color32,
    pub ink: Color32,
    pub muted: Color32,
    /// Hairline ring around a floating card, and the memory overlay's border.
    pub hairline: Color32,
    /// The line frames box a card or panel in.
    pub frame: Color32,
    /// Text on the overlays: rows, labels, buttons.
    pub text: Color32,
    /// A row or action that cannot be taken now.
    pub disabled: Color32,
    /// egui's own window and panel fill, under the widgets it draws.
    pub window: Color32,
    /// egui's text field background.
    pub field: Color32,
    /// egui's buttons and switch tracks, at rest and hovered.
    pub button: Color32,
    pub button_hover: Color32,
    /// A key or chip raised off a panel: the on-screen keyboard's keys.
    pub key: Color32,
    /// A button cap's fill: dimmer than the words beside it, its label in `background`.
    pub cap: Color32,
    /// Ink over an accent fill: a link hint's code.
    pub on_accent: Color32,
    /// An already-pressed hint cell, and its ink.
    pub spent: Color32,
    pub spent_ink: Color32,
    /// A mouse-only control at rest: its ring, and its mark.
    pub control_line: Color32,
    pub control_ink: Color32,
    /// An icon button's glyph at rest.
    pub icon: Color32,
    /// Whether egui's light visuals underlie the theme.
    pub light: bool,
    pub brand: Brand,
    /// The wheel keyboard's colors.
    pub wheel: Wheel,
}

/// The brand artwork's colors: a sun over waves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brand {
    /// The far wave: the accent darkened, for edges that must read on light
    /// pages without the weight of black.
    pub far_wave: Color32,
    /// The middle wave; the near one is the accent.
    pub mid_wave: Color32,
    /// The wordmark gradient's warm end, paired with the accent.
    pub warm: Color32,
    /// The sun gradient's top stop, warmer than `warm`.
    pub sun_top: Color32,
    /// The sun gradient's bottom stop.
    pub sun_bottom: Color32,
    /// The painted sea under the horizon wave.
    pub sea: Color32,
    /// The surfing handheld's shell, its limbs and the outline round the shell,
    /// its screen and the face on it.
    pub mascot: Color32,
    pub mascot_line: Color32,
    pub mascot_screen: Color32,
    pub mascot_face: Color32,
    /// How far the sun sits below the artwork's height, as a share of its
    /// diameter; below zero it has risen.
    pub sun_drop: f32,
}

/// The wheel keyboard's colors; its face buttons keep the pad's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wheel {
    /// The ring the groups sit on, and the core at its center.
    pub rim: Color32,
    pub core: Color32,
    /// A group of four characters, and the one the stick aims at.
    pub group: Color32,
    pub aimed: Color32,
    /// A face button outside the aimed group: muted, so only the aimed one reads.
    pub face_idle: Color32,
    /// A tab's fill, and its action, dimmer than its button so the two read as a pair.
    pub tab: Color32,
    pub tab_action: Color32,
    /// Core marks while a group is aimed.
    pub core_dim: Color32,
}

impl Palette {
    /// Each color role's key and field. Exhaustive, so a new field must list
    /// itself here and in [`ROLES`].
    fn roles_mut(&mut self) -> [(&'static str, &mut Color32); ROLES.len()] {
        let Palette {
            accent,
            panel,
            dim,
            heading,
            scrim,
            warn,
            background,
            surface,
            border,
            ink,
            muted,
            hairline,
            frame,
            text,
            disabled,
            window,
            field,
            button,
            button_hover,
            key,
            cap,
            on_accent,
            spent,
            spent_ink,
            control_line,
            control_ink,
            icon,
            light: _,
            brand:
                Brand {
                    far_wave,
                    mid_wave,
                    warm,
                    sun_top,
                    sun_bottom,
                    sea,
                    mascot,
                    mascot_line,
                    mascot_screen,
                    mascot_face,
                    sun_drop: _,
                },
            wheel:
                Wheel {
                    rim,
                    core,
                    group,
                    aimed,
                    face_idle,
                    tab,
                    tab_action,
                    core_dim,
                },
        } = self;
        [
            ("accent", accent),
            ("panel", panel),
            ("dim", dim),
            ("heading", heading),
            ("scrim", scrim),
            ("warn", warn),
            ("background", background),
            ("surface", surface),
            ("border", border),
            ("ink", ink),
            ("muted", muted),
            ("hairline", hairline),
            ("frame", frame),
            ("text", text),
            ("disabled", disabled),
            ("window", window),
            ("field", field),
            ("button", button),
            ("button_hover", button_hover),
            ("key", key),
            ("cap", cap),
            ("on_accent", on_accent),
            ("spent", spent),
            ("spent_ink", spent_ink),
            ("control_line", control_line),
            ("control_ink", control_ink),
            ("icon", icon),
            ("brand.far_wave", far_wave),
            ("brand.mid_wave", mid_wave),
            ("brand.warm", warm),
            ("brand.sun_top", sun_top),
            ("brand.sun_bottom", sun_bottom),
            ("brand.sea", sea),
            ("brand.mascot", mascot),
            ("brand.mascot_line", mascot_line),
            ("brand.mascot_screen", mascot_screen),
            ("brand.mascot_face", mascot_face),
            ("wheel.rim", rim),
            ("wheel.core", core),
            ("wheel.group", group),
            ("wheel.aimed", aimed),
            ("wheel.face_idle", face_idle),
            ("wheel.tab", tab),
            ("wheel.tab_action", tab_action),
            ("wheel.core_dim", core_dim),
        ]
    }
}

/// The roles a theme must set itself; a file without them is only a base.
pub const REQUIRED: [&str; 3] = ["background", "text", "accent"];

/// How a role gets its color when a theme leaves it out.
enum Rule {
    /// The theme must set it.
    Required,
    /// Another role's color.
    Same(&'static str),
    /// The background moved toward the text by a share, in a dark and in a
    /// light theme; below zero, away from it.
    Step { dark: f32, light: f32 },
    /// Worked out from the roles before it; the flag is whether the theme is light.
    Derive(fn(&Roles, bool) -> Color32),
}

/// A color role: its key, how it is derived, and the role it is read over with
/// the contrast it needs there.
struct Role {
    key: &'static str,
    rule: Rule,
    over: Option<(&'static str, f32)>,
}

/// WCAG 2's contrast for body text.
const TEXT_CONTRAST: f32 = 4.5;
/// WCAG 2's contrast for large text and controls.
const CONTROL_CONTRAST: f32 = 3.0;

const fn role(key: &'static str, rule: Rule) -> Role {
    Role {
        key,
        rule,
        over: None,
    }
}

const fn read_over(key: &'static str, rule: Rule, over: &'static str, contrast: f32) -> Role {
    Role {
        key,
        rule,
        over: Some((over, contrast)),
    }
}

/// How far toward the text a button lights when hovered, past the button's own step.
const HOVER_STEP: Step = Step {
    dark: 0.05,
    light: 0.06,
};
const BUTTON_STEP: Step = Step {
    dark: 0.20,
    light: 0.04,
};

/// A share of the way from the background to the text, by theme lightness.
struct Step {
    dark: f32,
    light: f32,
}

impl Step {
    const fn rule(self) -> Rule {
        Rule::Step {
            dark: self.dark,
            light: self.light,
        }
    }

    fn of(&self, light: bool) -> f32 {
        match light {
            true => self.light,
            false => self.dark,
        }
    }
}

/// The warning hue a dark theme starts from, and a light one.
const WARN_DARK: Color32 = Color32::from_rgb(0xe8, 0x73, 0x5a);
const WARN_LIGHT: Color32 = Color32::from_rgb(0xb4, 0x43, 0x2a);
/// The scrim's opacity over a dark theme, and over a light one.
const SCRIM_DARK: u8 = 140;
const SCRIM_LIGHT: u8 = 90;
/// The wheel's rim and core opacity over the page.
const RIM_ALPHA: u8 = 0xe0;
const CORE_ALPHA: u8 = 0xa0;
/// How far the sea takes the accent's hue, and the sun's top lightens the warm end.
const SEA_TINT: f32 = 0.3;
const SUN_TOP_LIFT: f32 = 0.08;
/// A light theme's mascot in cream plastic, its ink being too dark on a light page:
/// shell, line, screen and face.
const PLASTIC_SHELL: Color32 = Color32::from_rgb(0xdc, 0xd6, 0xc8);
const PLASTIC_LINE: Color32 = Color32::from_rgb(0x8c, 0x87, 0x7b);
const PLASTIC_SCREEN: Color32 = Color32::from_rgb(0x4d, 0x53, 0x63);
const PLASTIC_FACE: Color32 = Color32::from_rgb(0x5c, 0xe1, 0xcc);

/// Every role, in dependency order.
const ROLES: &[Role] = &[
    role("background", Rule::Required),
    read_over("text", Rule::Required, "panel", TEXT_CONTRAST),
    read_over("accent", Rule::Required, "background", CONTROL_CONTRAST),
    role("panel", Rule::Same("background")),
    role("window", Rule::Same("panel")),
    role(
        "surface",
        Rule::Step {
            dark: 0.05,
            light: -0.06,
        },
    ),
    role(
        "field",
        Rule::Step {
            dark: -0.08,
            light: -0.11,
        },
    ),
    role(
        "border",
        Rule::Step {
            dark: 0.12,
            light: 0.11,
        },
    ),
    role("button", BUTTON_STEP.rule()),
    role(
        "button_hover",
        Rule::Derive(|r, light| {
            let t = BUTTON_STEP.of(light) + HOVER_STEP.of(light);
            color::mix(r.get("background"), r.get("text"), t)
        }),
    ),
    role("key", Rule::Same("button")),
    role("spent", Rule::Same("button")),
    role(
        "hairline",
        Rule::Step {
            dark: 0.30,
            light: 0.20,
        },
    ),
    role("control_line", Rule::Same("hairline")),
    role(
        "disabled",
        Rule::Step {
            dark: 0.38,
            light: 0.30,
        },
    ),
    read_over(
        "muted",
        Rule::Step {
            dark: 0.60,
            light: 0.60,
        },
        "panel",
        CONTROL_CONTRAST,
    ),
    role("dim", Rule::Same("muted")),
    role("cap", Rule::Same("muted")),
    role("spent_ink", Rule::Same("muted")),
    read_over("ink", Rule::Same("text"), "background", TEXT_CONTRAST),
    role("control_ink", Rule::Same("text")),
    read_over(
        "icon",
        Rule::Step {
            dark: 0.70,
            light: 0.83,
        },
        "panel",
        CONTROL_CONTRAST,
    ),
    read_over("frame", Rule::Same("accent"), "panel", CONTROL_CONTRAST),
    role("heading", Rule::Same("accent")),
    read_over(
        "on_accent",
        Rule::Derive(|r, _| {
            let (accent, background) = (r.get("accent"), r.get("background"));
            if color::contrast(background, accent) >= TEXT_CONTRAST {
                return background;
            }
            let white = color::contrast(Color32::WHITE, accent);
            match white >= color::contrast(Color32::BLACK, accent) {
                true => Color32::WHITE,
                false => Color32::BLACK,
            }
        }),
        "accent",
        CONTROL_CONTRAST,
    ),
    read_over(
        "warn",
        Rule::Derive(|_, light| match light {
            true => WARN_LIGHT,
            false => WARN_DARK,
        }),
        "panel",
        CONTROL_CONTRAST,
    ),
    role(
        "scrim",
        Rule::Derive(|_, light| {
            let alpha = match light {
                true => SCRIM_LIGHT,
                false => SCRIM_DARK,
            };
            Color32::from_black_alpha(alpha)
        }),
    ),
    role("brand.warm", Rule::Same("warn")),
    role(
        "brand.far_wave",
        Rule::Derive(|r, _| color::mix(r.get("accent"), r.get("background"), 0.5)),
    ),
    role(
        "brand.mid_wave",
        Rule::Derive(|r, _| color::mix(r.get("accent"), r.get("background"), 0.25)),
    ),
    role(
        "brand.sea",
        Rule::Derive(|r, _| color::tint(r.get("surface"), r.get("accent"), SEA_TINT)),
    ),
    role(
        "brand.sun_top",
        Rule::Derive(|r, _| color::lighten(r.get("brand.warm"), SUN_TOP_LIFT)),
    ),
    role("brand.sun_bottom", Rule::Same("accent")),
    role(
        "brand.mascot",
        Rule::Derive(|r, light| match light {
            true => PLASTIC_SHELL,
            false => r.get("ink"),
        }),
    ),
    role(
        "brand.mascot_line",
        Rule::Derive(|r, light| match light {
            true => PLASTIC_LINE,
            false => r.get("brand.mascot"),
        }),
    ),
    role(
        "brand.mascot_screen",
        Rule::Derive(|r, light| match light {
            true => PLASTIC_SCREEN,
            false => r.get("background"),
        }),
    ),
    role(
        "brand.mascot_face",
        Rule::Derive(|r, light| match light {
            true => PLASTIC_FACE,
            false => r.get("accent"),
        }),
    ),
    role(
        "wheel.rim",
        Rule::Derive(|r, _| color::with_alpha(r.get("background"), RIM_ALPHA)),
    ),
    role(
        "wheel.core",
        Rule::Derive(|r, _| color::with_alpha(r.get("surface"), CORE_ALPHA)),
    ),
    role("wheel.group", Rule::Same("surface")),
    role("wheel.aimed", Rule::Same("border")),
    role("wheel.face_idle", Rule::Same("background")),
    role("wheel.tab", Rule::Same("surface")),
    role("wheel.tab_action", Rule::Same("muted")),
    role("wheel.core_dim", Rule::Same("muted")),
];

/// Whether `key` names a color role.
pub fn is_role(key: &str) -> bool {
    ROLES.iter().any(|r| r.key == key)
}

/// Every role key, for suggestions on a misspelled one.
pub fn role_keys() -> impl Iterator<Item = &'static str> {
    ROLES.iter().map(|r| r.key)
}

/// OKLab lightness from which a background makes a light theme.
const LIGHT_FROM: f32 = 0.6;

/// The roles resolved so far.
struct Roles(BTreeMap<&'static str, Color32>);

impl Roles {
    fn get(&self, key: &str) -> Color32 {
        *self
            .0
            .get(key)
            .unwrap_or_else(|| panic!("ROLES lists `{key}` before the roles that need it"))
    }
}

/// What a theme file sets of its colors: role keys to colors, plus the two
/// values that are not colors.
#[derive(Default)]
pub struct Given {
    pub colors: BTreeMap<String, Color32>,
    pub light: Option<bool>,
    pub sun_drop: Option<f32>,
}

impl Given {
    /// Whether the required roles are all set.
    pub fn complete(&self) -> bool {
        REQUIRED.iter().all(|key| self.colors.contains_key(*key))
    }
}

/// The palette `given` describes, every role it leaves out derived, plus a
/// warning per role it sets that does not stand out enough from what it is read
/// over. The caller checks [`Given::complete`] first.
pub fn resolve(given: &Given) -> (Palette, Vec<String>) {
    let explicit = |key: &str| given.colors.get(key).copied();
    let background = explicit("background").expect("caller checked the required roles");
    let light = given
        .light
        .unwrap_or_else(|| color::lightness(background) >= LIGHT_FROM);
    let mut roles = Roles(BTreeMap::new());
    for role in ROLES {
        let color = match (explicit(role.key), &role.rule) {
            (Some(color), _) => color,
            (None, Rule::Required) => unreachable!("caller checked the required roles"),
            (None, Rule::Same(other)) => roles.get(other),
            (None, Rule::Step { dark, light: l }) => {
                let t = if light { *l } else { *dark };
                color::mix(roles.get("background"), roles.get("text"), t)
            }
            (None, Rule::Derive(derive)) => derive(&roles, light),
        };
        let lifted = match (explicit(role.key), role.over) {
            (None, Some((over, floor))) if roles.0.contains_key(over) => {
                color::lift(color, roles.get(over), floor)
            }
            _ => color,
        };
        roles.0.insert(role.key, lifted);
    }
    let mut warnings = Vec::new();
    for role in ROLES {
        let (Some(color), Some((over, floor))) = (explicit(role.key), role.over) else {
            continue;
        };
        let ratio = color::contrast(color, roles.get(over));
        if ratio < floor {
            warnings.push(format!(
                "colors.{}: contrast {ratio:.2} over {over}, below {floor}",
                role.key
            ));
        }
    }
    let mut palette = Palette {
        light,
        brand: Brand {
            sun_drop: given.sun_drop.unwrap_or(0.0),
            ..Brand::default()
        },
        ..Palette::default()
    };
    for (key, slot) in palette.roles_mut() {
        *slot = *roles
            .0
            .get(key)
            .expect("ROLES lists every key roles_mut does");
    }
    (palette, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_role_has_a_field() {
        let mut palette = Palette::default();
        let fields: BTreeSet<_> = palette
            .roles_mut()
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert_eq!(fields, role_keys().collect());
    }
}
