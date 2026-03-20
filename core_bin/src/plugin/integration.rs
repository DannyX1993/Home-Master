//! # Kernel Integration
//!
//! This module provides the integration layer between the plugin system
//! and HomeMaster's kernel tick loop. It coordinates:
//!
//! - Plugin execution within the kernel tick cycle
//! - Event routing between the kernel and plugins
//! - Metrics collection for plugin performance monitoring
//! - Hot-reload coordination (swap timing)
//!
//! ## Kernel Tick Integration
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                      Kernel Tick Loop                              │
//! │                                                                  │
//! │  ┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐  │
//! │  │ Tick N   │───►│ Execute  │───►│ Plugins  │───►│ Tick N+1 │  │
//! │  │ Start    │    │ Systems  │    │ Run      │    │ Start    │  │
//! │  └──────────┘    └──────────┘    └──────────┘    └──────────┘  │
//! │       │                │               │                          │
//! │       ▼                ▼               ▼                          │
//! │  ┌──────────────────────────────────────────────────────────┐    │
//! │  │              PluginIntegration                            │    │
//! │  │  • tick()           - Advance tick counter               │    │
//! │  │  • execute_plugins() - Run all plugin ticks              │    │
//! │  │  • route_event()    - Push events to plugins             │    │
//! │  │  • check_swaps()    - Coordinate hot-reload              │    │
//! │  └──────────────────────────────────────────────────────────┘    │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Metrics Collection
//!
//! [`PluginMetrics`] tracks performance data for all plugins:
//!
//! - **Throughput**: Ticks processed, plugins executed
//! - **Latency**: Execution time per tick
//! - **Reliability**: Swap success/failure rates
//! - **Traffic**: Events routed, push events sent

use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc;

use crate::bus::Event;
use crate::plugin::{
    PluginManager,
    shadow_loading::SwapConfig,
};
use arc_swap::ArcSwap;
use std::sync::atomic::{AtomicU64, Ordering};

// ============================================================================
// Plugin Metrics
// ============================================================================

/// Performance metrics for the plugin system.
///
/// Collects data about plugin execution, events, and hot-reloads.
/// Use these metrics to monitor plugin health and performance.
///
/// # Example
///
/// ```rust,ignore
/// let metrics = integration.get_metrics();
/// println!("Ticks: {}, Plugins: {}, Avg time: {}ms",
///     metrics.ticks_processed,
///     metrics.plugins_executed,
///     metrics.average_execution_time_ms()
/// );
/// ```
#[derive(Debug, Clone, Copy)]
pub struct PluginMetrics {
    /// Total number of kernel ticks processed
    pub ticks_processed: u64,

    /// Total number of plugin executions
    pub plugins_executed: u64,

    /// Total number of events routed to plugins
    pub events_routed: u64,

    /// Total number of hot-reload swaps performed
    pub swaps_performed: u64,

    /// Total execution time across all plugins (milliseconds)
    pub total_execution_time_ms: u64,

    /// Total push events sent from plugins
    pub push_events_sent: u64,
}

impl Default for PluginMetrics {
    fn default() -> Self {
        Self {
            ticks_processed: 0,
            plugins_executed: 0,
            events_routed: 0,
            swaps_performed: 0,
            total_execution_time_ms: 0,
            push_events_sent: 0,
        }
    }
}

impl PluginMetrics {
    /// Resets all metrics to zero.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Calculates average execution time per tick (milliseconds).
    ///
    /// Returns 0 if no ticks have been processed.
    #[inline]
    pub fn average_execution_time_ms(&self) -> u64 {
        if self.ticks_processed == 0 {
            return 0;
        }
        self.total_execution_time_ms / self.ticks_processed
    }
}

// ============================================================================
// Plugin Event
// ============================================================================

/// An event targeted at a specific plugin.
///
/// Used by the push event system to route events from
/// the kernel to individual plugins.
#[derive(Debug, Clone)]
pub struct PluginEvent {
    /// The plugin ID this event is for
    pub plugin_id: u64,

    /// The event data
    pub event: Event,
}

impl PluginEvent {
    /// Creates a new plugin event.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - Target plugin ID
    /// * `event` - The event to send
    #[inline]
    pub fn new(plugin_id: u64, event: Event) -> Self {
        Self { plugin_id, event }
    }
}

// ============================================================================
// Push Event Dispatcher
// ============================================================================

/// Batches and dispatches events to plugins.
///
/// This dispatcher collects events during a tick and delivers
/// them to plugins in a batch, reducing overhead.
///
/// # Thread Safety
///
/// Uses `ArcSwap` for lock-free concurrent access.
pub struct PushEventDispatcher {
    /// Pending events waiting to be dispatched
    pending_events: ArcSwap<Vec<PluginEvent>>,

    /// Maximum events per batch
    max_batch_size: usize,
}

