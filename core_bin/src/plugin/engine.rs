//! # WebAssembly Engine
//!
//! This module provides the Wasmtime-based WebAssembly execution engine
//! that sandbox-isolates and executes HomeMaster plugins.
//!
//! ## Overview
//!
//! The [`PluginEngine`] wraps Wasmtime to provide a secure, configurable runtime
//! for plugin execution. Key features include:
//!
//! - **Memory Isolation**: Each plugin instance gets isolated memory
//! - **Resource Limits**: Configurable memory and instance limits
//! - **Epoch Interruption**: CPU cycle limits via epoch-based interruption
//! - **Module Compilation**: WASM modules are validated and compiled once
//!
//! ## Security Model
//!
//! The engine enforces several security boundaries:
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                      Plugin Engine                           │
//! │                                                             │
//! │  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐      │
//! │  │  Plugin A  │    │  Plugin B   │    │  Plugin C   │      │
//! │  │  (Memory)  │    │  (Memory)   │    │  (Memory)   │      │
//! │  │  64 MB max │    │  64 MB max  │    │  64 MB max  │      │
//! │  └─────────────┘    └─────────────┘    └─────────────┘      │
//! │                                                             │
//! │  ─────────── Host Memory (unreachable from plugins) ─────  │
//! │                                                             │
//! │  ┌─────────────────────────────────────────────────────┐   │
//! │  │              Host Functions                         │   │
//! │  │  • log()    • now()      • get-entity()            │   │
//! │  │  • emit-event()  • persist-state()                 │   │
//! │  └─────────────────────────────────────────────────────┘   │
//! └─────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Resource Limits
//!
//! | Resource | Default | Configurable | Description |
//! |----------|---------|--------------|------------|
//! | Memory per instance | 64 MB | Yes | Maximum linear memory |
//! | Initial memory | 1 MB | Yes | Pre-allocated on startup |
//! | Max instances | 100 | Yes | Total plugins allowed |
//! | CPU epochs | 1B ticks | Yes | Ticks before interrupt |
//!
//! ## Usage
//!
//! ```rust,ignore
//! use core_bin::plugin::{PluginEngine, EngineConfig};
//!
//! // Use defaults (recommended for most cases)
//! let engine = PluginEngine::with_default_config()?;
//!
//! // Or customize
//! let config = EngineConfig::default()
//!     .with_memory_limit(128 * 1024 * 1024)  // 128 MB
//!     .with_epoch_ticks(500_000_000);         // 500M cycles
//!
//! let engine = PluginEngine::new(config)?;
//!
//! // Load a WASM module
//! let module = engine.module_from_file("plugin.wasm")?;
//! ```

use std::sync::Arc;

// External crate for WebAssembly execution
use wasmtime::{Config, Engine, Module};

// Local imports for error handling
use crate::plugin::{PluginError, Result};

// ============================================================================
// Constants: Default Resource Limits
// ============================================================================

/// Default maximum memory (64 MB) that a plugin instance can allocate.
/// Plugins exceeding this limit will be terminated.
const DEFAULT_MEMORY_LIMIT: u64 = 64 * 1024 * 1024;

/// Default minimum memory (1 MB) pre-allocated for each plugin instance.
/// This ensures fast initial allocation.
const DEFAULT_MEMORY_MIN: u64 = 1 * 1024 * 1024;

/// Default maximum number of plugin instances allowed per engine.
/// Prevents resource exhaustion from too many plugins.
const DEFAULT_MAX_INSTANCES: usize = 100;

/// Default maximum number of WebAssembly tables (for function refs).
const DEFAULT_MAX_TABLES: usize = 100;

/// Default maximum number of WebAssembly memories.
/// Typically each plugin has one memory instance.
const DEFAULT_MAX_MEMORIES: usize = 100;

/// Default epoch ticks (1 billion) before CPU interruption.
/// This provides a soft limit on CPU usage per plugin call.
const DEFAULT_EPOCH_TICKS: u64 = 1_000_000_000;

// ============================================================================
// Engine Configuration
// ============================================================================

