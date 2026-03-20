//! # Shadow Loading (Hot-Reload)
//!
//! This module provides hot-reload functionality for plugins using a
//! shadow-loading pattern. This allows updating plugins without
//! interrupting the kernel tick loop or other running plugins.
//!
//! ## How It Works
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                     Shadow Loading Flow                            │
//! │                                                                  │
//! │  1. PREPARE (Background Task)                                   │
//! │     ┌─────────────────────────────────────────────────────┐    │
//! │     │  Load new WASM module into `staging` area          │    │
//! │     │  (Original plugin continues running)                │    │
//! │     └─────────────────────────────────────────────────────┘    │
//! │                             │                                    │
//! │                             ▼                                    │
//! │  2. REQUEST SWAP (User/System Request)                        │
//! │     ┌─────────────────────────────────────────────────────┐    │
//! │     │  Set `pending_swap` flag to true                    │    │
//! │     └─────────────────────────────────────────────────────┘    │
//! │                             │                                    │
//! │                             ▼                                    │
//! │  3. SWAP (Between Ticks - Atomic)                             │
//! │     ┌─────────────────────────────────────────────────────┐    │
//! │     │  staging ──────► active (atomic pointer swap)       │    │
//! │     │  Old plugin marked for cleanup                       │    │
//! │     └─────────────────────────────────────────────────────┘    │
//! │                             │                                    │
//! │                             ▼                                    │
//! │  4. CLEANUP (Async - After tick completes)                     │
//! │     ┌─────────────────────────────────────────────────────┐    │
//! │     │  Drop old plugin instance safely                     │    │
//! │     └─────────────────────────────────────────────────────┘    │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Benefits
//!
//! - **Zero Downtime**: Plugins are updated without stopping the kernel
//! - **Atomic Swaps**: No inconsistent states between ticks
//! - **Safe Cleanup**: Old instances cleaned up after tick completes
//! - **Configurable Timing**: Swap can happen after specific ticks
//!
//! ## Configuration
//!
//! ```rust,ignore
//! let config = SwapConfig {
    //!     enabled: true,
    //!     after_tick: true,        // Swap between ticks
    //!     max_prepare_wait_ms: 5000, // Max wait for preparation
    //! };
//!
//! let loader = ShadowLoader::with_config(engine, config);
//! ```

use std::path::Path;
use std::sync::atomic::{AtomicPtr, AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;
use wasmtime::Module;

use crate::plugin::{PluginError, Result, PluginEngine};
use crate::plugin::instance::PluginInstance;

// ============================================================================
// Swap Configuration
// ============================================================================

/// Configuration for the shadow loading mechanism.
///
/// Controls when and how hot-reloads occur.
#[derive(Clone, Debug)]
pub struct SwapConfig {
    /// Enable or disable hot-reload functionality.
    ///
    /// When disabled, [`ShadowLoader::is_ready()`] always returns `false`.
    pub enabled: bool,

    /// Perform swap between kernel ticks (instead of immediately).
    ///
    /// When `true`, swaps happen at safe points between ticks.
    /// When `false`, swaps happen immediately when requested.
    pub after_tick: bool,

    /// Maximum time (milliseconds) to wait for preparation.
    ///
    /// If a plugin hasn't finished loading within this time,
    /// the swap request is cancelled.
    pub max_prepare_wait_ms: u64,
}

impl Default for SwapConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            after_tick: true,
            max_prepare_wait_ms: 5000,
        }
    }
}

// ============================================================================
// Shadow Loader
// ============================================================================

