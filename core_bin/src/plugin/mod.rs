//! # HomeMaster Plugin Engine
//!
//! This module provides the core plugin system for HomeMaster, enabling
//! sandboxed WebAssembly plugins that extend the kernel's functionality.
//!
//! ## Architecture Overview
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                        Plugin Manager                            │
//! │  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐          │
//! │  │   Plugin 1   │  │   Plugin 2   │  │   Plugin N   │          │
//! │  │   (Adapter)  │  │   (Logic)    │  │   (Adapter)  │          │
//! │  └──────┬───────┘  └──────┬───────┘  └──────┬───────┘          │
//! └─────────┼─────────────────┼─────────────────┼──────────────────┘
//!           │                 │                 │
//!           ▼                 ▼                 ▼
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                      Security Gateway                            │
//! │  • Entity access validation                                     │
//! │  • Capability checking                                          │
//! │  • Resource limit enforcement                                    │
//! └─────────────────────────────────────────────────────────────────┘
//!           │
//!           ▼
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                    Wasmtime Engine                              │
//! │  • WebAssembly execution                                        │
//! │  • Memory isolation                                             │
//! │  • Resource limits (memory, CPU cycles)                         │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Plugin Types
//!
//! ### Adapters
//! I/O bridges that connect HomeMaster to external systems (MQTT, Z-Wave, etc.).
//! See [`plugins/adapters/`][adapter_docs] for examples.
//!
//! [adapter_docs]: ../../../plugins/adapters/
//!
//! ### Logic
//! Automation plugins that implement rules and business logic.
//! See [`plugins/logic/`][logic_docs] for examples.
//!
//! [logic_docs]: ../../../plugins/logic/
//!
//! ## Quick Start
//!
//! ```rust,ignore
//! use core_bin::plugin::{PluginEngine, PluginManager, load_manifest};
//!
//! // 1. Create the plugin engine
//! let engine = PluginEngine::with_default_config()?;
//!
//! // 2. Create the plugin manager
//! let manager = PluginManager::new(Arc::new(engine), read_model);
//!
//! // 3. Load a plugin
//! let manifest = load_manifest("plugins/my_plugin/plugin.toml")?;
//! let wasm_path = "plugins/my_plugin/plugin.wasm";
//! let plugin_id = manager.load_plugin(wasm_path, manifest).await?;
//!
//! // 4. Use the plugin
//! // ...
//!
//! // 5. Unload when done
//! manager.unload_plugin(plugin_id).await?;
//! ```
//!
//! ## Modules
//!
//! - [`engine`] - Wasmtime runtime initialization and configuration
//! - [`host_functions`] - Host functions available to plugins
//! - [`instance`] - Plugin instance lifecycle management
//! - [`integration`] - Kernel integration for plugin execution
//! - [`manager`] - Plugin lifecycle and coordination
//! - [`manifest`] - TOML manifest parsing
//! - [`security`] - Security gateway for access control
//! - [`shadow_loading`] - Hot-reload support with atomic swaps

// ============================================================================
// Module Declarations
// ============================================================================

/// Wasmtime engine module - handles WebAssembly runtime initialization
mod engine;

/// Host functions module - provides functions callable from WASM plugins
mod host_functions;

/// Plugin instance module - represents a loaded plugin with its state
mod instance;

/// Kernel integration module - connects plugins to the kernel tick loop
mod integration;

/// Plugin manager module - orchestrates plugin lifecycle
mod manager;

/// Manifest parsing module - parses plugin TOML manifests
mod manifest;

/// Security gateway module - enforces access control policies
mod security;

/// Shadow loading module - supports hot-reload without downtime
mod shadow_loading;

use std::path::Path;

// ============================================================================
// Public Re-exports
// ============================================================================

/// The WebAssembly engine that executes plugins
///
/// Create with [`PluginEngine::new()`] or [`PluginEngine::with_default_config()`].
pub use engine::{EngineConfig, PluginEngine};

