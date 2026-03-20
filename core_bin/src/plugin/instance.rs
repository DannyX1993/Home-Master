//! # Plugin Instance
//!
//! This module defines the [`PluginInstance`] struct, which represents a loaded
//! and active plugin within HomeMaster's plugin system.
//!
//! ## Lifecycle
//!
//! Each plugin goes through a defined lifecycle:
//!
//! ```text
//! ┌─────────┐
//! │ Loading │ (Plugin being loaded from WASM file)
//! └────┬────┘
//!      ▼
//! ┌─────────────┐
//! │ Initializing│ (Calling init function, restoring state)
//! └──────┬──────┘
//!        ▼
//! ┌──────────┐
//! │ Running  │◄──────┐ (Normal operation)
//! └────┬─────┘       │
//!      │             │
//!      ▼             │
//! ┌────────────┐     │ (Shutdown requested)
//! │ShuttingDown │─────┘
//! └──────┬──────┘
//!        ▼
//! ┌────────────┐
//! │ Terminated │ (Clean shutdown complete)
//! └────────────┘
//!
//! Any state can transition to:
//! ┌────────┐
//! │ Failed │ (Error occurred)
//! └────────┘
//! ```
//!
//! ## Instance vs Module
//!
//! - **Module**: The compiled WASM bytecode (loaded once, shared)
//! - **Instance**: A running execution context with state (per plugin)
//!
//! Multiple instances can be created from the same module with different
//! state and configuration.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use wasmtime::Module;

use crate::plugin::Manifest;

// ============================================================================
// Plugin State
// ============================================================================

/// The current state of a plugin instance.
///
/// Plugins transition through these states during their lifecycle.
/// Use [`PluginInstance::state()`] to get the current state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginState {
    /// Plugin is being loaded from WASM file
    Loading,

    /// Plugin is initializing (calling `init` function)
    Initializing,

    /// Plugin is running normally
    Running,

    /// Plugin shutdown has been requested
    ShuttingDown,

    /// Plugin has encountered a fatal error
    Failed,

    /// Plugin has been cleanly terminated
    Terminated,
}

impl std::fmt::Display for PluginState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PluginState::Loading => write!(f, "Loading"),
            PluginState::Initializing => write!(f, "Initializing"),
            PluginState::Running => write!(f, "Running"),
            PluginState::ShuttingDown => write!(f, "ShuttingDown"),
            PluginState::Failed => write!(f, "Failed"),
            PluginState::Terminated => write!(f, "Terminated"),
        }
    }
}

// ============================================================================
// Plugin Instance
// ============================================================================

/// A loaded plugin instance with its associated state and configuration.
///
/// This struct represents a single running plugin. It holds:
/// - The compiled WASM module
/// - The plugin manifest (permissions, metadata)
/// - Runtime state (tick counter, shutdown flag)
/// - Security configuration
///
/// # Thread Safety
///
/// While individual fields use atomic types for thread-safe access,
/// the instance as a whole should be protected by a mutex/RwLock
/// when accessed from multiple tasks. See [`PluginManager`].
///
/// # Example
///
/// ```rust,ignore
/// // Created by PluginManager
/// let instance = PluginInstance::new(
///     1,                              // id
///     "mqtt-adapter".to_string(),     // name
///     manifest,                       // manifest with permissions
///     module,                         // compiled WASM module
/// );
///
/// assert_eq!(instance.name(), "mqtt-adapter");
/// assert_eq!(instance.state(), PluginState::Loading);
/// ```
pub struct PluginInstance {
    /// Unique identifier for this plugin instance
    id: u64,

    /// Human-readable name from the manifest
    name: String,

    /// The parsed manifest with permissions and metadata
    manifest: Manifest,

    /// The compiled WASM module (shared with other instances of same plugin)
    module: Module,

    /// Current lifecycle state
    state: PluginState,

    /// True if this is an adapter plugin (vs logic plugin)
    is_adapter: bool,

    /// Number of ticks this plugin has executed
    tick_counter: AtomicU64,

    /// Flag indicating shutdown has been requested
    is_shutdown: AtomicBool,

    /// Cache of exported function names (for validation)
    exported_functions: std::sync::RwLock<HashMap<String, bool>>,
}

