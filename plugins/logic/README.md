# Logic Plugins

Logic plugins implement automation rules, business logic, and decision-making within HomeMaster.

## What are Logic Plugins?

Logic plugins evaluate conditions and trigger actions based on the current state of entities:

```
┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐
│   HomeMaster    │     │    Logic        │     │   Event Bus     │
│   Entity State  │────►│    Plugin       │────►│   (Actions)     │
│   (Read)        │     │   (Evaluate)   │     │   (Emit)        │
└─────────────────┘     └─────────────────┘     └─────────────────┘
```

## Responsibilities

- **Rule Evaluation**: Check conditions against current entity states
- **State-Based Logic**: Trigger actions when conditions are met
- **Scene Management**: Coordinate multiple device states
- **Automation**: Implement If-This-Then-That (IFTTT) patterns

## WIT Interface

Logic plugins implement the `logic-plugin` world defined in [wit/logic-world.wit](../../wit/logic-world.wit):

```wit
world logic-plugin {
  import homemaster:plugin/core-host;
  
  interface logic-host {
    subscribe-state-changes: func(filter-entities: list<string>);
    evaluate-rules: func(tick: u64) -> list<homemaster:plugin/types/action>;
  }
  
  export init: func(state-blob: option<list<u8>>) -> result<_, string>;
  export shutdown: func() -> result<_, string>;
}
```

## Lifecycle

1. **Initialization**: Subscribe to relevant entity state changes
2. **Evaluation**: On each tick, evaluate rules against current state
3. **Action Emission**: Emit actions for rules that trigger
4. **Shutdown**: Clean up subscriptions and save state

## Rule Structure

Logic plugins typically implement rules in the form:

```
IF (condition) THEN (action)
```

### Example Rules

```rust
// Pseudo-code for a lighting automation
IF entity("light.living_room").state == "off" 
   AND time.is_between("sunset", "23:00")
THEN entity("light.living_room").turn_on()

// Temperature-based HVAC control
IF entity("sensor.temperature").value < 18
THEN entity("hvac").set_mode("heating")
```

## Available Actions

Actions are defined in [wit/core-abi.wit](../../wit/core-abi.wit):

```wit
record action {
  target-entity: string,
  action-type: string,
  payload: list<u8>,
}
```

Common action types:
- `set-state`: Set entity desired state
- `send-command`: Send command to entity
- `notify`: Send notification to user

## Security Permissions

Logic plugins require entity access permissions:

```toml
[plugin]
name = "lighting-automation"
version = "1.0.0"
type = "logic"

[permissions]
entities = ["light.*", "switch.*"]
capabilities = []  # Logic plugins typically don't need network
```

## Example Logic Plugins

### Sample Rules Engine

A reference implementation demonstrating rule engine structure:

- Location: [sample_rules/](sample_rules/)
- Purpose: Shows how to structure a rule evaluation plugin
- Features: Basic rule matching, entity filtering

### Creating a Real Logic Plugin

To create an automation plugin:

1. **Define rules** in your plugin's logic
2. **Subscribe** to relevant entity changes
3. **Evaluate** rules on each tick
4. **Emit actions** for triggered rules
5. **Handle state changes** from HomeMaster

## Testing Logic Plugins

```bash
cd core_bin
cargo test --test plugin_tests -- security_gateway
```

## State Management

Logic plugins can maintain state across ticks:

```rust
// Track previous states for edge detection
struct PluginState {
    previous_states: HashMap<String, State>,
    rule_counters: HashMap<String, u32>,
}

fn tick() {
    // Access current entity state via host function
    let entity = get_entity("light.living_room")?;
    
    // Evaluate rules and emit actions
    if should_turn_on(&entity) {
        emit_event("action", serialize(action))?;
    }
}
```

## See Also

- [HomeMaster Plugin System](../../plugins/README.md)
- [WIT Contracts Documentation](../../wit/README.md)
- [Sample Rules Implementation](sample_rules/)
- [core_bin/src/plugin/](core_bin/src/plugin/) - Plugin engine
