# Adapter Plugins

Adapter plugins are I/O bridges that connect HomeMaster to external systems, devices, and services.

## What are Adapters?

Adapters translate between HomeMaster's internal entity model and external protocols/systems:

```
┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐
│   External      │     │    Adapter      │     │   HomeMaster    │
│   System        │◄───►│    Plugin       │◄───►│   Kernel        │
│   (MQTT, etc.)  │     │   (WASM)        │     │                 │
└─────────────────┘     └─────────────────┘     └─────────────────┘
```

## Responsibilities

- **Protocol Translation**: Convert external protocols to/from HomeMaster events
- **State Synchronization**: Keep external device state in sync with HomeMaster's entity model
- **Command Dispatch**: Forward HomeMaster commands to external systems
- **Telemetry Collection**: Publish device telemetry back to HomeMaster

## WIT Interface

Adapters implement the `adapter-plugin` world defined in [wit/adapter-world.wit](../../wit/adapter-world.wit):

```wit
world adapter-plugin {
  import homemaster:plugin/core-host;
  
  interface adapter-host {
    publish-telemetry: func(entity-id: string, payload: list<u8>);
    send-command: func(entity-id: string, cmd: list<u8>);
  }
  
  export init: func(state-blob: option<list<u8>>) -> result<_, string>;
  export shutdown: func() -> result<_, string>;
}
```

## Lifecycle

1. **Initialization**: Plugin receives optional state blob from previous run
2. **Running**: Plugin processes events, publishes telemetry, handles commands
3. **Shutdown**: Plugin saves state blob for persistence

## Example Adapters

### Dummy I/O Adapter

A reference implementation showing the adapter plugin structure:

- Location: [dummy_io/](dummy_io/)
- Purpose: Demonstrates plugin structure, not for production use
- Features: Basic init/tick/shutdown pattern, state persistence

### Creating a Real Adapter

To create an adapter for a real protocol (e.g., MQTT):

1. **Define the adapter interface** in your plugin's WIT file
2. **Implement the adapter** using a Rust MQTT client library
3. **Handle events** from HomeMaster's event bus
4. **Publish telemetry** using the `publish-telemetry` host function
5. **Send commands** using the `send-command` host function

## Security Permissions

Adapters require specific permissions in their manifest:

```toml
[plugin]
name = "mqtt-bridge"
version = "1.0.0"
type = "adapter"

[permissions]
entities = ["sensor.*", "light.*", "switch.*"]
capabilities = ["network"]  # Required for MQTT connections
```

## Testing Adapters

```bash
cd core_bin
cargo test --test plugin_tests -- hot_reload
```

## Next Steps

- [dummy_io/](dummy_io/) - Example adapter implementation
- [wit/README.md](../../wit/README.md) - WIT interface documentation
- [core_bin/src/plugin/](core_bin/src/plugin/) - Plugin engine internals
