mod engine;
mod host_functions;
mod instance;
mod manager;
mod manifest;
mod security;
mod shadow_loading;

pub use engine::PluginEngine;
pub use host_functions::HostFunctions;
pub use instance::{PluginInstance, PluginState};
pub use manager::PluginManager;
pub use manifest::{Manifest, Permission};
pub use security::SecurityGateway;
pub use shadow_loading::{ShadowLoader, AtomicPluginPointer};

use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("engine error: {0}")]
    Engine(String),
    #[error("instance error: {0}")]
    Instance(String),
    #[error("load error: {0}")]
    Load(String),
    #[error("manifest error: {0}")]
    Manifest(String),
    #[error("security error: {0}")]
    Security(String),
    #[error("wasm error: {0}")]
    Wasm(String),
}

pub type Result<T> = std::result::Result<T, PluginError>;

pub fn load_manifest(path: impl AsRef<Path>) -> Result<Manifest> {
    let content = std::fs::read_to_string(path).map_err(|e| PluginError::Load(e.to_string()))?;
    toml::from_str(&content).map_err(|e| PluginError::Manifest(e.to_string()))
}
