use crate::bus::Command;
use crate::ecs::components::{ConfirmedState, DesiredState, LightState};
use hecs::World;
use tracing::info;

pub fn reconcile_state(world: &mut World) -> Vec<Command> {
    let mut corrective_commands = Vec::new();

    for entity_ref in world.iter() {
        let entity = entity_ref.entity();
        if let Ok(desired) = world.get::<&DesiredState<LightState>>(entity) {
            if let Ok(confirmed) = world.get::<&ConfirmedState<LightState>>(entity) {
                if desired.inner != confirmed.inner {
                    info!("Reconciliation: Mismatch for entity {:?}. Desired={:?}, Confirmed={:?}. Re-issuing command.", 
                        entity, desired.inner, confirmed.inner);
                    corrective_commands.push(Command::SetLightState {
                        entity_id: entity,
                        on: desired.inner.on,
                    });
                }
            }
        }
    }

    corrective_commands
}

pub fn bootstrap_physical_state(_world: &mut World) {
    info!("Bootstrapping physical state (stub)...");
}
