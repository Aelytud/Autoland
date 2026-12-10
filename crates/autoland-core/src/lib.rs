//! Autoland domain model.

pub mod config;
pub mod rbac;

pub use config::*;
pub use rbac::*;

/// Live (hot-reloaded) configuration handle shared by all components.
pub type ConfigStore = kronos_config::reload::Live<Config>;
