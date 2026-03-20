use wasmtime::{Config, Engine, Module};

use crate::plugin::{PluginError, Result};

const DEFAULT_MEMORY_LIMIT: u64 = 64 * 1024 * 1024;
const DEFAULT_MEMORY_MIN: u64 = 1 * 1024 * 1024;
const DEFAULT_MAX_INSTANCES: usize = 100;
const DEFAULT_MAX_TABLES: usize = 100;
const DEFAULT_MAX_MEMORIES: usize = 100;

#[derive(Clone)]
pub struct EngineConfig {
    memory_limit: u64,
    memory_min: u64,
    max_instances: usize,
    max_tables: usize,
    max_memories: usize,
    epoch_ticks: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            memory_limit: DEFAULT_MEMORY_LIMIT,
            memory_min: DEFAULT_MEMORY_MIN,
            max_instances: DEFAULT_MAX_INSTANCES,
            max_tables: DEFAULT_MAX_TABLES,
            max_memories: DEFAULT_MAX_MEMORIES,
            epoch_ticks: 1_000_000_000,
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
    pub fn with_memory_limit(mut self, limit: u64) -> Self {
        self.memory_limit = limit;
        self
    }

    pub fn with_epoch_ticks(mut self, ticks: u64) -> Self {
        self.epoch_ticks = ticks;
        self
    }

    pub fn build(&self) -> Result<wasmtime::Engine> {
        let mut config = Config::new();
        config.epoch_interruption(true);

        Engine::new(&config).map_err(|e| PluginError::Engine(e.to_string()))
    }
}

#[derive(Clone)]
pub struct PluginEngine {
    engine: Arc<Engine>,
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
    pub fn new(config: EngineConfig) -> Result<Self> {
        let engine = config.build()?;
        Ok(Self {
            engine: Arc::new(engine),
            config,
        })
    }

    pub fn with_default_config() -> Result<Self> {
        Self::new(EngineConfig::default())
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn module_from_file(&self, path: &std::path::Path) -> Result<Module> {
        Module::from_file(&self.engine, path)
            .map_err(|e| PluginError::Wasm(format!("failed to load module: {}", e)))
    }

    pub fn module_from_bytes(&self, bytes: &[u8]) -> Result<Module> {
        Module::new(&self.engine, bytes)
            .map_err(|e| PluginError::Wasm(format!("failed to compile module: {}", e)))
    }
}

use std::sync::Arc;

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
}
