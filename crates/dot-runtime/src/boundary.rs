//! Helpers that keep a component boundary around its rendered output.

use super::{ComponentContext, ComponentRenderError, ComponentRuntime, ObjectComponent};
use dot_core::{ComponentDefinition, Node};
use std::fmt;

impl ComponentRuntime {
    /// Invokes a function component and returns its output inside a component boundary.
    ///
    /// Keeping this boundary in the committed tree gives the runtime a stable
    /// place to reconcile the component instance independently of its host output.
    /// The function item must be Copy so its definition identity can be attached
    /// after invocation.
    ///
    /// This is a composition primitive, not yet a recursive evaluator. Nested
    /// component boundaries in the returned node are retained as-is; callers
    /// still control when child components are invoked.
    pub fn render_function_boundary<P, F, E>(
        &mut self,
        instance_id: super::ComponentInstanceId,
        render: F,
        props: &P,
    ) -> Result<Node, ComponentRenderError>
    where
        P: 'static,
        F: Fn(&P, &mut ComponentContext<'_>) -> Result<Node, E> + Copy + 'static,
        E: fmt::Display,
    {
        let output = self.render_function(instance_id, render, props)?;
        Ok(Node::function_component(render, [output]))
    }

    /// Invokes a mounted object component and retains its component boundary.
    ///
    /// This is a composition primitive, not yet a recursive evaluator. Nested
    /// component boundaries in the returned node are retained as-is; callers
    /// still control when child components are invoked.
    pub fn render_object_boundary<C>(
        &mut self,
        instance_id: super::ComponentInstanceId,
    ) -> Result<Node, ComponentRenderError>
    where
        C: ObjectComponent + ComponentDefinition,
    {
        let output = self.render_object(instance_id)?;
        Ok(Node::component::<C>([output]))
    }
}