impl PluginInstance {
    /// Creates a new plugin instance.
    ///
    /// Called internally by [`PluginManager::load_plugin()`].
    /// The instance starts in [`PluginState::Loading`] state.
    ///
    /// # Arguments
    ///
    /// * `id` - Unique identifier assigned by the plugin manager
    /// * `name` - Plugin name from manifest
    /// * `manifest` - Parsed plugin manifest with permissions
    /// * `module` - Compiled WASM module
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let instance = PluginInstance::new(
    ///     plugin_id,
    ///     manifest.plugin.name.clone(),
    ///     manifest.clone(),
    ///     module,
    /// );
    /// ```
    pub fn new(id: u64, name: String, manifest: Manifest, module: Module) -> Self {
        // Determine plugin type from manifest
        let is_adapter = manifest.plugin.plugin_type == "adapter";

        Self {
            id,
            name,
            manifest,
            module,
            state: PluginState::Loading,
            is_adapter,
            tick_counter: AtomicU64::new(0),
            is_shutdown: AtomicBool::new(false),
            exported_functions: std::sync::RwLock::new(HashMap::new()),
        }
    }

    /// Returns the unique identifier for this plugin instance.
    #[inline]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the plugin name from the manifest.
    #[inline]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns a reference to the plugin manifest.
    ///
    /// The manifest contains permissions, metadata, and configuration.
    #[inline]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Returns the current lifecycle state.
    #[inline]
    pub fn state(&self) -> PluginState {
        self.state
    }

    /// Returns true if this is an adapter plugin.
    ///
    /// Adapter plugins bridge HomeMaster to external systems.
    /// Logic plugins implement automation rules.
    #[inline]
    pub fn is_adapter(&self) -> bool {
        self.is_adapter
    }

    /// Returns true if this plugin has been requested to shut down.
    #[inline]
    pub fn is_shutdown(&self) -> bool {
        self.is_shutdown.load(Ordering::SeqCst)
    }

    /// Returns the number of ticks this plugin has executed.
    #[inline]
    pub fn tick_counter(&self) -> u64 {
        self.tick_counter.load(Ordering::SeqCst)
    }

    /// Increments the tick counter.
    ///
    /// Called by the kernel after each plugin execution.
    #[inline]
    pub fn increment_tick(&self) {
        self.tick_counter.fetch_add(1, Ordering::SeqCst);
    }

    /// Sets the plugin state.
    ///
    /// Used during lifecycle transitions.
    /// Note: Only certain transitions are valid.
    pub fn set_state(&mut self, state: PluginState) {
        self.state = state;
    }

    /// Checks if this plugin can access the given entity.
    ///
    /// Uses glob pattern matching against the plugin's entity permissions.
    ///
    /// # Arguments
    ///
    /// * `entity_id` - The entity identifier to check (e.g., "light.living_room")
    ///
    /// # Returns
    ///
    /// `true` if access is allowed, `false` otherwise.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// if instance.can_access_entity("light.living_room") {
    ///     // Plugin is allowed to access this entity
    /// }
    /// ```
    pub fn can_access_entity(&self, entity_id: &str) -> bool {
        crate::plugin::security::entity_matches_patterns(
            entity_id,
            &self.manifest.permissions.entities,
        )
    }

    /// Checks if this plugin has the given capability.
    ///
    /// Capabilities are permissions for special operations like network access.
    ///
    /// # Arguments
    ///
    /// * `capability` - The capability to check (e.g., "network")
    ///
    /// # Returns
    ///
    /// `true` if the plugin has this capability, `false` otherwise.
    pub fn has_capability(&self, capability: &str) -> bool {
        self.manifest
            .permissions
            .capabilities
            .contains(&capability.to_string())
    }

    /// Marks the plugin as shutting down.
    ///
    /// Sets the shutdown flag and transitions to [`PluginState::ShuttingDown`].
    /// This signals that the plugin should complete current operations
    /// and prepare for termination.
    pub fn mark_shutdown(&mut self) {
        self.is_shutdown.store(true, Ordering::SeqCst);
        self.state = PluginState::ShuttingDown;
    }

    /// Returns a reference to the compiled WASM module.
    ///
    /// The module is used to create new instances via the linker.
    #[inline]
    pub fn module(&self) -> &Module {
        &self.module
    }
}

impl std::fmt::Debug for PluginInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginInstance")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("state", &self.state)
            .field("is_adapter", &self.is_adapter)
            .field("is_shutdown", &self.is_shutdown)
            .finish()
    }
}
