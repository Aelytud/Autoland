//! Autoland domain model.

pub mod config;

pub use config::*;

/// Live (hot-reloaded) configuration handle shared by all components.
pub type ConfigStore = kronos_config::reload::Live<Config>;
