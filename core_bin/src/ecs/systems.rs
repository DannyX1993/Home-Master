use crate::bus::{Command, Event};
use crate::ecs::components::{ConfirmedState, DesiredState, LightState};
use hecs::{Entity, World};
use tracing::debug;

pub fn process_commands(
    world: &mut World,
    commands: Vec<Command>,
    change_buffer: &mut Vec<Entity>,
) -> Vec<Event> {
    let mut events = Vec::new();

    for cmd in commands {
        match cmd {
            Command::SetLightState { entity_id, on } => {
                debug!(
                    "Received command to set light state: entity={:?}, on={}",
                    entity_id, on
                );
                // Spawn a new entity for this command
                let spawned = world.spawn(());
                debug!("Spawned new entity {:?} for command", spawned);

                // Insert DesiredState on the spawned entity
                world
                    .insert_one(
                        spawned,
                        DesiredState {
                            inner: LightState { on },
                        },
                    )
                    .ok();
                change_buffer.push(spawned);
                events.push(Event::PhysicalCommandIssued {
                    entity_id: spawned,
                    command: format!("SET_LIGHT={}", on),
                });
            }
            Command::ConfirmLightState { entity_id, on } => {
                debug!(
                    "Received confirmation for light state: entity={:?}, on={}",
                    entity_id, on
                );
                // Spawn a new entity for this confirmation
                let spawned = world.spawn(());
                world
                    .insert_one(
                        spawned,
                        ConfirmedState {
                            inner: LightState { on },
                        },
                    )
                    .ok();
                change_buffer.push(spawned);
                events.push(Event::StateReconciled { entity_id: spawned });
            }
        }
    }

    events
}