/// Host functions that plugins can call to interact with HomeMaster
///
/// These functions are provided to plugins via the WASM import mechanism.
/// See the [`host_functions`] module for available functions.
pub use host_functions::HostFunctions;

/// A loaded plugin instance with its associated state and metadata
///
/// Use [`PluginManager::load_plugin()`] to create instances.
pub use instance::{PluginInstance, PluginState};

/// Integration layer connecting plugins to the kernel tick loop
///
/// Provides [`PluginIntegration`] for executing plugins within the kernel,
/// and [`PluginMetrics`] for observing plugin performance.
pub use integration::{PluginIntegration, PluginMetrics, PluginTickContext};

/// The central manager that orchestrates all plugin lifecycle operations
///
/// Handles loading, unloading, state persistence, and coordination of plugins.
pub use manager::PluginManager;

/// Plugin manifest types parsed from TOML configuration
///
/// Use [`load_manifest()`] to parse a manifest file.
pub use manifest::{Manifest, Permission};

/// Security gateway for enforcing access control policies
///
/// Validates entity access and capability usage by plugins.
pub use security::SecurityGateway;

/// Hot-reload support with atomic swapping
///
/// [`ShadowLoader`] enables updating plugins without stopping the kernel.
/// [`AtomicPluginPointer`] provides thread-safe plugin instance access.
/// [`SwapConfig`] controls when hot-reloads occur.
pub use shadow_loading::{AtomicPluginPointer, ShadowLoader, SwapConfig};

// ============================================================================
// Error Types
// ============================================================================

/// Errors that can occur during plugin operations
///
/// # Error Categories
///
/// - [`PluginError::Engine`] - Wasmtime engine initialization failures
/// - [`PluginError::Instance`] - Plugin instance operation failures
/// - [`PluginError::Load`] - Plugin loading/unloading failures
/// - [`PluginError::Manifest`] - Manifest parsing failures
/// - [`PluginError::Security`] - Security policy violations
/// - [`PluginError::Wasm`] - WebAssembly execution failures
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    /// Wasmtime engine configuration or initialization error
    #[error("engine error: {0}")]
    Engine(String),

    /// Plugin instance operation failed
    #[error("instance error: {0}")]
    Instance(String),

    /// Plugin loading or unloading failed
    #[error("load error: {0}")]
    Load(String),

    /// Plugin manifest parsing failed
    #[error("manifest error: {0}")]
    Manifest(String),

    /// Security policy violation detected
    ///
    /// This includes:
    /// - Entity access denied
    /// - Capability not permitted
    /// - Resource limit exceeded
    #[error("security error: {0}")]
    Security(String),

    /// WebAssembly execution error
    #[error("wasm error: {0}")]
    Wasm(String),
}

/// Result type alias for plugin operations
pub type Result<T> = std::result::Result<T, PluginError>;

// ============================================================================
// Helper Functions
// ============================================================================

/// Load and parse a plugin manifest from a TOML file
///
/// # Arguments
///
/// * `path` - Path to the plugin.toml file
///
/// # Returns
///
/// A parsed [`Manifest`] if successful, or a [`PluginError::Manifest`] error
///
/// # Example
///
/// ```rust,ignore
/// use core_bin::plugin::load_manifest;
///
/// let manifest = load_manifest("plugins/my_plugin/plugin.toml")?;
/// ```
///
/// # See Also
///
/// - [`Manifest`] - The parsed manifest structure
/// - [`manager::PluginManager::load_plugin()`] - How manifests are used
#[inline]
pub fn load_manifest(path: impl AsRef<Path>) -> Result<Manifest> {
    let content = std::fs::read_to_string(path).map_err(|e| {
        PluginError::Load(format!("failed to read manifest file: {}", e))
    })?;
    toml::from_str(&content).map_err(|e| {
        PluginError::Manifest(format!("failed to parse manifest: {}", e))
    })
}