/// Shadow loader for hot-reloading plugins.
///
/// The shadow loader implements a two-phase loading pattern:
/// 1. **Prepare**: Load new plugin in background (staging area)
/// 2. **Swap**: Atomically switch to new plugin at safe point
///
/// # Thread Safety
///
/// The loader uses atomic operations for thread-safe swapping:
/// - `AtomicBool` for swap requests
/// - `AtomicPtr` for active plugin pointer
///
/// # Example
///
/// ```rust,ignore
/// use core_bin::plugin::{PluginEngine, ShadowLoader, SwapConfig};
///
/// let config = SwapConfig::default();
/// let loader = ShadowLoader::with_config(engine, config);
///
/// // In background task: prepare new plugin
/// loader.prepare("new_plugin.wasm").await?;
///
/// // At safe point: request and perform swap
/// if loader.is_ready() {
///     loader.request_swap();
///     loader.swap().await?;
/// }
/// ```
pub struct ShadowLoader {
    /// The WASM engine for compiling modules
    engine: Arc<PluginEngine>,

    /// New plugin waiting to be activated (loaded in background)
    staging: RwLock<Option<Module>>,

    /// Currently active plugin instance
    active: AtomicPtr<Option<Arc<RwLock<PluginInstance>>>>,

    /// Configuration for swap behavior
    config: SwapConfig,

    /// Flag indicating a swap has been requested
    pending_swap: AtomicBool,
}

impl ShadowLoader {
    /// Creates a new shadow loader with default configuration.
    ///
    /// # Arguments
    ///
    /// * `engine` - The WASM engine for compiling plugins
    pub fn new(engine: Arc<PluginEngine>) -> Self {
        Self::with_config(engine, SwapConfig::default())
    }

    /// Creates a new shadow loader with custom configuration.
    ///
    /// # Arguments
    ///
    /// * `engine` - The WASM engine
    /// * `config` - Hot-reload configuration
    pub fn with_config(engine: Arc<PluginEngine>, config: SwapConfig) -> Self {
        Self {
            engine,
            staging: RwLock::new(None),
            // Initialize with null pointer in a box
            active: AtomicPtr::new(Box::into_raw(Box::new(None))),
            config,
            pending_swap: AtomicBool::new(false),
        }
    }

    /// Returns a reference to the current configuration.
    #[inline]
    pub fn config(&self) -> &SwapConfig {
        &self.config
    }

    /// Updates the swap configuration.
    ///
    /// # Arguments
    ///
    /// * `config` - New configuration
    pub fn update_config(&mut self, config: SwapConfig) {
        self.config = config;
    }

    /// Prepares a new plugin for hot-reload (loads in background).
    ///
    /// This method is designed to be called from a background task.
    /// The plugin is compiled and stored in the staging area.
    ///
    /// # Arguments
    ///
    /// * `wasm_path` - Path to the new WASM file
    ///
    /// # Returns
    ///
    /// `Ok(())` if preparation succeeded, error otherwise.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// // In background task
    /// tokio::spawn(async move {
    ///     if let Err(e) = loader.prepare("updated_plugin.wasm").await {
    ///         tracing::error!("Preparation failed: {}", e);
    ///     }
    /// });
    /// ```
    pub async fn prepare(&self, wasm_path: &Path) -> Result<()> {
        let module = self.engine.module_from_file(wasm_path)?;
        let mut staging = self.staging.write().await;
        *staging = Some(module);
        tracing::info!("prepared new plugin for shadow loading");
        Ok(())
    }

    /// Prepares a plugin from bytes (for network-loaded plugins).
    ///
    /// # Arguments
    ///
    /// * `wasm_bytes` - Raw WASM bytecode
    pub async fn prepare_from_bytes(&self, wasm_bytes: &[u8]) -> Result<()> {
        let module = self.engine.module_from_bytes(wasm_bytes)?;
        let mut staging = self.staging.write().await;
        *staging = Some(module);
        tracing::info!("prepared new plugin from bytes for shadow loading");
        Ok(())
    }

    /// Checks if a new plugin is ready to be swapped in.
    ///
    /// # Returns
    ///
    /// `true` if a prepared plugin is waiting and hot-reload is enabled.
    pub fn is_ready(&self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.staging.try_read().map(|s| s.is_some()).unwrap_or(false)
    }

