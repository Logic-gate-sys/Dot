//! Per-invocation state access with transactional writes.

use std::any::Any;
use std::collections::BTreeMap;

use super::{ComponentInstanceId, StateError, StateSlotId};
/// Runtime access to state slots for the component currently being rendered.
///
/// Writes are staged for the duration of one render and become visible only
/// after that render succeeds.
pub(crate) type StateStore = BTreeMap<(ComponentInstanceId, StateSlotId), Box<dyn Any>>;

/// State access scoped to one component render invocation.
pub struct ComponentContext<'a> {
    instance_id: ComponentInstanceId,
    current: &'a StateStore,
    pub(crate) staged: StateStore,
}

impl<'a> ComponentContext<'a> {
    pub(crate) fn new(
        instance_id: ComponentInstanceId,
        current: &'a StateStore,
    ) -> Self {
        Self {
            instance_id,
            current,
            staged: BTreeMap::new(),
        }
    }

    /// Returns the identity of the component being rendered.
    #[must_use]
    pub fn instance_id(&self) -> ComponentInstanceId {
        self.instance_id
    }

    /// Reads a cloned value from this component's state.
    pub fn state<T: Clone + 'static>(&self, slot: StateSlotId) -> Result<Option<T>, StateError> {
        let key = (self.instance_id, slot);
        self.staged
            .get(&key)
            .or_else(|| self.current.get(&key))
            .map(|value| {
                value
                    .downcast_ref::<T>()
                    .cloned()
                    .ok_or(StateError::TypeMismatch {
                        instance_id: self.instance_id,
                        slot,
                    })
            })
            .transpose()
    }

    /// Stages a state value to be committed if the current render succeeds.
    pub fn set_state<T: 'static>(&mut self, slot: StateSlotId, value: T) {
        self.staged
            .insert((self.instance_id, slot), Box::new(value));
    }

    /// Reads a state value or stages its initialization exactly once.
    pub fn state_or_insert_with<T: Clone + 'static>(
        &mut self,
        slot: StateSlotId,
        initialize: impl FnOnce() -> T,
    ) -> Result<T, StateError> {
        if let Some(value) = self.state::<T>(slot)? {
            return Ok(value);
        }
        let value = initialize();
        self.set_state(slot, value.clone());
        Ok(value)
    }
}

