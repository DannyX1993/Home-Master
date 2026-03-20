## ADDED Requirements

### Requirement: Plugin Engine supports WASM runtime
The plugin engine SHALL provide a Wasmtime-based runtime for executing WASM plugin binaries conforming to WASI Preview 2.

#### Scenario: Load valid plugin
- **WHEN** plugin manager loads a .wasm file with valid WIT contract
- **THEN** plugin instance is created and init() is called with optional state blob

#### Scenario: Load invalid plugin
- **WHEN** plugin manager loads a .wasm file that does not conform to expected WIT world
- **THEN** load fails with error indicating contract mismatch

### Requirement: Plugin Engine manages lifecycle
The plugin engine SHALL manage plugin lifecycle including loading, initialization, execution, and unloading.

#### Scenario: Normal shutdown
- **WHEN** kernel signals shutdown
- **THEN** each plugin's shutdown() export is called before instance is destroyed

#### Scenario: Plugin crash
- **WHEN** plugin execution produces a trap or panic
- **THEN** supervisor detects crash, logs error, and marks plugin for recovery

### Requirement: Plugin Engine enforces resource limits
The plugin engine SHALL enforce memory and CPU limits on plugin instances.

#### Scenario: Memory limit exceeded
- **WHEN** plugin allocates beyond configured limit
- **THEN** plugin instance is terminated and supervisor is notified

#### Scenario: CPU cycle limit exceeded
- **WHEN** plugin consumes more CPU cycles than allowed per tick
- **THEN** plugin instance is terminated and supervisor is notified

### Requirement: Plugin Engine supports multiple plugin types
The plugin engine SHALL support loading both Adapter and Logic plugin types from the same runtime.

#### Scenario: Load adapter plugin
- **WHEN** adapter plugin .wasm is loaded with adapter world
- **THEN** plugin has access to adapter-host interface

#### Scenario: Load logic plugin
- **WHEN** logic plugin .wasm is loaded with logic world
- **THEN** plugin has access to logic-host interface