## 1. Workspace Setup

- [x] 1.1 Create `Cargo.toml` at the root to configure the virtual workspace (members = ["core_bin"])
- [x] 1.2 Generate the `core_bin` project using `cargo new core_bin --bin`

## 2. Dependencies

- [x] 2.1 Add `tokio` (with `full` features), `tracing`, and `tracing-subscriber` (with `env-filter` feature) to `core_bin/Cargo.toml`

## 3. Observability Implementation

- [x] 3.1 Update `core_bin/src/main.rs` to configure `tracing_subscriber` with `EnvFilter` and formatting
- [x] 3.2 Add the `#[tokio::main]` macro to the `main` function in `core_bin/src/main.rs`
- [x] 3.3 Add an `info!` log inside the async main to verify the integration ("HomeMaster Core initializing...")

## 4. Verification

- [x] 4.1 Run `cargo build` in the root directory to ensure the workspace compiles successfully
- [x] 4.2 Run `RUST_LOG=info cargo run` to verify the log output is emitted correctly
