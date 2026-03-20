## ADDED Requirements

### Requirement: Dual-State Component Modeling
The ECS SHALL maintain separate representations for an entity's "Desired State" (what the system commanded) and its "Confirmed State" (the physical reality reported by the device).

#### Scenario: Issuing a command
- **WHEN** a user requests a light to turn on
- **THEN** the `DesiredState` is set to ON immediately, but the `ConfirmedState` remains OFF until the physical device adapter reports back success.

### Requirement: Physical State Reconciliation
Upon initialization, the system SHALL attempt to resolve discrepancies between its stored event log state and the actual state of physical devices.

#### Scenario: Post-crash recovery
- **WHEN** the server restarts after a catastrophic failure and loads a stale state
- **THEN** it polls the physical devices, updates the `ConfirmedState`, and re-evaluates the `DesiredState` to issue corrective commands if they differ.
