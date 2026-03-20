# HomeMaster Plugin WIT Usage Guide

## Overview

HomeMaster uses WASI Preview 2 (WIT) contracts for plugin interoperability. Plugins are compiled WebAssembly modules that conform to one of the defined worlds.

## World Types

### 1. Core-ABI (Base)
All plugins must implement the core-abi world with `init` and `shutdown` exports.

```wit
export init: func(state-blob: option<list<u8>>) -> result<_, string>;
export shutdown: func() -> result<_, string>;
```

### 2. Adapter World
For I/O bridge plugins (MQTT, Zigbee, Z-Wave, etc.)

```wit
world adapter-plugin {
  import core-host;
  interface adapter-host {
    publish-telemetry: func(entity-id: string, payload: list<u8>);
    send-command: func(entity-id: string, cmd: list<u8>);
  }
}
```

### 3. Logic World
For automation/rule engine plugins.

```wit
world logic-plugin {
  import core-host;
  interface logic-host {
    subscribe-state-changes: func(filter-entities: list<string>);
    evaluate-rules: func(tick: u64) -> list<action>;
  }
}
```

## Plugin Development Workflow

### 1. Write your plugin in Rust

```rust
use std::arc_swap::ArcSwap;

struct MyPlugin {
    entities: Vec<String>,
}

impl MyPlugin {
    fn new() -> Self {
        Self { entities: Vec::new() }
    }

    fn init(&mut self, state_blob: Option<Vec<u8>>) -> Result<(), String> {
        if let Some(blob) = state_blob {
            // Restore previous state
            self.entities = deserialize(&blob)?;
        }
        Ok(())
    }

    fn shutdown(&mut self) -> Result<(), String> {
        Ok(())
    }
}
```

### 2. Generate WIT bindings

Use `wit-bindgen` to generate Rust bindings from WIT files:

```bash
wit-bindgen rust --out-dir src/bindings wit/adapter-world.wit
```

### 3. Implement the plugin

```rust
use gen::{exports, Host};

struct Plugin;

impl exports::export::Guest for Plugin {
    type State = MyPlugin;

    fn init(state_blob: Option<Vec<u8>>) -> Result<(), String> {
        let mut state = MyPlugin::new();
        state.init(state_blob)?;
        Ok(())
    }

    fn shutdown() -> Result<(), String> {
        Ok(())
    }
}
```

### 4. Compile to WASM

```bash
cargo build --target wasm32-wasip2 --release
```

## Manifest Format

Each plugin requires a `plugin.toml` manifest:

```toml
[plugin]
name = "my-adapter"
version = "1.0.0"
type = "adapter"  # "adapter" or "logic"

[permissions]
entities = ["light.*", "sensor.*"]  # Glob patterns
capabilities = ["network", "timer"]
```

## Security Model

- Plugins cannot access entities not listed in their manifest
- All data is passed by copy (serialization)
- No direct filesystem or network access unless `capabilities` includes them
- Memory limits enforced by Wasmtime (default 64MB)
- CPU cycle limits enforced per tick

## State Persistence

Plugins can persist up to 1MB of state:

```rust
fn some_event(&mut self) {
    let state = serialize(&self.entities)?;
    host::core_host::persist_state(state).map_err(|e| e.to_string())?;
}
```

State is automatically restored on plugin reload/crash.

## Debugging

Enable debug logging:

```rust
host::core_host::log("debug", "Processing telemetry").map_err(|e| e.to_string())?;
```

Logs are forwarded to the kernel's observability system.
