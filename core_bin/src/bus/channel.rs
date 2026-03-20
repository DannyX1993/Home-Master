use crate::bus::{Command, Event};
use flume::{Receiver, Sender};

// Defines the boundary between async (Tokio) and sync (Kernel) worlds.

pub struct KernelBus {
    pub cmd_receiver: Receiver<Command>,
    pub event_sender: Sender<Event>,
}

pub struct AsyncBus {
    pub cmd_sender: Sender<Command>,
    pub event_receiver: Receiver<Event>,
}

pub fn create_bus(capacity: usize) -> (KernelBus, AsyncBus) {
    let (cmd_tx, cmd_rx) = flume::bounded(capacity);
    let (event_tx, event_rx) = flume::bounded(capacity);

    (
        KernelBus {
            cmd_receiver: cmd_rx,
            event_sender: event_tx,
        },
        AsyncBus {
            cmd_sender: cmd_tx,
            event_receiver: event_rx,
        },
    )
}