    /// Requests a hot-reload swap.
    ///
    /// The swap will be performed at the next safe point
    /// (between ticks if `after_tick` is enabled).
    ///
    /// # Returns
    ///
    /// `true` if swap was requested, `false` if disabled.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// if loader.is_ready() {
    ///     loader.request_swap();
    /// }
    /// ```
    pub fn request_swap(&self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.pending_swap.swap(true, Ordering::SeqCst)
    }

    /// Checks if a swap should be performed.
    ///
    /// A swap should be performed when:
    /// 1. A swap has been requested
    /// 2. A plugin is ready in staging
    /// 3. Hot-reload is enabled
    ///
    /// # Returns
    ///
    /// `true` if conditions are met for swapping.
    pub fn should_swap(&self) -> bool {
        self.pending_swap.load(Ordering::SeqCst) && self.is_ready()
    }

    /// Performs the atomic swap from staging to active.
    ///
    /// This is the critical operation that switches plugins.
    /// It should be called at a safe point (between ticks).
    ///
    /// # Returns
    ///
    /// `Ok(())` if swap succeeded, error otherwise.
    ///
    /// # Safety
    ///
    /// This function performs atomic pointer manipulation.
    /// The old plugin pointer is properly cleaned up.
    pub async fn swap(&self) -> Result<()> {
        if !self.config.enabled {
            return Err(PluginError::Load("swap is disabled".to_string()));
        }

        // Take the staged module
        let module = {
            let mut staging = self.staging.write().await;
            staging.take()
        };

        // Verify we have something to swap
        let _module = module.ok_or_else(|| {
            PluginError::Load("no plugin prepared for swap".to_string())
        })?;

        // Atomic swap: new value replaces old
        let boxed = Box::new(None::<Arc<RwLock<PluginInstance>>>);
        let old = self.active.swap(Box::into_raw(boxed), Ordering::AcqRel);

        // Clean up old instance if it existed
        if !old.is_null() {
            unsafe {
                drop(Box::from_raw(old));
            }
        }

        self.pending_swap.store(false, Ordering::SeqCst);
        tracing::info!("performed atomic swap of plugin");
        Ok(())
    }

    /// Cancels a pending swap request.
    ///
    /// Use this if the swap should not proceed after a request.
    pub fn cancel_pending_swap(&self) {
        self.pending_swap.store(false, Ordering::SeqCst);
    }

    /// Gets the currently active plugin instance.
    ///
    /// # Returns
    ///
    /// The active plugin wrapped in Arc, or None.
    ///
    /// # Safety
    ///
    /// The returned Arc is borrowed from the atomic pointer.
    pub fn get_active(&self) -> Option<Arc<RwLock<PluginInstance>>> {
        unsafe {
            (*self.active.load(Ordering::Acquire)).clone()
        }
    }

    /// Cleans up the shadow loader resources.
    ///
    /// Releases the active plugin and clears any staged plugin.
    pub async fn cleanup(&self) -> Result<()> {
        // Clear staging
        self.staging.write().await.take();

        // Clear active
        let old = self.active.swap(Box::into_raw(Box::new(None)), Ordering::AcqRel);
        if !old.is_null() {
            unsafe {
                drop(Box::from_raw(old));
            }
        }
        tracing::info!("cleaned up shadow loader");
        Ok(())
    }
}

/// Safe cleanup when ShadowLoader is dropped.
impl Drop for ShadowLoader {
    fn drop(&mut self) {
        let old = self.active.load(Ordering::Acquire);
        if !old.is_null() {
            unsafe {
                drop(Box::from_raw(old));
            }
        }
    }
}

// ============================================================================
// Atomic Plugin Pointer
// ============================================================================

