## ADDED Requirements

### Requirement: Security Gateway validates entity access
The Security Gateway SHALL validate that the plugin has permission to access a specific entity before fulfilling get-entity requests.

#### Scenario: Access authorized entity
- **WHEN** plugin calls get-entity with entity ID in its manifest
- **THEN** entity state is returned after serialization

#### Scenario: Access unauthorized entity
- **WHEN** plugin calls get-entity with entity ID NOT in its manifest
- **THEN** call fails with AccessDenied error

### Requirement: Security Gateway validates event emission
The Security Gateway SHALL validate that the plugin can emit events for target entities.

#### Scenario: Emit event to authorized entity
- **WHEN** plugin calls emit-event with entity in its manifest
- **THEN** event is accepted and forwarded to bus

#### Scenario: Emit event to unauthorized entity
- **WHEN** plugin calls emit-event with entity NOT in its manifest
- **THEN** call fails with AccessDenied error

### Requirement: Security Gateway validates capabilities
The Security Gateway SHALL verify that plugins have requested capabilities (network, timer, etc.) before enabling those features.

#### Scenario: Use allowed capability
- **WHEN** plugin requests capability listed in its manifest
- **THEN** capability is enabled for the plugin

#### Scenario: Use disallowed capability
- **WHEN** plugin requests capability NOT in its manifest
- **THEN** capability access is denied

### Requirement: Security Gateway filters read-model data
The Security Gateway SHALL ensure that only entity data the plugin is permitted to see is included in responses.

#### Scenario: Query entity with partial visibility
- **WHEN** plugin queries entity it can access
- **THEN** returned data contains only fields the plugin has permission to see

### Requirement: Manifest defines permissions
Each plugin SHALL declare its permissions in a TOML manifest file.

#### Scenario: Valid manifest
- **WHEN** manifest contains valid entities and capabilities
- **THEN** plugin is loaded with those permissions

#### Scenario: Invalid manifest
- **WHEN** manifest is malformed or missing required fields
- **THEN** plugin load fails with validation error