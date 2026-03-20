//! # Plugin Manager
//!
//! This module provides the central orchestrator for HomeMaster plugins.
//! The [`PluginManager`] handles:
//!
//! - Plugin lifecycle (load, unload, shutdown)
//! - Security enforcement (access validation, capability checks)
//! - State persistence (state blob storage and retrieval)
//! - Coordination with the kernel tick loop
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                    Plugin Manager                                 │
//! │                                                                  │
//! │  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐           │
//! │  │  Instance 1  │  │  Instance 2  │  │  Instance N  │           │
//! │  │  ┌────────┐ │  │  ┌────────┐ │  │  ┌────────┐ │           │
//! │  │  │ State  │ │  │  │ State  │ │  │  │ State  │ │           │
//! │  │  │ Blobs  │ │  │  │ Blobs  │ │  │  │ Blobs  │ │           │
//! │  │  └────────┘ │  │  └────────┘ │  │  └────────┘ │           │
//! │  └──────────────┘  └──────────────┘  └──────────────┘           │
//! │                                                                  │
//! │  ┌──────────────────────────────────────────────────────┐       │
//! │  │              Security Gateway                          │       │
//! │  │  • Entity access validation                           │       │
//! │  │  • Capability checking                                │       │
//! │  └──────────────────────────────────────────────────────┘       │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Usage
//!
//! ```rust,ignore
//! use core_bin::plugin::{PluginEngine, PluginManager, load_manifest};
//!
//! // Create engine and manager
//! let engine = PluginEngine::with_default_config()?;
//! let manager = PluginManager::new(Arc::new(engine), read_model);
//!
//! // Load a plugin
//! let manifest = load_manifest("plugin.toml")?;
//! let plugin_id = manager.load_plugin("plugin.wasm", manifest).await?;
//!
//! // Use the plugin
//! // ...
//!
//! // Unload when done
//! manager.unload_plugin(plugin_id).await?;
//! ```

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tokio::sync::{RwLock, broadcast};
use tokio::task::JoinSet;

use crate::plugin::{
    PluginError, Result, Manifest, PluginEngine,
    instance::{PluginInstance, PluginState},
    security::SecurityGateway,
    HostFunctions,
};
use crate::models::StateProjection;
use arc_swap::ArcSwap;

/// Maximum size for plugin state blobs (1 MB).
///
/// Plugins cannot persist more than this amount of data.
/// This prevents memory exhaustion attacks.
const STATE_BLOB_MAX_SIZE: usize = 1024 * 1024;

// ============================================================================
// Plugin Manager
// ============================================================================

/// The central manager for all plugin operations.
///
/// PluginManager is the main entry point for loading, unloading, and
/// interacting with plugins. It provides:
///
/// - Thread-safe plugin storage
/// - Security enforcement
/// - State persistence
/// - Lifecycle management
///
/// # Thread Safety
///
/// All methods are async and use tokio RwLock for thread-safe access.
/// The manager can be shared across multiple tasks via `Arc`.
///
/// # Example
///
/// ```rust,ignore
/// use core_bin::plugin::{PluginEngine, PluginManager, load_manifest};
/// use std::sync::Arc;
///
/// let engine = Arc::new(PluginEngine::with_default_config()?);
/// let manager = Arc::new(PluginManager::new(engine, read_model));
///
/// // Load plugins
/// let manifest = load_manifest("mqtt-adapter/plugin.toml")?;
/// let mqtt_id = manager.load_plugin("mqtt-adapter/plugin.wasm", manifest).await?;
///
/// // Check plugin status
/// for (id, name, state) in manager.list_plugins().await {
///     println!("Plugin {} ({}): {:?}", name, id, state);
/// }
///
/// // Cleanup
/// manager.shutdown().await?;
/// ```
pub struct PluginManager {
    /// The WASM engine for executing plugins
    engine: Arc<PluginEngine>,

    /// Security gateway for access validation
    security: SecurityGateway,

    /// All loaded plugin instances (id -> instance)
    instances: RwLock<HashMap<u64, Arc<RwLock<PluginInstance>>>>,

    /// Persistent state blobs for plugins (id -> blob)
    state_blobs: RwLock<HashMap<u64, Vec<u8>>>,

    /// Next available plugin ID
    next_id: RwLock<u64>,

    /// Shutdown signal sender
    shutdown_tx: RwLock<Option<broadcast::Sender<()>>>,

    /// Background task handles
    handles: RwLock<JoinSet<()>>,

    /// Kernel tick counter (shared with host functions)
    tick_counter: Arc<std::sync::atomic::AtomicU64>,

    /// Access to entity state projection
    read_model: Arc<ArcSwap<StateProjection>>,
}

