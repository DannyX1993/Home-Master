pub mod kernel;
pub mod bus;
pub mod ecs;
pub mod models;

use std::sync::Arc;
use std::thread;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::bus::create_bus;
use crate::kernel::Kernel;
use crate::models::StateProjection;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        // .with_env_filter(EnvFilter::from_default_env())
        .init();

    info!("HomeMaster Core initializing...");

    // 1. Setup shared state and bus
    let (kernel_bus, async_bus) = create_bus(10_000); // High capacity for batches
    let state_projection = Arc::new(StateProjection::new());

    // 2. Spawn Kernel Thread (Sync)
    let kernel_state_projection = state_projection.clone();
    let kernel_handle = thread::spawn(move || {
        let kernel = Kernel::new(kernel_bus, kernel_state_projection);
        kernel.run();
    });

    // 3. Keep main thread alive / wait for shutdown signal
    // For now we just sleep infinitely or until we build proper shutdown
    tokio::time::sleep(tokio::time::Duration::from_secs(u64::MAX)).await;
    
    // We would eventually join this
    // kernel_handle.join().unwrap();
}
