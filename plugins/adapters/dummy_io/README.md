# Dummy I/O Adapter

A reference implementation of a HomeMaster adapter plugin. This plugin demonstrates the structure and lifecycle of an adapter without connecting to any real hardware or protocols.

## Purpose

This plugin serves as a **template and learning reference** for:

- Understanding adapter plugin structure
- Testing the plugin engine
- Validating the WASM sandbox environment
- Demonstrating plugin lifecycle (init → tick → shutdown)

## ⚠️ Not for Production

This adapter does **not** connect to any real device or protocol. It's a minimal implementation that:

- Logs initialization and tick events
- Accepts commands but doesn't execute them
- Demonstrates the expected interface without side effects

## Files

```
dummy_io/
├── Cargo.toml       # Rust project manifest (for future WIT bindgen)
├── plugin.toml      # HomeMaster plugin manifest
├── src/
│   └── lib.rs        # Plugin implementation (template)
├── wit/
│   └── dummy-io.wit # WIT interface definition
└── wasm/
    ├── dummy-io.wat # WebAssembly text format
    └── dummy-io.wasm # Compiled WebAssembly binary
```

## Plugin Manifest

```toml
[plugin]
name = "dummy-io-adapter"
version = "1.0.0"
type = "adapter"

[permissions]
entities = ["*"]
capabilities = ["network", "timer"]
```

### Manifest Fields

| Field | Description |
|-------|-------------|
| `plugin.name` | Unique identifier for the plugin |
| `plugin.version` | Semantic version of the plugin |
| `plugin.type` | Must be `"adapter"` for adapter plugins |
| `permissions.entities` | Glob patterns for allowed entities |
| `permissions.capabilities` | Required capabilities (e.g., `network`) |

## WebAssembly Interface

The plugin exports the following functions (defined in [wit/dummy-io.wit](wit/dummy-io.wit)):

```wit
export init: func(state-blob: option<list<u8>>) -> result<_, string>;
export tick: func();
export shutdown: func() -> result<_, string>;
```

### Lifecycle Functions

| Function | Called When | Purpose |
|----------|-------------|---------|
| `init` | Plugin loaded | Initialize adapter state, restore from state blob |
| `tick` | Each kernel tick | Process events, send/receive data |
| `shutdown` | Plugin unloaded | Save state, cleanup resources |

## Usage

### Loading the Plugin

```rust
use core_bin::plugin::{load_manifest, PluginManager};

let manifest = load_manifest("plugins/adapters/dummy_io/plugin.toml")?;
let wasm_path = "plugins/adapters/dummy_io/wasm/dummy-io.wasm";
let plugin_id = manager.load_plugin(&wasm_path, manifest).await?;
```

### State Persistence

The adapter can persist state across restarts:

```rust
// On init, receive previous state
fn init(state_blob: Option<Vec<u8>>) -> Result<(), String> {
    if let Some(blob) = state_blob {
        // Restore state from blob
    }
    Ok(())
}

// On shutdown, return state to persist
fn shutdown() -> Result<(), String> {
    let state_blob = serialize_state();
    persist_state(state_blob)?;  // Via host function
    Ok(())
}
```

## Building a Real Adapter

To create a production adapter based on this template:

1. **Copy this directory** as a starting point
2. **Update the WIT file** with your adapter-specific interfaces
3. **Implement the adapter** in `src/lib.rs` using `wit-bindgen`
4. **Build to WASM** targeting `wasm32-wasip1`
5. **Update the manifest** with appropriate permissions
6. **Test thoroughly** before deployment

### Build Requirements

```bash
# Install WIT bindgen
cargo install wit-bindgen-cli

# Build the plugin
cargo build --target wasm32-wasip1
```

## Testing

```bash
cd core_bin
cargo test --test plugin_tests test_plugin_lifecycle_load_unload
```

## Integration with HomeMaster

When loaded, this adapter:

1. Receives events for entities matching `entities = ["*"]` (all entities)
2. Can publish telemetry for any entity
3. Can send commands to any entity
4. Runs on every kernel tick

## See Also

- [HomeMaster Plugin System](../../plugins/README.md)
- [WIT Interface Documentation](../../wit/README.md)
- [Adapter Plugin Guide](../README.md)
- [Plugin Security Model](../../core_bin/src/plugin/security.rs)