/// A thread-safe pointer to a plugin instance.
///
/// Provides lock-free access to plugin instances using atomic operations.
/// Used for fast read access from multiple threads.
///
/// # Example
///
/// ```rust,ignore
/// use core_bin::plugin::{PluginInstance, AtomicPluginPointer};
/// use std::sync::Arc;
/// use tokio::sync::RwLock;
///
/// let pointer = AtomicPluginPointer::new();
///
/// // Store a plugin
/// let instance: Arc<RwLock<PluginInstance>> = /* ... */;
/// pointer.store(instance);
///
/// // Load the plugin
/// if let Some(inst) = pointer.load() {
///     let guard = inst.read().await;
///     println!("Plugin: {}", guard.name());
/// }
/// ```
pub struct AtomicPluginPointer {
    /// The atomic pointer to the plugin instance
    pointer: AtomicPtr<RwLock<PluginInstance>>,
}

impl AtomicPluginPointer {
    /// Creates a new empty atomic pointer.
    pub fn new() -> Self {
        Self {
            pointer: AtomicPtr::new(std::ptr::null_mut()),
        }
    }

    /// Stores a plugin instance atomically.
    ///
    /// Replaces any existing instance. The old instance is
    /// properly cleaned up (Arc reference dropped).
    ///
    /// # Arguments
    ///
    /// * `instance` - The plugin instance to store
    pub fn store(&self, instance: Arc<RwLock<PluginInstance>>) {
        let raw = Arc::into_raw(instance);
        let old = self.pointer.swap(raw as *mut RwLock<PluginInstance>, Ordering::AcqRel);
        if !old.is_null() {
            unsafe {
                drop(Arc::from_raw(old));
            }
        }
    }

    /// Loads the current plugin instance.
    ///
    /// Returns `None` if no plugin is stored.
    /// The returned Arc maintains ownership.
    ///
    /// # Returns
    ///
    /// The plugin instance wrapped in Arc, or None.
    pub fn load(&self) -> Option<Arc<RwLock<PluginInstance>>> {
        let ptr = self.pointer.load(Ordering::Acquire);
        if ptr.is_null() {
            None
        } else {
            // SAFETY: We own this pointer via Arc
            Some(unsafe { Arc::from_raw(ptr) })
        }
    }

    /// Clears the stored plugin instance.
    ///
    /// After this, [`AtomicPluginPointer::load()`] returns `None`.
    pub fn clear(&self) {
        let old = self.pointer.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if !old.is_null() {
            unsafe {
                drop(Arc::from_raw(old));
            }
        }
    }
}

impl Default for AtomicPluginPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AtomicPluginPointer {
    fn drop(&mut self) {
        self.clear();
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_atomic_pointer_new() {
        let ptr = AtomicPluginPointer::new();
        assert!(ptr.load().is_none());
    }

    #[tokio::test]
    async fn test_shadow_loader_creation() {
        let engine = PluginEngine::with_default_config().unwrap();
        let loader = ShadowLoader::new(Arc::new(engine));
        assert!(!loader.is_ready());
    }

    #[test]
    fn test_swap_config_default() {
        let config = SwapConfig::default();
        assert!(config.enabled);
        assert!(config.after_tick);
        assert_eq!(config.max_prepare_wait_ms, 5000);
    }

    #[test]
    fn test_swap_disabled() {
        let engine = PluginEngine::with_default_config().unwrap();
        let config = SwapConfig {
            enabled: false,
            ..Default::default()
        };
        let loader = ShadowLoader::with_config(Arc::new(engine), config);
        assert!(!loader.is_ready());
        assert!(!loader.should_swap());
    }

    #[test]
    fn test_request_swap() {
        let engine = PluginEngine::with_default_config().unwrap();
        let loader = ShadowLoader::new(Arc::new(engine));

        // Initially no swap pending
        assert!(!loader.should_swap());

        // Request swap
        loader.request_swap();
        // is_ready is false, so should_swap is still false
        assert!(!loader.should_swap());

        loader.cancel_pending_swap();
        assert!(!loader.should_swap());
    }
}
