use crate::ecs::components::{ConfirmedState, DesiredState, LightState};
use hecs::Entity;
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct EntityState {
    pub desired_light: Option<DesiredState<LightState>>,
    pub confirmed_light: Option<ConfirmedState<LightState>>,
}

#[derive(Debug, Clone, Default)]
pub struct ReadModel {
    pub entities: HashMap<Entity, EntityState>,
}

impl ReadModel {
    pub fn new() -> Self {
        Self {
            entities: HashMap::new(),
        }
    }
}
