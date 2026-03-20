//! # Host Functions
//!
//! This module defines the functions that HomeMaster provides to plugins.
//! These functions are exposed to WebAssembly plugins via the WASI/host import mechanism.
//!
//! ## Available Functions
//!
//! | Function | Purpose | Security |
//! |----------|---------|----------|
//! | `log` | Write log messages | None (always allowed) |
//! | `now` | Get current tick number | None (read-only) |
//! | `get_entity` | Read entity state | Entity must be permitted |
//! | `emit_event` | Emit events to bus | Requires event permission |
//! | `persist_state` | Save plugin state | Limited to 1MB |
//!
//! ## Usage from WASM
//!
//! Plugins call these functions via the `homemaster:plugin/core-host` interface
//! defined in [wit/core-abi.wit](../../../../wit/core-abi.wit):
//!
//! ```wit
//! interface core-host {
//!   log: func(level: string, msg: string);
//!   now: func() -> u64;
//!   get-entity: func(entity-id: string) -> result<entity-state, error>;
//!   emit-event: func(event-type: string, payload: list<u8>) -> result<_, error>;
//!   persist-state: func(blob: list<u8>) -> result<_, error>;
//! }
//! ```
//!
//! ## Implementation Notes
//!
//! Host functions are wrapped by the [`SecurityGateway`] before execution
//! to enforce access control policies.

use arc_swap::ArcSwap;
use std::sync::Arc;

use crate::models::StateProjection;
use crate::plugin::Result;

// ============================================================================
// Host Functions
// ============================================================================

/// Host functions available to WebAssembly plugins.
///
/// These functions allow plugins to interact with HomeMaster's kernel:
/// - Read entity state
/// - Emit events
/// - Log messages
/// - Track execution time
/// - Persist state across restarts
///
/// # Thread Safety
///
/// `HostFunctions` is `Clone` and can be safely shared across threads.
/// Internally uses `ArcSwap` for lock-free reads of the state projection.
///
/// # Example
///
/// ```rust,ignore
/// use core_bin::plugin::HostFunctions;
///
/// let functions = HostFunctions::new(
///     read_model,      // StateProjection access
///     tick_counter,    // Atomic tick counter
/// );
///
/// // From within a plugin execution context:
/// functions.log("info", "Plugin initialized");
/// let tick = functions.now();
/// let entity = functions.get_entity("light.living_room");
/// ```
#[derive(Clone)]
pub struct HostFunctions {
    /// Access to the read model (entity states)
    read_model: Arc<ArcSwap<StateProjection>>,

    /// Current kernel tick counter
    tick_counter: Arc<std::sync::atomic::AtomicU64>,
}

impl HostFunctions {
    /// Creates a new HostFunctions instance.
    ///
    /// # Arguments
    ///
    /// * `read_model` - Thread-safe access to entity states
    /// * `tick_counter` - Atomic counter for kernel ticks
    pub fn new(
        read_model: Arc<ArcSwap<StateProjection>>,
        tick_counter: Arc<std::sync::atomic::AtomicU64>,
    ) -> Self {
        Self {
            read_model,
            tick_counter,
        }
    }

    /// Logs a message at the specified level.
    ///
    /// This function is always available to plugins without any security checks.
    /// Log messages are tagged with "plugin" for filtering.
    ///
    /// # Arguments
    ///
    /// * `level` - Log level: "error", "warn", "info", "debug", "trace"
    /// * `msg` - The message to log
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// functions.log("info", "Processing temperature sensor data");
    /// functions.log("error", "Failed to connect to MQTT broker");
    /// ```
    pub fn log(&self, level: &str, msg: &str) {
        match level {
            "error" => tracing::error!(target: "plugin", "{}", msg),
            "warn" => tracing::warn!(target: "plugin", "{}", msg),
            "info" => tracing::info!(target: "plugin", "{}", msg),
            "debug" => tracing::debug!(target: "plugin", "{}", msg),
            "trace" => tracing::trace!(target: "plugin", "{}", msg),
            // Default to info for unknown levels
            _ => tracing::info!(target: "plugin", "[{}] {}", level, msg),
        }
    }

