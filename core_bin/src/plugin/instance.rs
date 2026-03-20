use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use wasmtime::Module;

use crate::plugin::Manifest;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginState {
    Loading,
    Initializing,
    Running,
    ShuttingDown,
    Failed,
    Terminated,
}

pub struct PluginInstance {
    id: u64,
    name: String,
    manifest: Manifest,
    module: Module,
    state: PluginState,
    is_adapter: bool,
    tick_counter: AtomicU64,
    is_shutdown: AtomicBool,
    exported_functions: std::sync::RwLock<HashMap<String, bool>>,
}

impl PluginInstance {
    pub fn new(id: u64, name: String, manifest: Manifest, module: Module) -> Self {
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

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn state(&self) -> PluginState {
        self.state
    }

    pub fn is_adapter(&self) -> bool {
        self.is_adapter
    }

    pub fn is_shutdown(&self) -> bool {
        self.is_shutdown.load(Ordering::SeqCst)
    }

    pub fn tick_counter(&self) -> u64 {
        self.tick_counter.load(Ordering::SeqCst)
    }

    pub fn increment_tick(&self) {
        self.tick_counter.fetch_add(1, Ordering::SeqCst);
    }

    pub fn set_state(&mut self, state: PluginState) {
        self.state = state;
    }

    pub fn can_access_entity(&self, entity_id: &str) -> bool {
        crate::plugin::security::entity_matches_patterns(
            entity_id,
            &self.manifest.permissions.entities,
        )
    }

    pub fn has_capability(&self, capability: &str) -> bool {
        self.manifest
            .permissions
            .capabilities
            .contains(&capability.to_string())
    }

    pub fn mark_shutdown(&mut self) {
        self.is_shutdown.store(true, Ordering::SeqCst);
        self.state = PluginState::ShuttingDown;
    }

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
