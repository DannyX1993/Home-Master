use hecs::Entity;

// We use an intermediate representation for Entity to allow serialization easily,
// or we just skip serialization for now if it's strictly in-memory.
// Let's assume in-memory for the base implementation of the bus.
#[derive(Debug, Clone)]
pub enum Command {
    // Basic test command to mutate state
    SetLightState { entity_id: Entity, on: bool },
    // E.g., device adapter confirms state
    ConfirmLightState { entity_id: Entity, on: bool },
}
