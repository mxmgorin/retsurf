//! State machines of the full-screen / modal overlays: the [`hub`], the
//! edge [`drawer`]s, Game Mode's own screens ([`game`]), the on-screen
//! keyboard ([`osk`]), link-hint navigation ([`hints`]), the modal page prompts
//! ([`prompt`]), the startup [`update_notice`], the [`intro`] and the card over
//! an [`unloaded`] page. They hold
//! state and input handling only — the matching egui renderers live in
//! [`crate::ui`]'s submodules, and the central router ([`crate::app`]) decides
//! which overlay owns the input.

pub mod confirm;
pub mod drawer;
pub mod game;
pub mod grid;
pub mod hints;
pub mod home;
pub mod hub;
pub mod intro;
pub mod osk;
pub mod prompt;
pub mod settings;
pub mod space_bar;
pub mod tab_list;
pub mod unloaded;
pub mod update_notice;