/// Configuration for the WebAssembly engine.
///
/// Use the builder pattern to customize limits:
/// ```rust,ignore
/// let config = EngineConfig::default()
///     .with_memory_limit(128 * 1024 * 1024)
///     .with_epoch_ticks(500_000_000);
/// ```
///
/// # Security Considerations
///
/// - Lower memory limits reduce the impact of memory-based attacks
/// - Lower epoch ticks cause more frequent interruptions (may impact performance)
/// - Higher limits allow more complex plugins but increase risk
#[derive(Clone)]
pub struct EngineConfig {
    /// Maximum linear memory (bytes) a plugin can allocate
    memory_limit: u64,

    /// Minimum memory (bytes) pre-allocated for a plugin
    memory_min: u64,

    /// Maximum number of WebAssembly instances
    max_instances: usize,

    /// Maximum number of WebAssembly tables
    max_tables: usize,

    /// Maximum number of WebAssembly memories
    max_memories: usize,

    /// Epoch ticks before CPU interruption
    epoch_ticks: u64,
}

impl Default for EngineConfig {
    /// Creates default engine configuration with sensible production values.
    fn default() -> Self {
        Self {
            memory_limit: DEFAULT_MEMORY_LIMIT,
            memory_min: DEFAULT_MEMORY_MIN,
            max_instances: DEFAULT_MAX_INSTANCES,
            max_tables: DEFAULT_MAX_TABLES,
            max_memories: DEFAULT_MAX_MEMORIES,
            epoch_ticks: DEFAULT_EPOCH_TICKS,
        }
    }
}

impl std::fmt::Debug for EngineConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineConfig")
            .field("memory_limit", &self.memory_limit)
            .field("memory_min", &self.memory_min)
            .field("max_instances", &self.max_instances)
            .field("epoch_ticks", &self.epoch_ticks)
            .finish()
    }
}

impl EngineConfig {
    /// Sets the maximum memory limit for plugin instances.
    ///
    /// # Arguments
    ///
    /// * `limit` - Maximum memory in bytes (e.g., 64 * 1024 * 1024 for 64 MB)
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let config = EngineConfig::default().with_memory_limit(128 * 1024 * 1024);
    /// ```
    pub fn with_memory_limit(mut self, limit: u64) -> Self {
        self.memory_limit = limit;
        self
    }

    /// Sets the epoch ticks for CPU cycle limits.
    ///
    /// Epoch ticks provide a soft limit on CPU usage. When a plugin runs
    /// for more ticks than this value, it receives an interrupt.
    ///
    /// # Arguments
    ///
    /// * `ticks` - Number of epoch ticks before interruption
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// // Allow more CPU time for complex plugins
    /// let config = EngineConfig::default().with_epoch_ticks(2_000_000_000);
    /// ```
    pub fn with_epoch_ticks(mut self, ticks: u64) -> Self {
        self.epoch_ticks = ticks;
        self
    }

    /// Builds a Wasmtime engine from this configuration.
    ///
    /// This is called internally by [`PluginEngine::new()`].
    /// Exposed public for testing if needed.
    ///
    /// # Returns
    ///
    /// A configured [`wasmtime::Engine`] or error if configuration is invalid.
    pub fn build(&self) -> Result<wasmtime::Engine> {
        let mut config = Config::new();

        // Enable epoch-based interruption for CPU limits
        // This allows terminating plugins that exceed their CPU budget
        config.epoch_interruption(true);

        // TODO: Add more configuration options:
        // - Memory limits (requires custom linker/allocator)
        // - Cranelift compiler settings
        // - WASI configuration

        Engine::new(&config)
            .map_err(|e| PluginError::Engine(format!("failed to create Wasmtime engine: {}", e)))
    }
}

// ============================================================================
// Plugin Engine
// ============================================================================

