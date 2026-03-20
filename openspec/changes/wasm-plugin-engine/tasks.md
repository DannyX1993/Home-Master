## 1. WIT Contract Definitions

- [x] 1.1 Create `wit/core-abi.wit` with base host functions (log, now, get-entity, emit-event, persist-state)
- [x] 1.2 Create `wit/adapter-world.wit` extending core-abi with adapter-host interface
- [x] 1.3 Create `wit/logic-world.wit` extending core-abi with logic-host interface
- [x] 1.4 Document WIT usage guide for plugin developers

## 2. Plugin Engine Core

- [x] 2.1 Add `wasmtime` and `toml` dependencies to core_bin/Cargo.toml
- [x] 2.2 Create `core_bin/src/plugin/mod.rs` - plugin module entry point
- [x] 2.3 Create `core_bin/src/plugin/engine.rs` - Wasmtime runtime initialization
- [x] 2.4 Create `core_bin/src/plugin/instance.rs` - plugin instance struct with state
- [x] 2.5 Implement resource limits (memory quota, CPU cycle limits) in engine config

## 3. Host Functions Implementation

- [x] 3.1 Implement `log` host function with log level support
- [x] 3.2 Implement `now` host function returning tick counter
- [x] 3.3 Implement `get-entity` host function with entity state serialization
- [x] 3.4 Implement `emit-event` host function for event bus integration
- [x] 3.5 Implement `persist-state` host function for blob storage

## 4. Security Gateway

- [x] 4.1 Create `core_bin/src/plugin/security.rs` - Security Gateway module
- [x] 4.2 Implement manifest parsing (TOML) for permission extraction
- [x] 4.3 Implement entity access validation against manifest
- [x] 4.4 Implement capability validation (network, timer, etc.)
- [x] 4.5 Wrap host functions with Security Gateway filtering

## 5. Plugin Manager & Lifecycle

- [x] 5.1 Create `core_bin/src/plugin/manager.rs` - Plugin Manager
- [x] 5.2 Implement plugin loading from .wasm files
- [x] 5.3 Implement init/shutdown lifecycle callbacks
- [x] 5.4 Implement Supervisor pattern for crash detection
- [x] 5.5 Implement state blob recovery on plugin restart

## 6. Shadow Loading (Hot-Reload)

- [x] 6.1 Implement background loading in Tokio task
- [x] 6.2 Implement atomic pointer swap between ticks
- [x] 6.3 Implement async cleanup of old plugin instance
- [ ] 6.4 Add configuration for swap timing (between ticks)

## 7. Integration with Kernel Tick Loop

- [ ] 7.1 Add plugin execution to kernel tick integration
- [ ] 7.2 Implement push events from kernel to plugins
- [ ] 7.3 Implement plugin-to-kernel event routing
- [ ] 7.4 Add plugin metrics to observability

## 8. Testing & Sample Plugins

- [ ] 8.1 Create sample adapter plugin (dummy I/O bridge)
- [ ] 8.2 Create sample logic plugin (simple rule engine)
- [ ] 8.3 Write integration tests for plugin lifecycle
- [ ] 8.4 Write tests for Security Gateway validation
- [ ] 8.5 Write tests for hot-reload functionality