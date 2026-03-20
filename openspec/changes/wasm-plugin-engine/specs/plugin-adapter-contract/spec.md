## ADDED Requirements

### Requirement: Adapter Plugin publishes telemetry
The adapter plugin SHALL be able to publish telemetry data to the kernel's event bus.

#### Scenario: Publish telemetry successfully
- **WHEN** adapter plugin calls publish-telemetry with valid entity ID and payload
- **THEN** event is emitted to the kernel bus and acknowledged

#### Scenario: Publish telemetry to unauthorized entity
- **WHEN** adapter plugin calls publish-telemetry with entity not in its manifest
- **THEN** call fails with security error

### Requirement: Adapter Plugin sends commands
The adapter plugin SHALL be able to send commands to devices via its I/O bridge.

#### Scenario: Send command to authorized device
- **WHEN** adapter plugin calls send-command with valid entity ID and command payload
- **THEN** command is dispatched to the device interface

#### Scenario: Send command to unauthorized device
- **WHEN** adapter plugin calls send-command with entity not in its manifest
- **THEN** call fails with security error

### Requirement: Adapter Plugin receives events
The adapter plugin SHALL receive events from the kernel via push mechanism.

#### Scenario: Receive state change event
- **WHEN** kernel detects state change relevant to adapter's subscribed entities
- **THEN** adapter's callback is invoked with event data

### Requirement: Adapter Plugin identifies itself
The adapter plugin SHALL provide its identity and type to the kernel.

#### Scenario: Query adapter identity
- **WHEN** kernel calls get-plugin-info on adapter
- **THEN** returns adapter type, name, and version from manifest