impl PluginManager {
    /// Creates a new PluginManager.
    ///
    /// # Arguments
    ///
    /// * `engine` - The WASM engine (cloned for sharing)
    /// * `read_model` - Access to entity states
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let engine = Arc::new(PluginEngine::with_default_config()?);
    /// let manager = PluginManager::new(engine, read_model);
    /// ```
    pub fn new(
        engine: Arc<PluginEngine>,
        read_model: Arc<ArcSwap<StateProjection>>,
    ) -> Self {
        Self {
            engine,
            security: SecurityGateway::new(),
            instances: RwLock::new(HashMap::new()),
            state_blobs: RwLock::new(HashMap::new()),
            next_id: RwLock::new(1),
            shutdown_tx: RwLock::new(None),
            handles: RwLock::new(JoinSet::new()),
            tick_counter: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            read_model,
        }
    }

    /// Loads a plugin from a WASM file and manifest.
    ///
    /// The plugin is assigned a unique ID and added to the manager's
    /// instance list. The plugin starts in [`PluginState::Initializing`]
    /// state.
    ///
    /// # Arguments
    ///
    /// * `wasm_path` - Path to the compiled WASM file
    /// * `manifest` - Parsed plugin manifest with permissions
    ///
    /// # Returns
    ///
    /// The unique plugin ID, or an error if loading fails.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let manifest = load_manifest("my-plugin/plugin.toml")?;
    /// let plugin_id = manager
    ///     .load_plugin("my-plugin/plugin.wasm", manifest)
    ///     .await?;
    /// ```
    pub async fn load_plugin(
        &self,
        wasm_path: &Path,
        manifest: Manifest,
    ) -> Result<u64> {
        // Generate unique ID
        let id = {
            let mut next = self.next_id.write().await;
            let id = *next;
            *next += 1;
            id
        };

        // Load and validate WASM module
        let module = self.engine.module_from_file(wasm_path)?;

        // Create plugin instance
        let mut instance = PluginInstance::new(
            id,
            manifest.plugin.name.clone(),
            manifest.clone(),
            module,
        );

        // Set initial state
        instance.set_state(PluginState::Initializing);

        // Store in manager
        let instance_arc = Arc::new(RwLock::new(instance));
        self.instances.write().await.insert(id, instance_arc.clone());

        tracing::info!("loaded plugin '{}' with id {}", manifest.plugin.name, id);

        Ok(id)
    }

    /// Unloads a plugin by ID.
    ///
    /// The plugin is marked for shutdown and removed from the manager.
    /// Any persisted state blob is also removed.
    ///
    /// # Arguments
    ///
    /// * `id` - The plugin ID to unload
    ///
    /// # Returns
    ///
    /// `Ok(())` if successful, or error if plugin not found.
    pub async fn unload_plugin(&self, id: u64) -> Result<()> {
        // Remove from instances
        let instance_arc = self.instances.write().await.remove(&id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", id))
        })?;

        // Mark as shutting down
        let mut inst = instance_arc.write().await;
        inst.mark_shutdown();

        // Remove persisted state
        self.state_blobs.write().await.remove(&id);
        tracing::info!("unloaded plugin with id {}", id);

