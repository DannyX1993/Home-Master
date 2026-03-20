# Sample Rules Plugin

A reference implementation of a HomeMaster logic plugin demonstrating rule evaluation patterns.

## Purpose

This plugin serves as a **template and learning reference** for:

- Understanding logic plugin structure
- Implementing rule evaluation engines
- Handling entity state subscriptions
- Emitting actions based on conditions

## ⚠️ Not for Production

This is a **minimal implementation** that:

- Exports basic evaluation function without real rules
- Demonstrates interface without complex automation logic
- Serves primarily for testing and as a starting template

## Files

```
sample_rules/
├── Cargo.toml       # Rust project manifest (for future WIT bindgen)
├── plugin.toml      # HomeMaster plugin manifest
├── wasm/
│   ├── sample-rules.wat # WebAssembly text format
│   └── sample-rules.wasm # Compiled WebAssembly binary
└── README.md        # This file
```

## Plugin Manifest

```toml
[plugin]
name = "sample-rules"
version = "1.0.0"
type = "logic"

[permissions]
entities = ["light.*", "thermostat.*"]
capabilities = []
```

### Entity Access

This plugin can only access entities matching the patterns:
- `light.*` - All light entities (e.g., `light.living_room`, `light.bedroom`)
- `thermostat.*` - All thermostat entities

### Capabilities

No special capabilities required - logic plugins operate on existing entity state.

## WebAssembly Interface

```wit
export init: func(state-blob: option<list<u8>>) -> result<_, string>;
export evaluate: func(tick: u64) -> list<action>;
export shutdown: func() -> result<_, string>;
```

### Functions

| Function | Purpose |
|----------|---------|
| `init` | Initialize rule engine, load any saved state |
| `evaluate` | Evaluate rules for current tick, return actions |
| `shutdown` | Save state, cleanup resources |

## Rule Engine Structure

A production rule engine would typically implement:

```rust
struct Rule {
    condition: Condition,
    action: Action,
    enabled: bool,
}

struct Condition {
    entity_pattern: String,
    property: String,
    operator: Operator,
    value: Value,
}

enum Operator {
    Equals,
    NotEquals,
    GreaterThan,
    LessThan,
    Between,
}

struct Action {
    target_entity: String,
    action_type: String,
    payload: Vec<u8>,
}
```

## Example Rules Implementation

### Time-Based Rules

```rust
fn evaluate_time_rules(tick: u64) -> Vec<Action> {
    let current_time = now(); // From host function
    
    let mut actions = Vec::new();
    
    // Rule: Turn off lights at midnight
    if current_time.hour == 0 && current_time.minute == 0 {
        for light in get_entities("light.*") {
            if light.state == "on" {
                actions.push(Action {
                    target_entity: light.id,
                    action_type: "turn_off",
                    payload: vec![],
                });
            }
        }
    }
    
    actions
}
```

### State-Based Rules

```rust
fn evaluate_state_rules() -> Vec<Action> {
    let mut actions = Vec::new();
    
    // Rule: Turn on hallway light when door opens
    if let Ok(door) = get_entity("sensor.door.hallway") {
        if door.state == "open" {
            actions.push(Action {
                target_entity: "light.hallway",
                action_type: "turn_on",
                payload: vec![],
            });
        }
    }
    
    actions
}
```

### Complex Conditions

```rust
fn evaluate_complex_rules() -> Vec<Action> {
    let mut actions = Vec::new();
    
    // Rule: If temperature below 18°C and after 6PM, turn on heating
    if let (Ok(temp), Ok(time)) = (get_entity("sensor.temperature"), get_time()) {
        if temp.value < 18.0 && time.hour >= 18 {
            actions.push(Action {
                target_entity: "hvac.heating",
                action_type: "set_mode",
                payload: b"heating",
            });
        }
    }
    
    actions
}
```

## Building a Production Rule Engine

1. **Define rule schema**: Store rules in a structured format (JSON, TOML)
2. **Implement condition parsers**: Parse and evaluate rule conditions
3. **Add state tracking**: Remember previous states for edge detection
4. **Support rule priorities**: Execute rules in correct order
5. **Add logging/debugging**: Help users understand rule execution
6. **Implement conflict resolution**: Handle rules that produce conflicting actions

### Suggested Rule Format

```json
{
  "rules": [
    {
      "id": "lights-off-at-midnight",
      "name": "Midnight Lights Off",
      "condition": {
        "entity": "time",
        "property": "hour",
        "operator": "equals",
        "value": 0
      },
      "action": {
        "entity": "light.*",
        "type": "turn_off"
      },
      "enabled": true,
      "priority": 10
    }
  ]
}
```

## Integration with HomeMaster

When loaded, this plugin:

1. **Subscribes** to entity state changes for `light.*` and `thermostat.*`
2. **Evaluates** rules on each kernel tick
3. **Emits actions** for rules that trigger
4. **Persists state** across plugin reloads

## Testing

```bash
cd core_bin
cargo test --test plugin_tests test_plugin_lifecycle_multiple_plugins
```

## See Also

- [HomeMaster Plugin System](../../plugins/README.md)
- [Logic Plugin Guide](../README.md)
- [WIT Contracts Documentation](../../wit/README.md)
- [Sample Adapter Implementation](../../adapters/dummy_io/) - For comparison
