use crate::bus::Event;
use flume::Receiver;
use tracing::{info, debug};

pub struct EventLogger {
    receiver: Receiver<Event>,
}

impl EventLogger {
    pub fn new(receiver: Receiver<Event>) -> Self {
        Self { receiver }
    }

    pub async fn run(&self) {
        info!("Event Logger started.");
        // Stub for mmap writing
        // In a full implementation, we would open a file with mmap and write events to it
        // to provide async durability.
        while let Ok(event) = self.receiver.recv_async().await {
            debug!("Persisting event: {:?}", event);
            // mmap_write(&event); // Placeholder for actual mmap logic
        }
    }
}
