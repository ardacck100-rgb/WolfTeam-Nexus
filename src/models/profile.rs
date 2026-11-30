//! The local player profile.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub nickname: String,
    pub server: String,
    /// Weapon id from the catalog.
    pub favorite_weapon: String,
    /// Wolf id from the catalog.
    pub favorite_wolf: String,
    pub bio: String,
    /// Path to a local avatar image.
    pub avatar_path: String,
    /// Path to a local cover image.
    pub cover_path: String,
}
