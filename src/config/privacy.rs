use serde::{Deserialize, Serialize};

/// Privacy settings (`[privacy]` in the config): what of the user's trail a
/// page gets to see.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacyConfig {
    /// Strip tracking parameters from a document's address before it loads
    /// (see [`crate::browser::filter::link_cleaning`]).
    pub clean_links: bool,
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        Self { clean_links: true }
    }
}
