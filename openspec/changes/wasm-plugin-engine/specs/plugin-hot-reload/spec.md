## ADDED Requirements

### Requirement: Shadow loading prepares new plugin
The plugin engine SHALL load new plugin version in background before activating it.

#### Scenario: Prepare new version in background
- **WHEN** new .wasm file is available for a plugin
- **THEN** new instance is created in Tokio background task

#### Scenario: New version init fails
- **WHEN** new plugin instance fails init() during shadow load
- **THEN** current running plugin continues, failure is logged

### Requirement: Atomic swap between ticks
The plugin engine SHALL perform atomic swap of plugin execution pointer between kernel ticks.

#### Scenario: Successful swap between ticks
- **WHEN** new plugin is prepared and kernel reaches tick boundary
- **THEN** execution pointer is atomically swapped to new plugin

#### Scenario: Swap during tick execution
- **WHEN** swap is requested while kernel is executing tick
- **THEN** swap is deferred until tick completes

### Requirement: Old plugin cleaned up after swap
After successful swap, the old plugin instance SHALL be destroyed asynchronously.

#### Scenario: Cleanup old instance
- **WHEN** new plugin is active after swap
- **THEN** old instance is destroyed in background without blocking

### Requirement: State preserved through swap
Plugin state SHALL be preserved through the hot-reload process.

#### Scenario: State preserved across reload
- **WHEN** plugin is hot-reloaded
- **THEN** new instance receives persisted state from old instance

### Requirement: Tick not interrupted
Hot-reload SHALL NOT interrupt the kernel's tick execution.

#### Scenario: Tick timing unaffected
- **WHEN** hot-reload occurs
- **THEN** tick timing remains deterministic, no added latency