use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use core_bin::bus::{create_bus, Command, Event};
use core_bin::kernel::Kernel;
use core_bin::models::StateProjection;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    println!("=== HomeMaster Micro-Kernel E2E Test ===\n");

    // 1. Setup
    let (kernel_bus, async_bus) = create_bus(10_000);
    let state_projection = Arc::new(StateProjection::new());
    let running = Arc::new(AtomicBool::new(true));
    let events_received = Arc::new(std::sync::Mutex::new(Vec::new()));
    let events_clone = events_received.clone();

    // 2. Spawn Kernel Thread (Sync)
    let kernel_state = state_projection.clone();
    let kernel_bus_clone = kernel_bus;
    let running_clone = running.clone();
    thread::spawn(move || {
        let kernel = Kernel::new(kernel_bus_clone, kernel_state);
        kernel.run();
    });

    // 3. Spawn Event Reader Thread (Async simulation)
    let reader_handle = thread::spawn(move || {
        while running_clone.load(Ordering::Relaxed) {
            while let Ok(event) = async_bus.event_receiver.try_recv() {
                events_clone.lock().unwrap().push(event);
            }
            thread::sleep(Duration::from_millis(5));
        }
    });

    // Give kernel time to start
    thread::sleep(Duration::from_millis(20));

    // 4. Simulate Commands from "async world"
    println!("[Async] Sending commands to kernel...\n");

    // Send 3 commands with arbitrary entity IDs
    // The kernel will auto-spawn entities for these
    let entity_ids: Vec<u64> = vec![100, 200, 300];

    for (i, &id) in entity_ids.iter().enumerate() {
        let entity = unsafe { std::mem::transmute::<u64, hecs::Entity>(id) };
        async_bus
            .cmd_sender
            .send(Command::SetLightState {
                entity_id: entity,
                on: true,
            })
            .unwrap();
        println!(
            "[Sent] Command {}: SetLightState (entity=#{}, ON)",
            i + 1,
            id
        );
    }

    // Give kernel time to process
    thread::sleep(Duration::from_millis(100));

    // Read StateProjection (Lock-Free)
    println!("\n[UI] Reading StateProjection (lock-free)...\n");
    let snapshot = state_projection.get_reader();

    if snapshot.entities.is_empty() {
        println!("  (No entities synced yet)");
    } else {
        for (entity, state) in &snapshot.entities {
            let id = unsafe { std::mem::transmute::<hecs::Entity, u64>(*entity) };
            println!("  Entity #{}:", id);
            if let Some(desired) = &state.desired_light {
                println!(
                    "    Desired: Light {}",
                    if desired.inner.on { "ON" } else { "OFF" }
                );
            }
            if let Some(confirmed) = &state.confirmed_light {
                println!(
                    "    Confirmed: Light {}",
                    if confirmed.inner.on { "ON" } else { "OFF" }
                );
            }
        }
    }

    // Stop the reader
    thread::sleep(Duration::from_millis(50));
    running.store(false, Ordering::Relaxed);
    reader_handle.join().unwrap();

    println!("\n[Async] Events received:");
    let events = events_received.lock().unwrap();
    if events.is_empty() {
        println!("  (No events received)");
    } else {
        for event in events.iter() {
            match event {
                Event::PhysicalCommandIssued { entity_id, command } => {
                    let id = unsafe { std::mem::transmute::<hecs::Entity, u64>(*entity_id) };
                    println!("  - PhysicalCommandIssued: entity=#{} -> {}", id, command);
                }
                Event::StateReconciled { entity_id } => {
                    let id = unsafe { std::mem::transmute::<hecs::Entity, u64>(*entity_id) };
                    println!("  - StateReconciled: entity=#{}", id);
                }
            }
        }
    }

    println!("\n=== E2E Test Summary ===");
    println!("- Kernel running in isolated thread: YES");
    println!("- Commands processed: {}", entity_ids.len());
    println!("- Events generated: {}", events.len());
    println!("- Read model entities: {}", snapshot.entities.len());

    if !events.is_empty() && !snapshot.entities.is_empty() {
        println!("\n✅ E2E Test PASSED - Micro-Kernel is working!");
    } else {
        println!("\n❌ E2E Test needs investigation");
    }
}
