//! Runtime-owned component and state-slot identities.

use dot_core::{ComponentTypeId, NodePath};

/// Runtime-allocated identity for one mounted component occurrence.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ComponentInstanceId(pub(crate) u64);

impl ComponentInstanceId {
    /// Returns the numeric identity assigned by this runtime.
    #[must_use]
    pub fn get(self) -> u64 {
        self.0
    }
}

/// Identifies a persistent state slot within one component instance.
///
/// Slot indices are intended to be assigned deterministically by a future
/// component context or generated code. They are not globally unique.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct StateSlotId(u32);

impl StateSlotId {
    /// Creates a state-slot identifier from a deterministic slot index.
    #[must_use]
    pub fn new(index: u32) -> Self {
        Self(index)
    }

    /// Returns the slot index.
    #[must_use]
    pub fn get(self) -> u32 {
        self.0
    }
}

/// The current committed location and definition of a component instance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentInstance {
    pub(crate) id: ComponentInstanceId,
    pub(crate) component_type: ComponentTypeId,
    pub(crate) path: NodePath,
}

impl ComponentInstance {
    /// Returns the runtime-allocated instance identity.
    #[must_use]
    pub fn id(&self) -> ComponentInstanceId {
        self.id
    }

    /// Returns the component definition identity.
    #[must_use]
    pub fn component_type(&self) -> ComponentTypeId {
        self.component_type
    }

    /// Returns the component's location in the currently committed snapshot.
    #[must_use]
    pub fn path(&self) -> &NodePath {
        &self.path
    }
}

