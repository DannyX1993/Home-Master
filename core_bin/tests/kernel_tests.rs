use core_bin::bus::{create_bus, Command, Event};
use core_bin::ecs::components::{ConfirmedState, DesiredState, LightState};
use core_bin::ecs::systems::process_commands;
use core_bin::models::{ReadModel, StateProjection};
use hecs::World;

#[test]
fn test_command_updates_desired_state() {
    let mut world = World::new();
    let commands = vec![Command::SetLightState {
        entity_id: unsafe { std::mem::transmute::<u64, hecs::Entity>(999) },
        on: true,
    }];
    let mut change_buffer = Vec::new();

    let events = process_commands(&mut world, commands, &mut change_buffer);

    // Verify an event was generated
    assert_eq!(events.len(), 1);
    let spawned_entity = match &events[0] {
        Event::PhysicalCommandIssued { entity_id, command } => {
            assert_eq!(command, "SET_LIGHT=true");
            *entity_id
        }
        _ => panic!("Expected PhysicalCommandIssued event"),
    };

    // Verify change buffer tracked the spawned entity
    assert!(change_buffer.contains(&spawned_entity));

    // Verify state was updated on the spawned entity
    let desired = world.get::<&DesiredState<LightState>>(spawned_entity);
    assert!(desired.is_ok());
    assert_eq!(desired.unwrap().inner.on, true);
}

#[test]
fn test_confirm_state_updates_confirmed() {
    let mut world = World::new();
    let commands = vec![Command::SetLightState {
        entity_id: unsafe { std::mem::transmute::<u64, hecs::Entity>(999) },
        on: true,
    }];
    let mut change_buffer = Vec::new();
    let events = process_commands(&mut world, commands, &mut change_buffer);
    let spawned_entity = match &events[0] {
        Event::PhysicalCommandIssued { entity_id, .. } => *entity_id,
        _ => panic!("Expected PhysicalCommandIssued event"),
    };

    // Now, confirm the state (with a different command entity ID)
    let commands = vec![Command::ConfirmLightState {
        entity_id: unsafe { std::mem::transmute::<u64, hecs::Entity>(888) },
        on: true,
    }];
    let events = process_commands(&mut world, commands, &mut change_buffer);

    // Verify StateReconciled event was generated
    assert_eq!(events.len(), 1);
    let confirmed_entity = match &events[0] {
        Event::StateReconciled { entity_id } => *entity_id,
        _ => panic!("Expected StateReconciled event"),
    };

    // Verify confirmed state was updated on the confirmed entity
    let confirmed = world.get::<&ConfirmedState<LightState>>(confirmed_entity);
    assert!(confirmed.is_ok());
    assert_eq!(confirmed.unwrap().inner.on, true);
}

#[test]
fn test_read_model_sync() {
    let world = World::new();
    let projection = StateProjection::new();
    let mut change_buffer = Vec::new();

    // Sync empty buffer
    projection.sync(&world, &mut change_buffer);

    let reader = projection.get_reader();
    assert_eq!(reader.entities.len(), 0);

    // Spawn an entity and manually add a component to the world
    let mut world = World::new();
    let entity = world.spawn((DesiredState {
        inner: LightState { on: true },
    },));

    let mut change_buffer = vec![entity];
    projection.sync(&world, &mut change_buffer);

    let reader = projection.get_reader();
    assert_eq!(reader.entities.len(), 1);
    assert!(reader.entities.contains_key(&entity));
}

#[test]
fn test_bus_mpsc_communication() {
    let (kernel_bus, async_bus) = create_bus(10);

    // Send a command from async side
    let cmd = Command::SetLightState {
        entity_id: unsafe { std::mem::transmute::<u64, hecs::Entity>(123) },
        on: true,
    };
    async_bus.cmd_sender.send(cmd.clone()).unwrap();

    // Receive it on kernel side
    let received = kernel_bus.cmd_receiver.try_recv();
    assert!(received.is_ok());
    match received.unwrap() {
        Command::SetLightState { entity_id, .. } => {
            let id = unsafe { std::mem::transmute::<hecs::Entity, u64>(entity_id) };
            assert_eq!(id, 123);
        }
        _ => panic!("Expected SetLightState command"),
    }
}
