## Why

To support massive scale IoT and home automation scenarios, the core must handle extreme throughput (aiming for 100k events/second) with deterministic, lock-free performance while gracefully managing the chaotic, high-latency nature of network I/O. This micro-kernel architecture bridges the asynchronous world (`tokio`) with a high-performance Entity Component System (`hecs`) using Event Sourcing semantics.

## What Changes

- Implement an optimized MPSC event bus (using `flume` or `crossbeam`) with aggressive batching in the Ingest phase to cross the async/sync boundary.
- Integrate `hecs::World` as the materialized view and source of truth in RAM, managing both "Desired State" and "Confirmed State" to reconcile physical discrepancies.
- Implement an Internal Change Buffer to track mutated entities during the tick, overcoming `hecs`'s lack of native change tracking.
- Introduce an RCU (Read-Copy-Update) Read-Model protected by `arc-swap`, updated at the end of each tick, to allow zero-lock reads from the async environment (UI/API).
- Isolate the Main Loop in a dedicated `std::thread` with real-time priority, ensuring zero latency and avoiding interference with Tokio's scheduler.
- Offload event log durability (via `mmap`) to Tokio background tasks.

## Capabilities

### New Capabilities
- `micro-kernel`: The core event loop, async/sync boundary event bus, ECS integration, and lock-free Read-Model.
- `state-reconciliation`: The mechanism to handle "Desired" vs "Confirmed" physical state discrepancies after a catastrophic restart.

### Modified Capabilities

## Impact

- **Core Foundation:** This establishes the primary execution model for HomeMaster. All future domain logic (plugins, rules, etc.) will run as systems within this micro-kernel.
- **Async APIs:** APIs and WebSockets will now read from the lock-free `arc-swap` projection instead of querying the state directly.
- **Hardware Integration:** IoT device adapters will need to publish to the Event Bus and listen for commands rather than mutating state directly.