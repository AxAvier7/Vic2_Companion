//! Core (headless) library for the Victoria II Companion.
//!
//! Everything here is independent from any UI so it can be reused by the
//! Tauri backend, the CLI and the test suite.

pub mod lexer;
pub mod model;
pub mod save;
pub mod value;
pub mod wars;

pub use model::*;
pub use save::{SaveData, SaveFile};
