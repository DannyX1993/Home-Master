use crate::bus::Command;
use crate::bus::KernelBus;
use crate::ecs::systems::process_commands;
use crate::models::sync::StateProjection;
use hecs::{Entity, World};
use std::sync::Arc;
use std::time::Duration;
use tracing::info;

pub mod persistence;
pub use persistence::EventLogger;

pub struct Kernel {
    bus: KernelBus,
    world: World,
    state_projection: Arc<StateProjection>,
}

impl Kernel {
    pub fn new(bus: KernelBus, state_projection: Arc<StateProjection>) -> Self {
        Self {
            bus,
            world: World::new(),
            state_projection,
        }
    }

    /// Fetches all currently pending commands from the bus without blocking.
    /// This allows the kernel to drain the queue in batches and minimize lock contention.
    pub fn drain_commands(&self) -> Vec<Command> {
        let mut batch = Vec::new();
        // try_recv returns Ok(cmd) if a message is available, or Err(TryRecvError::Empty) if it's empty.
        while let Ok(cmd) = self.bus.cmd_receiver.try_recv() {
            batch.push(cmd);
        }
        batch
    }

    pub fn run(mut self) {
        info!("Kernel thread started.");
        // A simple target tick rate (e.g., 60 Ticks Per Second)
        let tick_duration = Duration::from_micros(16666);

        loop {
            let start = std::time::Instant::now();
            let mut change_buffer: Vec<Entity> = Vec::new();

            // 1. Ingest
            let commands = self.drain_commands();

            // 2. Systems (Process commands & tick simulation)
            let events = process_commands(&mut self.world, commands, &mut change_buffer);

            // 3. Sync Read-Model
            self.state_projection.sync(&self.world, &mut change_buffer);

            // 4. Send output events to Async world
            for event in events {
                if let Err(e) = self.bus.event_sender.send(event) {
                    tracing::error!("Failed to send event to async bus: {}", e);
                }
            }

            // Yield / Sleep to maintain tick rate
            let elapsed = start.elapsed();
            if elapsed < tick_duration {
                std::thread::sleep(tick_duration - elapsed);
            } else {
                tracing::warn!("Tick took too long: {:?}", elapsed);
            }
        }
    }
}
