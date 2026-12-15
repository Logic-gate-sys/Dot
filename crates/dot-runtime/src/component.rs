//! Object-oriented component contract.

use std::any::Any;
use super::{ComponentContext, ComponentRenderError};
use dot_core::{ComponentDefinition, Node};

/// A component implementation whose value is owned by the runtime.
///
/// Implement this alongside ComponentDefinition on a concrete component type.
/// Rendering receives shared access to the component value; update props
/// through ComponentRuntime::object_mut before rendering. Persistent mutable
/// state should use the supplied component context.
pub trait ObjectComponent: Any {
    /// Produces this component's host-facing output.
    fn render(&self, context: &mut ComponentContext<'_>) -> Result<Node, ComponentRenderError>;

    #[doc(hidden)]
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

