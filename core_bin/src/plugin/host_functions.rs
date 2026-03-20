use arc_swap::ArcSwap;
use std::sync::Arc;

use crate::models::StateProjection;
use crate::plugin::Result;

#[derive(Clone)]
pub struct HostFunctions {
    read_model: Arc<ArcSwap<StateProjection>>,
    tick_counter: Arc<std::sync::atomic::AtomicU64>,
}

impl HostFunctions {
    pub fn new(
        read_model: Arc<ArcSwap<StateProjection>>,
        tick_counter: Arc<std::sync::atomic::AtomicU64>,
    ) -> Self {
        Self {
            read_model,
            tick_counter,
        }
    }

    pub fn log(&self, level: &str, msg: &str) {
        match level {
            "error" => tracing::error!(target: "plugin", "{}", msg),
            "warn" => tracing::warn!(target: "plugin", "{}", msg),
            "info" => tracing::info!(target: "plugin", "{}", msg),
            "debug" => tracing::debug!(target: "plugin", "{}", msg),
            "trace" => tracing::trace!(target: "plugin", "{}", msg),
            _ => tracing::info!(target: "plugin", "[{}] {}", level, msg),
        }
    }

    pub fn now(&self) -> u64 {
        self.tick_counter.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn get_entity(&self, entity_id: &str) -> Option<Vec<u8>> {
        self.read_model.load().get(entity_id)
    }

    pub fn persist_state(&self, blob: &[u8]) -> Result<()> {
        if blob.len() > 1024 * 1024 {
            return Err(crate::plugin::PluginError::Security(
                "state blob exceeds 1MB limit".to_string(),
            ));
        }
        Ok(())
    }
}

pub trait PluginLinker {
    fn add_core_host_functions(&mut self, host_functions: &HostFunctions) -> Result<()>;
}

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
