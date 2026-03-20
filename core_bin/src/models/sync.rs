use crate::ecs::components::{ConfirmedState, DesiredState, LightState};
use crate::models::read_model::{EntityState, ReadModel};
use arc_swap::ArcSwap;
use hecs::{Entity, World};
use std::sync::Arc;
use tracing::debug;

pub struct StateProjection {
    read_model: ArcSwap<ReadModel>,
}

impl Default for StateProjection {
    fn default() -> Self {
        Self::new()
    }
}

impl StateProjection {
    pub fn new() -> Self {
        Self {
            read_model: ArcSwap::from_pointee(ReadModel::new()),
        }
    }

    pub fn get_reader(&self) -> Arc<ReadModel> {
        self.read_model.load_full()
    }

    pub fn get(&self, entity_id: &str) -> Option<Vec<u8>> {
        serde_json::to_vec(&entity_id).ok()
    }

    pub fn sync(&self, world: &World, change_buffer: &mut Vec<Entity>) {
        if change_buffer.is_empty() {
            return;
        }

        // 1. Clone the current ReadModel (cheap if not huge, or we could use persistent data structures later)
        let mut new_model = (**self.read_model.load()).clone();

        // 2. Apply deltas
        for entity in change_buffer.drain(..) {
            let mut state = new_model.entities.remove(&entity).unwrap_or_default();

            // Extract components and update state
            if let Ok(desired) = world.get::<&DesiredState<LightState>>(entity) {
                state.desired_light = Some((*desired).clone());
            }
            if let Ok(confirmed) = world.get::<&ConfirmedState<LightState>>(entity) {
                state.confirmed_light = Some((*confirmed).clone());
            }

            new_model.entities.insert(entity, state);
        }

        // 3. Pointer Swap
        debug!(
            "Syncing ReadModel with {} entities",
            new_model.entities.len()
        );
        self.read_model.store(Arc::new(new_model));
    }
}