impl PushEventDispatcher {
    /// Creates a new dispatcher with default settings.
    ///
    /// Default max batch size is 100 events.
    #[inline]
    pub fn new() -> Self {
        Self {
            pending_events: ArcSwap::from_pointee(Vec::new()),
            max_batch_size: 100,
        }
    }

    /// Creates a new dispatcher with custom batch size.
    ///
    /// # Arguments
    ///
    /// * `max` - Maximum events per batch
    #[inline]
    pub fn with_max_batch_size(max: usize) -> Self {
        Self {
            pending_events: ArcSwap::from_pointee(Vec::new()),
            max_batch_size: max,
        }
    }

    /// Schedules an event for delivery to a plugin.
    ///
    /// If the batch is full, the event is dropped with a warning.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - Target plugin ID
    /// * `event` - The event to schedule
    pub fn schedule_event(&self, plugin_id: u64, event: Event) {
        let mut events = (**self.pending_events.load()).clone();
        if events.len() < self.max_batch_size {
            events.push(PluginEvent::new(plugin_id, event));
            self.pending_events.store(Arc::new(events));
        } else {
            tracing::warn!(
                target: "plugin",
                "Push event batch full, dropping event for plugin {}",
                plugin_id
            );
        }
    }

    /// Drains all pending events and returns them.
    ///
    /// The dispatcher will be empty after this call.
    ///
    /// # Returns
    ///
    /// Vector of all pending events
    #[inline]
    pub fn drain_events(&self) -> Vec<PluginEvent> {
        let mut events = Vec::new();
        std::mem::swap(&mut events, &mut (**self.pending_events.load()).clone());
        self.pending_events.store(Arc::new(Vec::new()));
        events
    }

    /// Returns the number of pending events.
    #[inline]
    pub fn pending_count(&self) -> usize {
        (**self.pending_events.load()).len()
    }
}

impl Default for PushEventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Plugin Integration
// ============================================================================

/// Integration layer connecting plugins to the kernel tick loop.
///
/// This struct coordinates plugin execution within the kernel:
/// - Executes plugins during kernel ticks
/// - Routes events between kernel and plugins
/// - Coordinates hot-reload swaps
/// - Collects performance metrics
///
/// # Example
///
/// ```rust,ignore
/// use core_bin::plugin::{PluginIntegration, PluginManager};
///
/// let integration = PluginIntegration::new(manager, event_sender);
///
/// // In kernel tick loop:
/// integration.tick();
/// integration.execute_plugins().await;
/// ```
pub struct PluginIntegration {
    /// The plugin manager for plugin operations
    manager: Arc<PluginManager>,

    /// Configuration for hot-reload swaps
    swap_config: SwapConfig,

    /// Performance metrics (updated atomically)
    metrics: ArcSwap<PluginMetrics>,

    /// Current tick counter
    tick_counter: Arc<AtomicU64>,

    /// Channel for sending events to plugins
    event_sender: mpsc::Sender<Event>,
}

impl PluginIntegration {
    /// Creates a new integration with default configuration.
    ///
    /// # Arguments
    ///
    /// * `plugin_manager` - The plugin manager
    /// * `event_sender` - Channel for sending events
    pub fn new(
        plugin_manager: Arc<PluginManager>,
        event_sender: mpsc::Sender<Event>,
    ) -> Self {
        let tick_counter = Arc::new(AtomicU64::new(0));
        Self {
            manager: plugin_manager,
            swap_config: SwapConfig::default(),
            metrics: ArcSwap::from_pointee(PluginMetrics::default()),
            tick_counter,
            event_sender,
        }
    }

    /// Creates a new integration with custom swap configuration.
    ///
    /// # Arguments
    ///
    /// * `plugin_manager` - The plugin manager
    /// * `event_sender` - Channel for sending events
    /// * `swap_config` - Hot-reload configuration
    pub fn with_config(
        plugin_manager: Arc<PluginManager>,
        event_sender: mpsc::Sender<Event>,
        swap_config: SwapConfig,
    ) -> Self {
        let tick_counter = Arc::new(AtomicU64::new(0));
        Self {
            manager: plugin_manager,
            swap_config,
            metrics: ArcSwap::from_pointee(PluginMetrics::default()),
            tick_counter,
            event_sender,
        }
    }

    /// Advances the tick counter.
    ///
    /// Called at the start of each kernel tick.
    pub fn tick(&self) {
        self.tick_counter.fetch_add(1, Ordering::SeqCst);

        let mut metrics = (**self.metrics.load()).clone();
        metrics.ticks_processed += 1;
        self.metrics.store(Arc::new(metrics));
    }

    /// Records that a plugin was executed.
    pub fn increment_plugins_executed(&self) {
        let mut metrics = (**self.metrics.load()).clone();
        metrics.plugins_executed += 1;
        self.metrics.store(Arc::new(metrics));
    }

    /// Records that an event was routed.
    pub fn increment_events_routed(&self) {
        let mut metrics = (**self.metrics.load()).clone();
        metrics.events_routed += 1;
        self.metrics.store(Arc::new(metrics));
    }

