use std::path::Path;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;
use wasmtime::Module;

use crate::plugin::{PluginError, Result, PluginEngine};
use crate::plugin::instance::PluginInstance;

pub struct ShadowLoader {
    engine: Arc<PluginEngine>,
    staging: RwLock<Option<Module>>,
    active: AtomicPtr<Option<Arc<RwLock<PluginInstance>>>>,
}

impl ShadowLoader {
    pub fn new(engine: Arc<PluginEngine>) -> Self {
        Self {
            engine,
            staging: RwLock::new(None),
            active: AtomicPtr::new(Box::into_raw(Box::new(None))),
        }
    }

    pub async fn prepare(&self, wasm_path: &Path) -> Result<()> {
        let module = self.engine.module_from_file(wasm_path)?;
        let mut staging = self.staging.write().await;
        *staging = Some(module);
        tracing::info!("prepared new plugin for shadow loading");
        Ok(())
    }

    pub async fn prepare_from_bytes(&self, wasm_bytes: &[u8]) -> Result<()> {
        let module = self.engine.module_from_bytes(wasm_bytes)?;
        let mut staging = self.staging.write().await;
        *staging = Some(module);
        tracing::info!("prepared new plugin from bytes for shadow loading");
        Ok(())
    }

    pub fn is_ready(&self) -> bool {
        self.staging.try_read().map(|s| s.is_some()).unwrap_or(false)
    }

    pub async fn swap(&self) -> Result<()> {
        let module = {
            let mut staging = self.staging.write().await;
            staging.take()
        };

        let _module = module.ok_or_else(|| {
            PluginError::Load("no plugin prepared for swap".to_string())
        })?;

        let boxed = Box::new(None::<Arc<RwLock<PluginInstance>>>);
        let old = self.active.swap(Box::into_raw(boxed), Ordering::AcqRel);

        if !old.is_null() {
            unsafe {
                drop(Box::from_raw(old));
            }
        }

        tracing::info!("performed atomic swap of plugin");
        Ok(())
    }

    pub fn get_active(&self) -> Option<Arc<RwLock<PluginInstance>>> {
        unsafe {
            (*self.active.load(Ordering::Acquire)).clone()
        }
    }

    pub async fn cleanup(&self) -> Result<()> {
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

pub struct AtomicPluginPointer {
    pointer: AtomicPtr<RwLock<PluginInstance>>,
}

impl AtomicPluginPointer {
    pub fn new() -> Self {
        Self {
            pointer: AtomicPtr::new(std::ptr::null_mut()),
        }
    }

    pub fn store(&self, instance: Arc<RwLock<PluginInstance>>) {
        let raw = Arc::into_raw(instance);
        let old = self.pointer.swap(raw as *mut RwLock<PluginInstance>, Ordering::AcqRel);
        if !old.is_null() {
            unsafe {
                drop(Arc::from_raw(old));
            }
        }
    }

    pub fn load(&self) -> Option<Arc<RwLock<PluginInstance>>> {
        let ptr = self.pointer.load(Ordering::Acquire);
        if ptr.is_null() {
            None
        } else {
            Some(unsafe { Arc::from_raw(ptr) })
        }
    }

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
}
