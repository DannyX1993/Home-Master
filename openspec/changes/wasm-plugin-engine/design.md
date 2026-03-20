## Context

Phase 1 (core-architecture) established the micro-kernel with:
- hecs-based ECS for state management
- MPSC event bus for async/sync boundary
- Lock-free read-model via arc-swap
- Real-time thread for deterministic tick loop

Phase 2 extends this to a plugin ecosystem where third-party code (WASM) runs isolated from the core, recoverable from crashes, and updatable without downtime.

## Goals / Non-Goals

**Goals:**
- Sandboxing total: plugin crashes cannot affect kernel stability
- Security: plugin access filtered via manifest-based permissions
- Hot-reload: plugins update without stopping the tick loop
- Interoperability: standardized WIT contracts for adapter and logic plugins
- Recovery: plugin state persists across crashes

**Non-Goals:**
- Plugin-to-plugin direct communication (always via kernel)
- Dynamic compilation of plugins at runtime (pre-compiled .wasm only)
- Plugin marketplace or discovery system
- Cross-plugin resource sharing

## Decisions

### D1: Wasmtime over WASIX
**Decision**: Use `wasmtime` as the WASM runtime.
**Rationale**: Wasmtime provides finer-grained control over resource limits (memory, cycles) and better integration with Rust's ownership model. WASIX adds POSIX emulation which is unnecessary and adds attack surface.
**Alternatives considered**: WASIX (rejected - adds complexity without benefit), Wasmer (rejected - less mature resource limiting)

### D2: Copy-based data transfer over shared memory
**Decision**: All data between kernel and plugins passed via serialization (copy).
**Rationale**: Maintains complete memory isolation. Plugins cannot corrupt kernel memory. Simpler security model - no shared memory pages to protect.
**Alternatives considered**: Shared memory (rejected - complex, potential for data races)

### D3: Runtime filtering in Security Gateway
**Decision**: Filter plugin access at call time, not pre-computed subsets.
**Rationale**: Avoids memory overhead of maintaining separate projections per plugin. Simple to audit - every call is checked against manifest.
**Alternatives considered**: Pre-computed subsets (rejected - memory overhead per plugin)

### D4: TOML for manifest format
**Decision**: Plugin manifests in TOML format.
**Rationale**: Rust has excellent TOML support (toml crate). Declarative, human-readable, standard in Rust ecosystem.
**Alternatives considered**: JSON (rejected - less readable), YAML (rejected - no standard Rust support)

### D5: Inter-plugin communication via Kernel
**Decision**: No direct plugin-to-plugin channels.
**Rationale**: Ensures full traceability. Kernel can log, rate-limit, or deny any inter-plugin message. Security gateway applies to all communication.
**Alternatives considered**: Direct channels (rejected - breaks traceability and security model)

## Technical Architecture

```
┌─────────────────────────────────────────────────────────────────────────┐
│                    PLUGIN ENGINE ARCHITECTURE                          │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│  ┌─────────────────────────────────────────────────────────────────┐   │
│  │                     Plugin Manager                              │   │
│  │  - Lifecycle (load, unload, reload)                            │   │
│  │  - Instance registry                                           │   │
│  │  - Supervisor (crash detection & recovery)                     │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│         │                        │                        │             │
│         ▼                        ▼                        ▼             │
│  ┌─────────────┐         ┌─────────────┐         ┌─────────────┐        │
│  │   Adapter   │         │    Logic    │         │  (future)   │        │
│  │   Plugin    │         │   Plugin    │         │   Plugin    │        │
│  └──────┬──────┘         └──────┬──────┘         └──────┬──────┘        │
│         │                       │                       │                │
│         ▼                       ▼                       ▼                │
│  ┌─────────────────────────────────────────────────────────────────┐   │
│  │                    WIT Contracts                                │   │
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐ │   │
│  │  │  core-abi   │  │  adapter    │  │       logic             │ │   │
│  │  │  (common)   │  │   world     │  │       world            │ │   │
│  │  └─────────────┘  └─────────────┘  └─────────────────────────┘ │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│         │                        │                        │             │
│         ▼                        ▼                        ▼             │
│  ┌─────────────────────────────────────────────────────────────────┐   │
│  │                    Host Functions                               │   │
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐ │   │
│  │  │    log      │  │   now       │  │   get-entity           │ │   │
│  │  │  emit-event │  │persist-state│  │   security-gateway     │ │   │
│  │  └─────────────┘  └─────────────┘  └─────────────────────────┘ │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│                                                                         │
└─────────────────────────────────────────────────────────────────────────┘
```

### Core-ABI WIT Interface

```wit
world core-abi {
  import host: interface {
    log: func(level: string, msg: string)
    now: func() -> u64
    get-entity: func(entity-id: string) -> result<entity-state, error>
    emit-event: func(event-type: string, payload: list<u8>) -> result<()>
    persist-state: func(blob: list<u8>) -> result<()>
  }
  
  export init: func(state-blob: option<list<u8>>) -> result<()>
  export shutdown: func() -> result<()>
}

world adapter-plugin {
  include core-abi
  
  import adapter-host: interface {
    publish-telemetry: func(entity-id: string, payload: list<u8>)
    send-command: func(entity-id: string, cmd: list<u8>)
  }
}

world logic-plugin {
  include core-abi
  
  import logic-host: interface {
    subscribe-state-changes: func(filter-entities: list<string>)
    evaluate-rules: func(tick: u64) -> list<action>
  }
}
```

### Plugin Manifest (TOML)

```toml
[plugin]
name = "philips-hue-bridge"
version = "1.0.0"
type = "adapter"

[permissions]
entities = ["light.*", "sensor.*"]
capabilities = ["network", "timer"]
```

### Shadow Loading Flow

```
Tick N:    Kernel executes with Plugin(P_old)
            │
            ▼
Tick N+1:  Kernel spawns Plugin(P_new) in Tokio background
            │         Loads from .wasm file
            │         Calls init() with persisted state blob
            │
            ▼
Between:   Atomic swap of execution pointer
Ticks      Plugin(P_old) → Plugin(P_new)
            │
            ▼
Tick N+2:  Kernel executes with Plugin(P_new)
            │         Plugin(P_old) destroyed async
            ▼
```

## Risks / Trade-offs

- **[Risk] Plugin takes too long to initialize**: Mitigation: Timeout on init() (5s default), fail gracefully if exceeded
- **[Risk] Memory leaks in plugin**: Mitigation: Hard memory limit (configurable, default 64MB), kill plugin if exceeded
- **[Risk] Infinite loop in plugin**: Mitigation: CPU cycle limit per tick, terminate plugin if exceeded
- **[Risk] Large state blob causes slow reload**: Mitigation: 1MB limit enforced, larger state = slower reload (documented)
- **[Risk] Breaking WIT contract changes**: Mitigation: Version the worlds, kernel rejects plugins with incompatible contract version

## Migration Plan

1. Add plugin-engine module to core_bin
2. Create WIT definition files in `wit/` directory
3. Implement Host Functions in kernel
4. Implement Security Gateway
5. Implement Plugin Manager with Shadow Loading
6. Add plugin loading to tick loop integration
7. Test with sample adapter and logic plugins

## Open Questions

- Should plugin logs be visible in kernel observability? (likely yes, via log host function)
- What's the default memory limit? (proposing 64MB)
- Should there be a maximum number of concurrent plugins? (defer to config)
- How to handle plugin panics vs normal returns? (both trigger supervisor recovery)