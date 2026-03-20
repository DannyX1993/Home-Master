# HomeMaster Plugins

This directory contains the plugin ecosystem for HomeMaster, a smart home automation kernel. Plugins extend HomeMaster's functionality through a secure, sandboxed WebAssembly runtime.

## Overview

HomeMaster uses **WASM plugins** powered by [Wasmtime](https://wasmtime.dev/) to provide:

- **Isolation**: Plugins run in a secure sandbox with no direct access to system resources
- **Hot-reload**: Update plugins without restarting the kernel
- **Type Safety**: WIT (WebAssembly Interface Types) contracts ensure type-safe interactions
- **Resource Limits**: Configurable memory and CPU limits per plugin

## Plugin Types

### Adapters (`adapters/`)

Adapters are I/O bridges that connect HomeMaster to external systems:

- **Protocol Adapters**: MQTT, Z-Wave, Zigbee, KNX, etc.
- **Cloud Services**: Weather APIs, Energy monitoring, etc.
- **Hardware Bridges**: Serial communication, GPIO, etc.

See [adapters/README.md](adapters/README.md) for details.

### Logic (`logic/`)

Logic plugins implement automation rules and business logic:

- **Rule Engines**: Event-condition-action patterns
- **Scene Controllers**: Coordinated device states
- **AI/ML**: Predictive automation, anomaly detection

See [logic/README.md](logic/README.md) for details.

## Quick Start

### Loading a Plugin

```rust
use core_bin::plugin::{load_manifest, PluginEngine, PluginManager};

let engine = PluginEngine::with_default_config()?;
let manifest = load_manifest("path/to/plugin.toml")?;
let manager = PluginManager::new(Arc::new(engine), read_model);

let plugin_id = manager.load_plugin("path/to/plugin.wasm", manifest).await?;
```

### Creating a New Plugin

1. Choose the appropriate directory (`adapters/` or `logic/`)
2. Create your plugin structure
3. Define WIT interface (see [wit/README.md](../wit/README.md))
4. Implement the plugin in Rust or another WASM-targeting language
5. Compile to WASM and create a `plugin.toml` manifest

## Directory Structure

```
plugins/
├── adapters/           # I/O bridge plugins
│   └── dummy_io/       # Example adapter
└── logic/              # Automation/logic plugins
    └── sample_rules/   # Example rule engine
```

## Security Model

Plugins operate under a strict security model:

1. **No System Access**: Plugins cannot access the filesystem, network, or other system resources directly
2. **Capability-Based**: Plugins declare required capabilities in their manifest
3. **Entity Access Control**: Plugins can only interact with entities matching their permission patterns
4. **Resource Limits**: Memory and CPU cycles are strictly bounded

See [core_bin/src/plugin/security.rs](../../core_bin/src/plugin/security.rs) for implementation details.

## Hot-Reload

HomeMaster supports **Shadow Loading** for seamless plugin updates:

1. New plugin version is loaded in background
2. At a safe point (between kernel ticks), the atomic swap occurs
3. Old plugin instance is cleanly shut down
4. No interruption to other plugins or the kernel

## Testing

Run plugin tests:

```bash
cd core_bin
cargo test --test plugin_tests
```

See [core_bin/tests/plugin_tests.rs](../../core_bin/tests/plugin_tests.rs) for integration tests.

## Further Reading

- [WIT Contracts Documentation](../wit/README.md)
- [Plugin Engine Architecture](../../core_bin/src/plugin/)
- [OpenSpec Change Proposal](../../openspec/changes/wasm-plugin-engine/)

## License

Same as HomeMaster project.
