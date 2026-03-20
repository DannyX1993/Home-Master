## Context

HomeMaster requires an architecture that can seamlessly handle IoT scale (100k events/sec). The system must juggle an unpredictable asynchronous environment (`tokio` networking, DB, IO) alongside a strictly deterministic, low-latency, and synchronous evaluation model (`hecs` Entity Component System). State mutations must not block reads from the UI/API, and abrupt crashes must be safely reconcilable with physical devices when restarting.

## Goals / Non-Goals

**Goals:**
- Process up to 100k events/second within the core simulation loop (Main Loop).
- Provide lock-free state reads for all `tokio` tasks (API, Websockets).
- Implement a dedicated real-time `std::thread` for the core loop, isolated from the async task scheduler.
- Introduce an internal Change Buffer and RCU (Read-Copy-Update) synchronization.
- Decouple disk persistence (Event Log) from the synchronous processing loop.

**Non-Goals:**
- Implementing the actual UI or specific device adapters (they are clients of this kernel).
- Full ACID database guarantees for the Event Log *within* the core tick (durability is asynchronous).

## Decisions

1. **Event Bus Boundary (`flume` / `crossbeam`):** 
   - *Decision:* Use an optimized MPSC channel with aggressive batched draining for crossing the async/sync barrier.
   - *Rationale:* Standard `tokio::mpsc` introduces lock contention when a dedicated synchronous thread attempts to drain a high-throughput queue populated by many async producers.

2. **Isolated Main Thread (`std::thread`):**
   - *Decision:* Run the `hecs` tick loop in an isolated OS thread rather than a `tokio::task`.
   - *Rationale:* A heavy synchronous block within Tokio would stall its executor and increase tail latency for networking.

3. **Read-Copy-Update (RCU) with `arc-swap`:**
   - *Decision:* Build a Read-Model Map outside of `hecs`, populated via an internal Change Buffer at the end of each tick, and swap the reference using `arc_swap`.
   - *Rationale:* Avoids the heavy penalty of cloning the entire `hecs::World`. Circumvents `DashMap` lock contention during massive read load from Tokio workers.

4. **"Desired" vs "Confirmed" State Components:**
   - *Decision:* Model IoT reality via dual-state tracking.
   - *Rationale:* Addresses the asynchronous event log durability gap. If the server crashes before `mmap` writes to disk, the "Desired State" re-synchronizes with the actual physical "Confirmed State" polled on reboot.

## Risks / Trade-offs

- **[Risk] Complex memory model overhead:** Duplicating state from `hecs` into a Read-Model Map increases memory consumption.
  - *Mitigation:* The Read-Model will strictly contain the projection data needed for external APIs, omitting internal simulation state or dense `hecs` metadata.
- **[Risk] Asynchronous Event Log data loss:** Hard crashes may lose a few milliseconds of events in RAM before being flushed by `mmap`.
  - *Mitigation:* The system recovers missing logical state by directly querying physical IoT devices (reconciling "Confirmed" vs "Desired" components).