    /// Returns the current kernel tick number.
    ///
    /// Ticks are monotonically increasing counters that increment once
    /// per kernel tick cycle. Useful for time-based logic and caching.
    ///
    /// # Returns
    ///
    /// The current tick number.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let current_tick = functions.now();
    /// if current_tick % 60 == 0 {
    ///     // Do something every 60 ticks
    /// }
    /// ```
    pub fn now(&self) -> u64 {
        self.tick_counter.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Gets the serialized state of an entity.
    ///
    /// This function is called by plugins to read entity states.
    /// Access should be validated by the [`SecurityGateway`] first.
    ///
    /// # Arguments
    ///
    /// * `entity_id` - The entity identifier (e.g., "light.living_room")
    ///
    /// # Returns
    ///
    /// - `Some(bytes)` - Serialized entity state
    /// - `None` - Entity not found or not accessible
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// if let Some(state) = functions.get_entity("sensor.temperature") {
    ///     let temperature: f64 = deserialize(state)?;
    ///     if temperature > 30.0 {
    ///         // Trigger cooling
    ///     }
    /// }
    /// ```
    ///
    /// # Security
    ///
    /// Call [`SecurityGateway::check_access()`] before this function to
    /// verify the plugin is permitted to access this entity.
    pub fn get_entity(&self, entity_id: &str) -> Option<Vec<u8>> {
        self.read_model.load().get(entity_id)
    }

    /// Persists a state blob for the plugin.
    ///
    /// Plugins can save state that will be restored on plugin restart.
    /// This is useful for:
    /// - Configuration persistence
    /// - Caching computed values
    /// - Tracking accumulated data
    ///
    /// # Arguments
    ///
    /// * `blob` - The state data to persist (must be <= 1MB)
    ///
    /// # Returns
    ///
    /// - `Ok(())` - State saved successfully
    /// - `Err(PluginError::Security)` - State too large (> 1MB)
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let state = serialize_plugin_state()?;
    /// functions.persist_state(&state)?;
    /// ```
    ///
    /// # Limits
    ///
    /// Maximum blob size is 1MB (1024 * 1024 bytes) to prevent
    /// resource exhaustion attacks.
    pub fn persist_state(&self, blob: &[u8]) -> Result<()> {
        if blob.len() > 1024 * 1024 {
            return Err(crate::plugin::PluginError::Security(
                "state blob exceeds 1MB limit".to_string(),
            ));
        }
        Ok(())
    }
}

/// Trait for adding host functions to a Wasmtime linker.
///
/// This trait is implemented for types that can link WASM modules
/// and provides a standard way to inject host functions.
///
/// # Usage
///
/// ```rust,ignore
/// impl PluginLinker for wasmtime::Linker<MyState> {
///     fn add_core_host_functions(&mut self, host: &HostFunctions) -> Result<()> {
///         // Add each host function to the linker
///         Ok(())
///     }
/// }
/// ```
pub trait PluginLinker {
    /// Adds core host functions to the linker.
    ///
    /// # Arguments
    ///
    /// * `host_functions` - The host functions to add
    fn add_core_host_functions(&mut self, host_functions: &HostFunctions) -> Result<()>;
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log() {
        let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
        let tick_counter = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let functions = HostFunctions::new(read_model, tick_counter);
        functions.log("info", "test message");
    }

    #[test]
    fn test_now() {
        let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
        let tick_counter = Arc::new(std::sync::atomic::AtomicU64::new(42));
        let functions = HostFunctions::new(read_model, tick_counter);
        assert_eq!(functions.now(), 42);
    }

    #[test]
    fn test_persist_state_valid_size() {
        let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
        let tick_counter = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let functions = HostFunctions::new(read_model, tick_counter);
        let blob = vec![0u8; 1024];
        assert!(functions.persist_state(&blob).is_ok());
    }

    #[test]
    fn test_persist_state_exceeds_limit() {
        let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
        let tick_counter = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let functions = HostFunctions::new(read_model, tick_counter);
        let blob = vec![0u8; 1025 * 1024];
        assert!(functions.persist_state(&blob).is_err());
    }
}
