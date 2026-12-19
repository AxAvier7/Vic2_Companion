//! Core (headless) library for the Victoria II Companion.
//!
//! Everything here is independent from any UI so it can be reused by the
//! Tauri backend, the CLI and the test suite.

pub mod config;
pub mod context;
pub mod economy;
pub mod flags;
pub mod lexer;
pub mod localisation;
pub mod model;
pub mod mods;
pub mod save;
pub mod tga;
pub mod value;
pub mod wars;

pub use config::GameConfig;
pub use context::{
    analyze_wars, analyze_wars_with, enrich_report, enrich_with_resolution, CountryInfo,
    WarContext,
};
pub use economy::{
    analyze_economy, analyze_economy_with, EconomyContext, EconomyCountry, EconomyProduct,
    EconomySummary, ProductStorageInfo,
};
pub use flags::{base64_encode, FlagImage, FlagKind, FlagProvider};
pub use model::*;
pub use mods::{resolve_mods, ModResolution};
pub use save::{SaveData, SaveFile};
