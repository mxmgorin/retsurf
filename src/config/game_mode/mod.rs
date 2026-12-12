pub mod shader_resolution;
pub mod texture_filter;
pub mod texture_limit;

use crate::config::token_enum::token_enum;
use crate::config::{ShaderResolution, TextureFilter, TextureLimit};
use serde::{Deserialize, Serialize};

/// Game Mode (`[game_mode]`): the browser stops consuming input so the page
/// gets it. There is no enable switch — Quick Access is the way in.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GameModeConfig {
    /// Which input map drives the pad and the keyboard while the mode is on: a
    /// built-in's id, the stem of an `input_maps/<id>.toml` in the data dir (see
    /// [`crate::event::game::input_map`]), or `none`, which an unknown id is too.
    pub input_map: String,
    /// How the page's game is shown while the mode is on (`[game_mode.view]`).
    pub view: GameViewConfig,
    /// Apply the built-in fixes for known games.
    pub patches: bool,
}

/// Everything visual about a game (`[game_mode.view]`).
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GameViewConfig {
    /// How the game is cut out of its page and sized to the screen (see
    /// [`crate::browser::AppBrowser::set_game_scaling`]).
    pub scaling: Scaling,
    /// Shader id: `none`, a built-in or a `shaders/<id>.glsl` (see
    /// [`crate::platform::render::shaders`]).
    pub shader: String,
    /// The rows the shader sees the game in.
    pub shader_resolution: ShaderResolution,
    /// The largest texture side a game keeps (see
    /// [`crate::browser::AppBrowser::set_game_textures`]).
    pub texture_limit: TextureLimit,
    /// How a texture over the limit is shrunk.
    pub texture_filter: TextureFilter,
    /// Draw the pad cursor over the game; off for a game that draws its own.
    pub cursor: bool,
}

impl Default for GameViewConfig {
    fn default() -> Self {
        Self {
            scaling: Scaling::default(),
            shader: crate::platform::render::shaders::NONE.to_string(),
            shader_resolution: ShaderResolution::default(),
            texture_limit: TextureLimit::default(),
            texture_filter: TextureFilter::default(),
            cursor: true,
        }
    }
}

token_enum! {
    /// How Game Mode sizes the page's game to the screen, cut out over a black
    /// backdrop; `None` leaves the page.
    pub enum Scaling {
        default None;
        None => "none", "None",
        /// The largest size that keeps the game's aspect ratio.
        Fit => "fit", "Fit",
        /// The largest whole multiple of the game's pixels, drawn unsmoothed.
        Integer => "integer", "Integer",
        /// The whole screen, aspect ratio ignored.
        Stretch => "stretch", "Stretch",
    }
}

/// The map a fresh config runs.
pub const DEFAULT_INPUT_MAP: &str = "keys";

impl Default for GameModeConfig {
    fn default() -> Self {
        Self {
            input_map: DEFAULT_INPUT_MAP.to_string(),
            view: GameViewConfig::default(),
            patches: true,
        }
    }
}
