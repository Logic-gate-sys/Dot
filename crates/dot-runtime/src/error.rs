//! Component state, render, and object-mount errors.

use super::{ComponentInstanceId, StateSlotId};
use std::fmt;

/// Errors returned when accessing component-owned state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateError {
    /// The requested component instance is not currently mounted.
    UnknownInstance(ComponentInstanceId),
    /// The slot exists but was previously initialized with a different Rust type.
    TypeMismatch {
        /// Component instance that owns the slot.
        instance_id: ComponentInstanceId,
        /// State slot with the incompatible value type.
        slot: StateSlotId,
    },
}

impl fmt::Display for StateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownInstance(instance_id) => {
                write!(
                    formatter,
                    "component instance {} is not mounted",
                    instance_id.get()
                )
            }
            Self::TypeMismatch { instance_id, slot } => write!(
                formatter,
                "state slot {} on component instance {} has a different value type",
                slot.get(),
                instance_id.get()
            ),
        }
    }
}

impl std::error::Error for StateError {}

/// A failure while invoking a component render function.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentRenderError {
    message: String,
}

impl ComponentRenderError {
    /// Creates a render error with a diagnostic message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Returns the diagnostic message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ComponentRenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ComponentRenderError {}

/// An error while attaching an object value to a component instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectMountError {
    /// The requested component instance is not mounted.
    UnknownInstance(ComponentInstanceId),
    /// The object's Rust type differs from the component boundary's definition.
    TypeMismatch(ComponentInstanceId),
    /// An object value is already attached to this instance.
    AlreadyMounted(ComponentInstanceId),
}

impl fmt::Display for ObjectMountError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownInstance(id) => {
                write!(formatter, "component instance {} is not mounted", id.get())
            }
            Self::TypeMismatch(id) => {
                write!(
                    formatter,
                    "object type does not match component instance {}",
                    id.get()
                )
            }
            Self::AlreadyMounted(id) => {
                write!(
                    formatter,
                    "component instance {} already has an object value",
                    id.get()
                )
            }
        }
    }
}

impl std::error::Error for ObjectMountError {}

