# Specification: Observability

## Requirements

### Requirement: Async Observability initialization
The core binary SHALL initialize a `tracing_subscriber` before executing its main async logic.

#### Scenario: Tracing is initialized
- **WHEN** the `core_bin` starts
- **THEN** the tracing subscriber is set as the global default logger

### Requirement: Environment-based Log Filtering
The tracing configuration SHALL respect the `RUST_LOG` environment variable for log level filtering.

#### Scenario: Filtering debug logs
- **WHEN** running with `RUST_LOG=debug cargo run`
- **THEN** debug level tracing events are emitted to standard output

### Requirement: Async context logging
The core binary SHALL emit an initial info-level log from within an async Tokio task to prove async integration.

#### Scenario: Async logging works
- **WHEN** the application starts
- **THEN** an `INFO` level event stating "HomeMaster Core initializing..." is logged from the `main` async function
