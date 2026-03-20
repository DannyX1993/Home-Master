use std::path::PathBuf;
use std::sync::Arc;

use core_bin::models::StateProjection;
use core_bin::plugin::{
    load_manifest, PluginEngine, PluginManager, PluginMetrics,
    PluginState, PluginIntegration, SwapConfig,
};
use arc_swap::ArcSwap;
use tokio::sync::mpsc;

fn fixture_path(name: &str) -> PathBuf {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let path = PathBuf::from(manifest_dir)
        .join("..")
        .join("plugins")
        .join(name);
    path
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_lifecycle_load_unload() {
    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();

    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    let plugin_id = manager.load_plugin(&wasm_path, manifest).await.unwrap();

    let plugins = manager.list_plugins().await;
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0].0, plugin_id);
    assert_eq!(plugins[0].1, "dummy-io-adapter");

    manager.unload_plugin(plugin_id).await.unwrap();
    let plugins = manager.list_plugins().await;
    assert_eq!(plugins.len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_lifecycle_multiple_plugins() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let dummy_io_path = fixture_path("adapters/dummy_io/plugin.toml");
    let dummy_io_manifest = load_manifest(&dummy_io_path).unwrap();
    let dummy_io_wasm = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    let id1 = manager.load_plugin(&dummy_io_wasm, dummy_io_manifest).await.unwrap();

    let sample_rules_path = fixture_path("logic/sample_rules/plugin.toml");
    let sample_rules_manifest = load_manifest(&sample_rules_path).unwrap();
    let sample_rules_wasm = fixture_path("logic/sample_rules/wasm/sample-rules.wasm");
    let id2 = manager.load_plugin(&sample_rules_wasm, sample_rules_manifest).await.unwrap();

    let plugins = manager.list_plugins().await;
    assert_eq!(plugins.len(), 2);
    assert_ne!(id1, id2);

    manager.unload_plugin(id1).await.unwrap();
    assert_eq!(manager.list_plugins().await.len(), 1);

    manager.unload_plugin(id2).await.unwrap();
    assert_eq!(manager.list_plugins().await.len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_state_persistence() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    let plugin_id = manager.load_plugin(&wasm_path, manifest).await.unwrap();

    let state_blob = vec![1u8, 2, 3, 4, 5];
    manager.persist_plugin_state(plugin_id, state_blob.clone()).await.unwrap();
    assert_eq!(manager.get_plugin_state(plugin_id).await, Some(state_blob));

    manager.unload_plugin(plugin_id).await.unwrap();
    assert_eq!(manager.get_plugin_state(plugin_id).await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_manager_shutdown() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    manager.load_plugin(&wasm_path, manifest).await.unwrap();

    assert_eq!(manager.list_plugins().await.len(), 1);

    manager.shutdown().await.unwrap();
    assert_eq!(manager.list_plugins().await.len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_integration_metrics() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));
    let (tx, _rx) = mpsc::channel(100);

    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    manager.load_plugin(&wasm_path, manifest).await.unwrap();

    let integration = PluginIntegration::new(manager.clone(), tx);

    integration.tick();
    integration.increment_plugins_executed();
    integration.increment_events_routed();

    let metrics = integration.get_metrics();
    assert_eq!(metrics.ticks_processed, 1);
    assert_eq!(metrics.plugins_executed, 1);
    assert_eq!(metrics.events_routed, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_integration_swap_config() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));
    let (tx, _rx) = mpsc::channel(100);

    let mut integration = PluginIntegration::new(manager, tx);

    let swap_config = SwapConfig {
        enabled: true,
        after_tick: true,
        max_prepare_wait_ms: 1000,
    };
    integration.update_swap_config(swap_config);

    integration.tick();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_not_found_error() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let result = manager.unload_plugin(999).await;
    assert!(result.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_execute_plugins() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));
    let (tx, _rx) = mpsc::channel(100);

    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    manager.load_plugin(&wasm_path, manifest).await.unwrap();

    let integration = PluginIntegration::new(manager, tx);
    integration.execute_plugins().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_load_invalid_wasm() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();

    let invalid_path = PathBuf::from("nonexistent.wasm");
    let result = manager.load_plugin(&invalid_path, manifest).await;
    assert!(result.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_manager_tick_counter() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    manager.increment_tick();
    manager.increment_tick();
    manager.increment_tick();

    let host_fn = manager.host_functions();
    assert_eq!(host_fn.now(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_security_gateway_entity_access_validation() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let manifest_path = fixture_path("logic/sample_rules/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("logic/sample_rules/wasm/sample-rules.wasm");
    let plugin_id = manager.load_plugin(&wasm_path, manifest).await.unwrap();

    assert!(manager.validate_access(plugin_id, "light.living_room").await.is_ok());
    assert!(manager.validate_access(plugin_id, "light.bedroom").await.is_ok());
    assert!(manager.validate_access(plugin_id, "thermostat.hvac").await.is_ok());
    assert!(manager.validate_access(plugin_id, "sensor.temperature").await.is_err());

    manager.unload_plugin(plugin_id).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_security_gateway_wildcard_access() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    let plugin_id = manager.load_plugin(&wasm_path, manifest).await.unwrap();

    assert!(manager.validate_access(plugin_id, "anything").await.is_ok());
    assert!(manager.validate_access(plugin_id, "light.test").await.is_ok());
    assert!(manager.validate_access(plugin_id, "device.123").await.is_ok());

    manager.unload_plugin(plugin_id).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_security_gateway_capability_validation() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    let plugin_id = manager.load_plugin(&wasm_path, manifest).await.unwrap();

    assert!(manager.validate_capability(plugin_id, "network").await.is_ok());
    assert!(manager.validate_capability(plugin_id, "timer").await.is_ok());

    manager.unload_plugin(plugin_id).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_security_gateway_no_capabilities() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));

    let manifest_path = fixture_path("logic/sample_rules/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("logic/sample_rules/wasm/sample-rules.wasm");
    let plugin_id = manager.load_plugin(&wasm_path, manifest).await.unwrap();

    assert!(manager.validate_capability(plugin_id, "network").await.is_err());

    manager.unload_plugin(plugin_id).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_hot_reload_shadow_loader_prepare() {
    let engine = PluginEngine::with_default_config().unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    
    use core_bin::plugin::ShadowLoader;
    let loader = ShadowLoader::new(Arc::new(engine));
    
    assert!(!loader.is_ready());
    
    loader.prepare(&wasm_path).await.unwrap();
    
    assert!(loader.is_ready());
}

#[tokio::test(flavor = "multi_thread")]
async fn test_hot_reload_shadow_loader_swap_request() {
    let engine = PluginEngine::with_default_config().unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    
    use core_bin::plugin::ShadowLoader;
    let loader = ShadowLoader::new(Arc::new(engine));
    
    assert!(!loader.should_swap());
    
    loader.prepare(&wasm_path).await.unwrap();
    loader.request_swap();
    
    assert!(loader.should_swap());
}

#[tokio::test(flavor = "multi_thread")]
async fn test_hot_reload_swap_config() {
    let config = SwapConfig {
        enabled: true,
        after_tick: true,
        max_prepare_wait_ms: 10000,
    };
    
    assert!(config.enabled);
    assert!(config.after_tick);
    assert_eq!(config.max_prepare_wait_ms, 10000);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_hot_reload_swap_disabled() {
    let engine = PluginEngine::with_default_config().unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    
    use core_bin::plugin::ShadowLoader;
    let config = SwapConfig {
        enabled: false,
        ..Default::default()
    };
    let loader = ShadowLoader::with_config(Arc::new(engine), config);
    
    loader.prepare(&wasm_path).await.unwrap();
    
    assert!(!loader.is_ready());
    assert!(!loader.should_swap());
}

#[tokio::test(flavor = "multi_thread")]
async fn test_hot_reload_atomic_pointer() {
    use core_bin::plugin::AtomicPluginPointer;
    
    let ptr = AtomicPluginPointer::new();
    
    assert!(ptr.load().is_none());
    
    ptr.clear();
    
    assert!(ptr.load().is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn test_plugin_integration_check_and_perform_swaps() {
    let engine = PluginEngine::with_default_config().unwrap();
    let read_model = Arc::new(ArcSwap::from_pointee(StateProjection::default()));
    let manager = Arc::new(PluginManager::new(Arc::new(engine), read_model));
    let (tx, _rx) = mpsc::channel(100);
    
    let manifest_path = fixture_path("adapters/dummy_io/plugin.toml");
    let manifest = load_manifest(&manifest_path).unwrap();
    let wasm_path = fixture_path("adapters/dummy_io/wasm/dummy-io.wasm");
    manager.load_plugin(&wasm_path, manifest).await.unwrap();
    
    let integration = PluginIntegration::new(manager, tx);
    integration.tick();
    
    let swapped = integration.check_and_perform_swaps().await;
    assert!(swapped);
}
