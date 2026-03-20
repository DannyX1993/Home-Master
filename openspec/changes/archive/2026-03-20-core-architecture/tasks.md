## 1. Project Setup and Dependencies

- [x] 1.1 Add `hecs`, `flume` (or `crossbeam`), `arc-swap`, and `tokio` (with full features) to `core_bin` dependencies.
- [x] 1.2 Structure the internal directories for `kernel`, `bus`, `ecs`, and `models`.

## 2. Event Bus Implementation

- [x] 2.1 Define the foundational `Command` and `Event` enums that represent system inputs and outputs.
- [x] 2.2 Implement the MPSC channel wrapper (using `flume`) for cross-thread async-to-sync communication.
- [x] 2.3 Implement the batching drain mechanism on the receiver side for the kernel.

## 3. ECS Components and State Models

- [x] 3.1 Define core ECS components: `DesiredState<T>` and `ConfirmedState<T>`.
- [x] 3.2 Initialize the `hecs::World` inside the kernel state.
- [x] 3.3 Create a dummy/mock system to handle basic state mutation based on incoming `Command`s.

## 4. State Projection and RCU (Read-Copy-Update)

- [x] 4.1 Define the `ReadModel` map struct that holds the serialized state for external readers.
- [x] 4.2 Implement the internal Change Buffer (a vector of mutated Entity IDs) and integrate it into the `hecs` systems.
- [x] 4.3 Implement the synchronization step: clone `ReadModel`, apply deltas from Change Buffer, and update an `arc_swap::ArcSwap` pointer.
- [x] 4.4 Create an async reader interface for Tokio tasks to fetch the lock-free state.

## 5. Isolated Main Loop

- [x] 5.1 Create the Kernel execution thread using `std::thread::spawn` (isolated from Tokio).
- [x] 5.2 Implement the deterministic Tick loop (Ingest -> Systems -> Read-Model Sync -> Yield).
- [x] 5.3 Write a benchmark/test simulating 100k events pushed from Tokio to verify lock contention and throughput.

## 6. Persistence and Reconciliation Stubs

- [x] 6.1 Implement a Tokio background task that receives output events from the Kernel and stubs writing to an `mmap` log.
- [x] 6.2 Implement a boot-up reconciliation step that compares `DesiredState` and `ConfirmedState` and emits corrective commands.