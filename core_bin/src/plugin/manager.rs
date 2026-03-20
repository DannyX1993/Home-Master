use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::{RwLock, mpsc, broadcast};
use tokio::task::JoinSet;

use crate::plugin::{
    PluginError, Result, Manifest, PluginEngine,
    instance::{PluginInstance, PluginState},
    security::SecurityGateway,
    HostFunctions,
};
use crate::models::StateProjection;
use arc_swap::ArcSwap;

const STATE_BLOB_MAX_SIZE: usize = 1024 * 1024;

pub struct PluginManager {
    engine: Arc<PluginEngine>,
    security: SecurityGateway,
    instances: RwLock<HashMap<u64, Arc<RwLock<PluginInstance>>>>,
    state_blobs: RwLock<HashMap<u64, Vec<u8>>>,
    next_id: RwLock<u64>,
    shutdown_tx: RwLock<Option<broadcast::Sender<()>>>,
    handles: RwLock<JoinSet<()>>,
    tick_counter: Arc<std::sync::atomic::AtomicU64>,
    read_model: Arc<ArcSwap<StateProjection>>,
}

impl PluginManager {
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

    pub async fn load_plugin(
        &self,
        wasm_path: &Path,
        manifest: Manifest,
    ) -> Result<u64> {
        let id = {
            let mut next = self.next_id.write().await;
            let id = *next;
            *next += 1;
            id
        };

        let module = self.engine.module_from_file(wasm_path)?;

        let mut instance = PluginInstance::new(
            id,
            manifest.plugin.name.clone(),
            manifest.clone(),
            module,
        );

        instance.set_state(PluginState::Initializing);

        let instance_arc = Arc::new(RwLock::new(instance));
        self.instances.write().await.insert(id, instance_arc.clone());

        tracing::info!("loaded plugin '{}' with id {}", manifest.plugin.name, id);

        Ok(id)
    }

    pub async fn unload_plugin(&self, id: u64) -> Result<()> {
        let instance_arc = self.instances.write().await.remove(&id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", id))
        })?;

        let mut inst = instance_arc.write().await;
        inst.mark_shutdown();

        self.state_blobs.write().await.remove(&id);
        tracing::info!("unloaded plugin with id {}", id);

        Ok(())
    }

    pub async fn get_plugin(&self, id: u64) -> Option<Arc<RwLock<PluginInstance>>> {
        self.instances.read().await.get(&id).cloned()
    }

    pub async fn list_plugins(&self) -> Vec<(u64, String, PluginState)> {
        let instances = self.instances.read().await;
        instances
            .iter()
            .map(|(id, inst)| {
                let inst = inst.blocking_read();
                (*id, inst.name().to_string(), inst.state())
            })
            .collect()
    }

    pub async fn validate_access(&self, plugin_id: u64, entity_id: &str) -> Result<()> {
        let instances = self.instances.read().await;
        let instance = instances.get(&plugin_id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", plugin_id))
        })?;

        let inst = instance.read().await;
        self.security.check_access(inst.manifest(), entity_id)
    }

    pub async fn validate_capability(&self, plugin_id: u64, capability: &str) -> Result<()> {
        let instances = self.instances.read().await;
        let instance = instances.get(&plugin_id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", plugin_id))
        })?;

        let inst = instance.read().await;
        self.security.check_capability(inst.manifest(), capability)
    }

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

    pub async fn get_plugin_state(&self, plugin_id: u64) -> Option<Vec<u8>> {
        self.state_blobs.read().await.get(&plugin_id).cloned()
    }

    pub fn host_functions(&self) -> HostFunctions {
        HostFunctions::new(
            Arc::clone(&self.read_model),
            Arc::clone(&self.tick_counter),
        )
    }

    pub fn increment_tick(&self) {
        self.tick_counter.fetch_add(1, Ordering::SeqCst);
    }

    pub async fn mark_plugin_running(&self, plugin_id: u64) -> Result<()> {
        let instances = self.instances.read().await;
        let instance = instances.get(&plugin_id).ok_or_else(|| {
            PluginError::Load(format!("plugin with id {} not found", plugin_id))
        })?;

        let mut inst = instance.write().await;
        inst.set_state(PluginState::Running);
        Ok(())
    }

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

    pub async fn shutdown(&self) -> Result<()> {
        tracing::info!("shutting down plugin manager");

        let instances: Vec<_> = self.instances.read().await.values().cloned().collect();

        for instance in instances {
            let mut inst = instance.write().await;
            inst.mark_shutdown();
        }

        self.instances.write().await.clear();
        self.state_blobs.write().await.clear();
        tracing::info!("plugin manager shutdown complete");

        Ok(())
    }

    pub fn engine(&self) -> &PluginEngine {
        &self.engine
    }
}

impl std::fmt::Debug for PluginManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginManager").finish()
    }
}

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
