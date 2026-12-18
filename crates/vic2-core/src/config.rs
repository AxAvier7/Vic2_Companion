//! Shared configuration for locating game files, mods and localisation.

use serde::{Deserialize, Serialize};

/// Paths needed to enrich save data with localised names and mod flags.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameConfig {
    pub game_dir: Option<String>,
    /// One or more paths: either a mod folder itself (`...\mod\GFM`) or a
    /// folder that contains mod folders (`...\mod`).
    pub mod_paths: Vec<String>,
}

impl GameConfig {
    pub fn game_dir_path(&self) -> Option<std::path::PathBuf> {
        self.game_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
    }

    pub fn mod_path_bufs(&self) -> Vec<std::path::PathBuf> {
        self.mod_paths
            .iter()
            .flat_map(|raw| raw.split(';'))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
            .collect()
    }
}
