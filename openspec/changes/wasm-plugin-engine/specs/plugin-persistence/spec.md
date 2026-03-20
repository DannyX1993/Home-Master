## ADDED Requirements

### Requirement: Plugin persists state
The plugin SHALL be able to persist its internal state as a blob via host function.

#### Scenario: Persist state successfully
- **WHEN** plugin calls persist-state with blob under 1MB
- **THEN** blob is stored in Event Log and acknowledged

#### Scenario: Persist state exceeds limit
- **WHEN** plugin calls persist-state with blob over 1MB
- **THEN** call fails with SizeLimitExceeded error

### Requirement: Plugin state recovered on restart
After a crash or reload, the plugin SHALL receive its last persisted state blob in init().

#### Scenario: Recover state on reload
- **WHEN** plugin is reloaded after crash
- **THEN** init() receives the last persisted blob as argument

#### Scenario: No previous state
- **WHEN** plugin is loaded for the first time
- **THEN** init() receives None as state blob argument

### Requirement: State persisted in Event Log
Plugin state blobs SHALL be stored in the kernel's Event Log for durability.

#### Scenario: Event Log available
- **WHEN** plugin persists state
- **THEN** blob is written to Event Log asynchronously

#### Scenario: Event Log unavailable
- **WHEN** Event Log is unavailable (failure)
- **THEN** persist-state fails with appropriate error

### Requirement: State cached in memory
Recent plugin state blobs SHALL be cached in memory for fast recovery.

#### Scenario: Fast recovery from cache
- **WHEN** plugin restarts and state is in cache
- **THEN** state is recovered from memory without disk access

### Requirement: State size limit enforced
Plugin state blobs SHALL be limited to 1MB maximum.

#### Scenario: Enforce size limit
- **WHEN** plugin attempts to persist blob > 1MB
- **THEN** operation is rejected with SizeLimitExceeded