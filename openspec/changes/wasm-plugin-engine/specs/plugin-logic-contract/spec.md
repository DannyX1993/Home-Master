## ADDED Requirements

### Requirement: Logic Plugin subscribes to state changes
The logic plugin SHALL be able to subscribe to state changes of specific entities.

#### Scenario: Subscribe to entities
- **WHEN** logic plugin calls subscribe-state-changes with entity filter list
- **THEN** kernel registers subscription and delivers relevant events

#### Scenario: Subscribe to unauthorized entities
- **WHEN** logic plugin requests subscription to entities not in its manifest
- **THEN** subscription is rejected with security error

### Requirement: Logic Plugin evaluates rules
The logic plugin SHALL be invoked each tick to evaluate its automation rules.

#### Scenario: Evaluate rules returns actions
- **WHEN** logic plugin's evaluate-rules is called with current tick number
- **THEN** plugin returns list of actions to execute

#### Scenario: Evaluate rules returns empty
- **WHEN** logic plugin's evaluate-rules is called and no rules trigger
- **THEN** plugin returns empty action list

### Requirement: Logic Plugin emits actions
The logic plugin SHALL emit actions through the kernel's event system.

#### Scenario: Emit action successfully
- **WHEN** logic plugin determines action should execute
- **THEN** action is emitted via emit-event to the kernel bus

### Requirement: Logic Plugin uses Core-ABI
The logic plugin SHALL have access to core-abi functions (log, now, get-entity, persist-state).

#### Scenario: Query entity state
- **WHEN** logic plugin calls get-entity via core-abi
- **THEN** entity state is returned (filtered by Security Gateway)

#### Scenario: Log message
- **WHEN** logic plugin calls log via core-abi
- **THEN** message is forwarded to kernel's logging system