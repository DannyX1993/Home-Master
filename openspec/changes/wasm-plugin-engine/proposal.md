## Why

To enable third-party integrations and home automation logic without compromising system stability, HomeMaster needs a sandboxed plugin architecture. The core micro-kernel (Fase 1) provides the execution engine, but without extensions, it's a closed system. This change introduces a WASM-based plugin engine that allows adapters (MQTT, Zigbee, Z-Wave) and logic engines (rules, automations) to run isolated from the main kernel, recoverable from crashes, and updatable without downtime.

## What Changes

- Implement Wasmtime-based plugin runtime with WASI Preview 2 (WIT) contracts
- Define Core-ABI world with base functions (log, now, get-entity, emit-event, persist-state)
- Create Adapter World (I/O stream focused) and Logic World (subscription/trigger focused)
- Implement Security Gateway with runtime filtering based on TOML manifest permissions
- Add hybrid event flow: Push (kernel→plugin callbacks) and Pull (plugin→gateway queries)
- Implement inter-plugin communication via Kernel-mediated events (no direct plugin-to-plugin)
- Add state blob persistence (up to 1MB) stored in Event Log for crash recovery
- Implement Shadow Loading with atomic pointer swap between ticks for hot-reload
- Configure Wasmtime with memory quotas and CPU cycle limits for sandboxing

## Capabilities

### New Capabilities
- `plugin-engine`: WASM runtime, host functions, and plugin lifecycle management
- `plugin-adapter-contract`: WIT interface for I/O bridge plugins (MQTT, Zigbee, Z-Wave)
- `plugin-logic-contract`: WIT interface for automation/logic plugins (rules, triggers)
- `plugin-security`: Security Gateway with manifest-based runtime filtering
- `plugin-persistence`: State blob storage and recovery for plugin instances
- `plugin-hot-reload`: Shadow loading and atomic swap for zero-downtime updates

### Modified Capabilities
- `micro-kernel`: Extends to support plugin communication and event routing

## Impact

- **New Dependencies**: `wasmtime`, `wasm-tools` (wit-bindgen), `toml` for manifests
- **Core Changes**: Kernel module extensions for plugin management and event routing
- **Build Pipeline**: Add WIT compilation step for plugin development
- **Plugin SDK**: Third-party developers will need the WIT definitions to compile plugins