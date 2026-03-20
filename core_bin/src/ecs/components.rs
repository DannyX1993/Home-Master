// DesiredState and ConfirmedState are wrappers around any specific state type T.
// We make them cloneable so they can easily be copied out into the read model.

#[derive(Debug, Clone, PartialEq)]
pub struct DesiredState<T: Clone + Send + Sync + 'static> {
    pub inner: T,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmedState<T: Clone + Send + Sync + 'static> {
    pub inner: T,
}

// For example, a simple Light component
#[derive(Debug, Clone, PartialEq)]
pub struct LightState {
    pub on: bool,
}