        Ok(())
    }

    /// Gets a plugin instance by ID.
    ///
    /// # Arguments
    ///
    /// * `id` - The plugin ID
    ///
    /// # Returns
    ///
    /// The plugin instance wrapped in Arc<RwLock>, or None if not found.
    #[inline]
    pub async fn get_plugin(&self, id: u64) -> Option<Arc<RwLock<PluginInstance>>> {
        self.instances.read().await.get(&id).cloned()
    }

    /// Lists all loaded plugins.
    ///
    /// # Returns
    ///
    /// A vector of tuples: (id, name, state)
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// for (id, name, state) in manager.list_plugins().await {
    ///     println!("{} ({}): {:?}", name, id, state);
    /// }
    /// ```
    pub async fn list_plugins(&self) -> Vec<(u64, String, PluginState)> {
        let instances = self.instances.read().await;
        let mut result = Vec::new();
        for (id, inst) in instances.iter() {
            let inst = inst.read().await;
            result.push((*id, inst.name().to_string(), inst.state()));
        }
        result
    }

    /// Validates that a plugin can access an entity.
    ///
    /// Used by host functions before allowing entity access.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - The plugin attempting access
    /// * `entity_id` - The entity being accessed
    ///
    /// # Returns
    ///
    /// `Ok(())` if access is allowed, error otherwise.
    pub async fn validate_access(&self, plugin_id: u64, entity_id: &str) -> Result<()> {
        let instances = self.instances.read().await;
        let instance = instances.get(&plugin_id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", plugin_id))
        })?;

        let inst = instance.read().await;
        self.security.check_access(inst.manifest(), entity_id)
    }

    /// Validates that a plugin has a capability.
    ///
    /// Used by host functions before allowing capability usage.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - The plugin attempting the operation
    /// * `capability` - The capability being requested
    ///
    /// # Returns
    ///
    /// `Ok(())` if the plugin has the capability, error otherwise.
    pub async fn validate_capability(&self, plugin_id: u64, capability: &str) -> Result<()> {
        let instances = self.instances.read().await;
        let instance = instances.get(&plugin_id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", plugin_id))
        })?;

        let inst = instance.read().await;
        self.security.check_capability(inst.manifest(), capability)
    }

    /// Persists a state blob for a plugin.
    ///
    /// Plugins call this to save state that will be restored
    /// when the plugin is reloaded.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - The plugin saving state
    /// * `blob` - The state data (must be <= 1MB)
    ///
    /// # Returns
    ///
    /// `Ok(())` if successful, or error if blob too large.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let state = serialize_plugin_state()?;
    /// manager.persist_plugin_state(plugin_id, state).await?;
    /// ```
    pub async fn persist_plugin_state(&self, plugin_id: u64, blob: Vec<u8>) -> Result<()> {
        if blob.len() > STATE_BLOB_MAX_SIZE {
            return Err(PluginError::Security(
                format!("state blob exceeds {} byte limit", STATE_BLOB_MAX_SIZE)
            ));
        }

        self.state_blobs.write().await.insert(plugin_id, blob);
        tracing::debug!("persisted state for plugin {}", plugin_id);
        Ok(())
    }

    /// Retrieves a persisted state blob for a plugin.
    ///
    /// Called when a plugin is loading to restore previous state.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - The plugin ID
    ///
    /// # Returns
    ///
    /// The state blob if one exists, or None.
    #[inline]
    pub async fn get_plugin_state(&self, plugin_id: u64) -> Option<Vec<u8>> {
        self.state_blobs.read().await.get(&plugin_id).cloned()
    }

    /// Creates host functions for plugin execution.
    ///
    /// Each plugin execution context gets its own HostFunctions instance
    /// with access to the shared state.
    #[inline]
    pub fn host_functions(&self) -> HostFunctions {
        HostFunctions::new(
            Arc::clone(&self.read_model),
            Arc::clone(&self.tick_counter),
        )
    }

    /// Increments the kernel tick counter.
    ///
    /// Called by the kernel tick loop to advance time.
    #[inline]
    pub fn increment_tick(&self) {
        self.tick_counter.fetch_add(1, Ordering::SeqCst);
    }

    /// Marks a plugin as running.
    ///
    /// Called after successful initialization.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - The plugin to mark
    pub async fn mark_plugin_running(&self, plugin_id: u64) -> Result<()> {
        let instances = self.instances.read().await;
        let instance = instances.get(&plugin_id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", plugin_id))
        })?;

        let mut inst = instance.write().await;
        inst.set_state(PluginState::Running);
        Ok(())
    }

    /// Marks a plugin as failed.
    ///
    /// Called when a plugin encounters a fatal error.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - The failed plugin
    pub async fn mark_plugin_failed(&self, plugin_id: u64) -> Result<()> {
        let instances = self.instances.read().await;
        let instance = instances.get(&plugin_id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", plugin_id))
        })?;

        let mut inst = instance.write().await;
        inst.set_state(PluginState::Failed);
        tracing::error!("plugin {} marked as failed", plugin_id);
        Ok(())
    }

    /// Shuts down the plugin manager and all plugins.
    ///
    /// This marks all plugins for shutdown and clears all state.
    /// Should be called when HomeMaster is shutting down.
    pub async fn shutdown(&self) -> Result<()> {
        tracing::info!("shutting down plugin manager");

        // Mark all plugins for shutdown
        let instances: Vec<_> = self.instances.read().await.values().cloned().collect();
        for instance in instances {
            let mut inst = instance.write().await;
            inst.mark_shutdown();
        }

        // Clear all state
        self.instances.write().await.clear();
        self.state_blobs.write().await.clear();
        tracing::info!("plugin manager shutdown complete");

        Ok(())
    }

    /// Returns a reference to the plugin engine.
    #[inline]
    pub fn engine(&self) -> &PluginEngine {
        &self.engine
    }
}

impl std::fmt::Debug for PluginManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginManager").finish()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::manifest::{Manifest, PluginMeta, Permission};

    fn test_manifest() -> Manifest {
        Manifest {
            plugin: PluginMeta {
                name: "test-plugin".to_string(),
                version: "1.0.0".to_string(),
                plugin_type: "adapter".to_string(),
            },
            permissions: Permission {
                entities: vec!["light.*".to_string()],
                capabilities: vec!["network".to_string()],
            },
        }
    }

    #[tokio::test]
    async fn test_manager_creation() {
        let engine = PluginEngine::with_default_config().unwrap();
        let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
        let manager = PluginManager::new(Arc::new(engine), read_model);
        assert_eq!(manager.list_plugins().await.len(), 0);
    }

    #[tokio::test]
    async fn test_persist_plugin_state() {
        let engine = PluginEngine::with_default_config().unwrap();
        let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
        let manager = PluginManager::new(Arc::new(engine), read_model);

        let blob = vec![1u8, 2, 3, 4];
        manager.persist_plugin_state(1, blob.clone()).await.unwrap();

        assert_eq!(manager.get_plugin_state(1).await, Some(blob));
    }

    #[tokio::test]
    async fn test_persist_state_exceeds_limit() {
        let engine = PluginEngine::with_default_config().unwrap();
        let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
        let manager = PluginManager::new(Arc::new(engine), read_model);

        let blob = vec![0u8; STATE_BLOB_MAX_SIZE + 1];
        let result = manager.persist_plugin_state(1, blob).await;
        assert!(result.is_err());
    }
}
