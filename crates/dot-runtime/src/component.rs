//! Object-oriented component contract.

use super::{ComponentContext, ComponentRenderError};
use super::View;
use std::any::Any;

/// A component implementation whose value is owned by the runtime.
///
/// Implement this alongside ComponentDefinition on a concrete component type.
/// Rendering receives shared access to the component value; update props
/// through ComponentRuntime::object_mut before rendering. Persistent mutable
/// state should use the supplied component context.
pub trait ObjectComponent: Any {
    /// Produces this component's declarative output.
    ///
    /// The returned view may contain host nodes, fragments, or nested function
    /// and object component invocations. The runtime evaluates those children.
    fn render(&self, context: &mut ComponentContext<'_>) -> Result<View, ComponentRenderError>;

    #[doc(hidden)]
    fn as_any_mut(&mut self) -> &mut dyn Any;
}