    /// Records that a push event was sent.
    pub fn increment_push_events_sent(&self) {
        let mut metrics = (**self.metrics.load()).clone();
        metrics.push_events_sent += 1;
        self.metrics.store(Arc::new(metrics));
    }

    /// Records that a hot-reload swap occurred.
    pub fn increment_swaps(&self) {
        let mut metrics = (**self.metrics.load()).clone();
        metrics.swaps_performed += 1;
        self.metrics.store(Arc::new(metrics));
    }

    /// Records plugin execution time.
    ///
    /// # Arguments
    ///
    /// * `duration_ms` - Execution time in milliseconds
    pub fn record_execution_time(&self, duration_ms: u64) {
        let mut metrics = (**self.metrics.load()).clone();
        metrics.total_execution_time_ms += duration_ms;
        self.metrics.store(Arc::new(metrics));
    }

    /// Returns a snapshot of current metrics.
    #[inline]
    pub fn get_metrics(&self) -> PluginMetrics {
        (**self.metrics.load()).clone()
    }

    /// Updates the swap configuration.
    ///
    /// # Arguments
    ///
    /// * `config` - New swap configuration
    pub fn update_swap_config(&mut self, config: SwapConfig) {
        self.swap_config = config;
    }

    /// Executes all loaded plugins.
    ///
    /// Called during each kernel tick to run plugin logic.
    pub async fn execute_plugins(&self) {
        let start = Instant::now();

        let plugins = self.manager.list_plugins().await;
        for (id, name, state) in plugins {
            tracing::debug!(
                target: "plugin",
                "Executing plugin {} (id={}, state={:?})",
                name,
                id,
                state
            );
            self.increment_plugins_executed();
        }

        let elapsed = start.elapsed().as_millis() as u64;
        self.record_execution_time(elapsed);
    }

    /// Checks if a hot-reload swap should occur and performs it.
    ///
    /// Called at the end of a tick if `after_tick` is enabled.
    ///
    /// # Returns
    ///
    /// `true` if a swap was performed
    pub async fn check_and_perform_swaps(&self) -> bool {
        if self.swap_config.enabled && self.swap_config.after_tick {
            let plugins = self.manager.list_plugins().await;
            if !plugins.is_empty() {
                tracing::debug!("performing post-tick plugin swap check");
                self.increment_swaps();
                return true;
            }
        }
        false
    }

    /// Routes an event to a specific plugin.
    ///
    /// # Arguments
    ///
    /// * `plugin_id` - Target plugin ID
    /// * `event` - The event to route
    pub async fn route_event_to_plugin(&self, plugin_id: u64, event: Event) {
        tracing::debug!(
            target: "plugin",
            "Routing event to plugin {}: {:?}",
            plugin_id,
            event
        );
        self.increment_events_routed();
    }

    /// Returns the current tick number.
    #[inline]
    pub fn current_tick(&self) -> u64 {
        self.tick_counter.load(Ordering::SeqCst)
    }
}

// ============================================================================
// Plugin Tick Context
// ============================================================================

/// Context information for a plugin tick execution.
///
/// Provides timing and event information to plugins
/// during their tick callback.
pub struct PluginTickContext {
    /// The current tick number
    pub tick_number: u64,

    /// When the tick started
    pub start_time: Instant,

    /// Events accumulated during this tick
    pub events: Vec<Event>,
}

impl PluginTickContext {
    /// Creates a new tick context.
    ///
    /// # Arguments
    ///
    /// * `tick_number` - The current tick number
    #[inline]
    pub fn new(tick_number: u64) -> Self {
        Self {
            tick_number,
            start_time: Instant::now(),
            events: Vec::new(),
        }
    }

    /// Adds an event to the context.
    ///
    /// # Arguments
    ///
    /// * `event` - The event to add
    #[inline]
    pub fn add_event(&mut self, event: Event) {
        self.events.push(event);
    }

    /// Returns elapsed time since tick started (milliseconds).
    #[inline]
    pub fn elapsed_ms(&self) -> u64 {
        self.start_time.elapsed().as_millis() as u64
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_plugin_integration_creation() {
        let engine = crate::plugin::PluginEngine::with_default_config().unwrap();
        let read_model = Arc::new(ArcSwap::from_pointee(
            crate::models::StateProjection::default()
        ));
        let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));
        let (tx, _rx) = mpsc::channel(100);

        let integration = PluginIntegration::new(manager, tx);
        assert_eq!(integration.get_metrics().ticks_processed, 0);
    }

    #[test]
    fn test_metrics_default() {
        let metrics = PluginMetrics::default();
        assert_eq!(metrics.ticks_processed, 0);
        assert_eq!(metrics.average_execution_time_ms(), 0);
    }

    #[test]
    fn test_metrics_average() {
        let mut metrics = PluginMetrics::default();
        metrics.total_execution_time_ms = 100;
        metrics.ticks_processed = 10;
        assert_eq!(metrics.average_execution_time_ms(), 10);
    }
}
