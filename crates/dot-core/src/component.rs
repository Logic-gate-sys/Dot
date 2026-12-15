//! Component definition identity shared by function- and type-authored components.

use std::any::TypeId;

/// Marks a user-defined component type for type-based authoring.
///
/// Implement this on a zero-sized marker or on the component's concrete type.
/// The type is used for identity; `NAME` is diagnostic metadata only.
pub trait ComponentDefinition: 'static {
    /// Human-readable name used in diagnostics and tree inspection.
    const NAME: &'static str;
}

/// Opaque identity for a component definition within the current process.
///
/// This wraps Rust's `TypeId`. It is intentionally not serializable and must
/// not be persisted across process launches or used as a component instance ID.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ComponentTypeId(TypeId);

impl ComponentTypeId {
    /// Returns the process-local identity for a Rust type.
    #[must_use]
    pub fn of<T: 'static>() -> Self {
        Self(TypeId::of::<T>())
    }
}