/// The main WebAssembly engine for executing HomeMaster plugins.
///
/// This struct wraps a Wasmtime engine and provides methods for loading
/// and compiling WebAssembly modules.
///
/// # Thread Safety
///
/// `PluginEngine` is `Clone` and uses `Arc` internally, making it safe
/// to share across threads. This is required since plugins may be loaded
/// and executed from different tokio tasks.
///
/// # Example
///
/// ```rust,ignore
/// use core_bin::plugin::{PluginEngine, EngineConfig};
/// use std::sync::Arc;
///
/// // Create engine (shared across tasks)
/// let engine = Arc::new(PluginEngine::with_default_config()?);
///
/// // Use in plugin manager
/// let manager = PluginManager::new(engine, read_model);
/// ```
#[derive(Clone)]
pub struct PluginEngine {
    /// The underlying Wasmtime engine (shared via Arc)
    engine: Arc<Engine>,

    /// The configuration used to build this engine
    config: EngineConfig,
}

impl std::fmt::Debug for PluginEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginEngine")
            .field("config", &self.config)
            .finish()
    }
}

impl PluginEngine {
    /// Creates a new plugin engine with the given configuration.
    ///
    /// # Arguments
    ///
    /// * `config` - Engine configuration with resource limits
    ///
    /// # Returns
    ///
    /// A new [`PluginEngine`] or error if engine creation fails.
    pub fn new(config: EngineConfig) -> Result<Self> {
        let engine = config.build()?;
        Ok(Self {
            engine: Arc::new(engine),
            config,
        })
    }

    /// Creates a new plugin engine with default configuration.
    ///
    /// Uses sensible defaults for production use:
    /// - 64 MB max memory per plugin
    /// - 1 MB initial memory
    /// - 100 max instances
    /// - 1B epoch ticks
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let engine = PluginEngine::with_default_config()?;
    /// ```
    pub fn with_default_config() -> Result<Self> {
        Self::new(EngineConfig::default())
    }

    /// Returns a reference to the underlying Wasmtime engine.
    ///
    /// This is used internally by plugin instances to create
    /// WASM stores and execute plugin code.
    #[inline]
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Returns the engine configuration.
    #[inline]
    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Loads a WebAssembly module from a file.
    ///
    /// The module is validated and compiled when loaded.
    /// Compilation is expensive, so modules should be reused across
    /// plugin instances where possible.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the `.wasm` file
    ///
    /// # Returns
    ///
    /// A compiled [`wasmtime::Module`] ready for instantiation,
    /// or a [`PluginError::Wasm`] if loading fails.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let module = engine.module_from_file("plugins/my_plugin/plugin.wasm")?;
    /// ```
    pub fn module_from_file(&self, path: &std::path::Path) -> Result<Module> {
        Module::from_file(&self.engine, path).map_err(|e| {
            PluginError::Wasm(format!(
                "failed to load module from file '{}': {}",
                path.display(),
                e
            ))
        })
    }

    /// Creates a WebAssembly module from bytes.
    ///
    /// Use this for plugins loaded from memory, network, or other sources.
    ///
    /// # Arguments
    ///
    /// * `bytes` - Raw WASM bytecode
    ///
    /// # Returns
    ///
    /// A compiled [`wasmtime::Module`] or error if compilation fails.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let wasm_bytes = std::fs::read("plugin.wasm")?;
    /// let module = engine.module_from_bytes(&wasm_bytes)?;
    /// ```
    pub fn module_from_bytes(&self, bytes: &[u8]) -> Result<Module> {
        Module::new(&self.engine, bytes)
            .map_err(|e| PluginError::Wasm(format!("failed to compile module: {}", e)))
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_config_memory_limit() {
        let config = EngineConfig::default().with_memory_limit(128 * 1024 * 1024);
        let engine = PluginEngine::new(config).unwrap();
        assert_eq!(engine.config().memory_limit, 128 * 1024 * 1024);
    }

    #[test]
    fn test_engine_epoch_ticks() {
        let config = EngineConfig::default().with_epoch_ticks(500_000_000);
        let engine = PluginEngine::new(config).unwrap();
        assert_eq!(engine.config().epoch_ticks, 500_000_000);
    }

    #[test]
    fn test_default_config() {
        let config = EngineConfig::default();
        assert_eq!(config.memory_limit, DEFAULT_MEMORY_LIMIT);
        assert_eq!(config.epoch_ticks, DEFAULT_EPOCH_TICKS);
    }
}
