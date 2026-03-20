## ADDED Requirements

### Requirement: Deterministic Main Loop Execution
The kernel SHALL execute its primary logic loop synchronously in an isolated OS thread, preventing interference from asynchronous I/O task scheduling.

#### Scenario: High throughput ingestion
- **WHEN** the system receives a flood of incoming events from async producers
- **THEN** the main loop drains the event queue in batches to avoid lock contention and processes them sequentially in RAM.

### Requirement: Lock-Free State Reads
External async components (APIs, Websockets) SHALL read the materialized system state without acquiring read locks that block the kernel's mutation phase.

#### Scenario: Concurrent UI state polling
- **WHEN** thousands of API clients request the current state concurrently
- **THEN** they read from an atomic RCU (Read-Copy-Update) projection safely, while the main loop continues its tick uninterrupted.

### Requirement: Internal Change Tracking
The kernel SHALL track which entities were mutated during a given tick to efficiently update external read projections without scanning the entire ECS world.

#### Scenario: Sparse updates
- **WHEN** only a single entity is updated out of 10,000 existing entities
- **THEN** the kernel reconstructs the read model by applying only the delta corresponding to the changed entity ID.
