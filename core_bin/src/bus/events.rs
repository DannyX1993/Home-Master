use hecs::Entity;

#[derive(Debug, Clone)]
pub enum Event {
    // Fired when the system wants the physical device to change
    PhysicalCommandIssued { entity_id: Entity, command: String },
    // Fired when the system reconciles a discrepancy
    StateReconciled { entity_id: Entity },
}
