//! Runtime-owned declarative views and component invocation descriptors.

use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;

use dot_core::{ComponentDefinition, ComponentTypeId, Node};

use super::{ComponentContext, ComponentRenderError, ObjectComponent};

type ObjectFactory = dyn FnOnce() -> Box<dyn ObjectComponent>;

type FunctionRenderer =
    dyn for<'a> Fn(&dyn Any, &mut ComponentContext<'a>) -> Result<View, ComponentRenderError>;

/// A declarative view before component evaluation.
///
/// Unlike `dot_core::Node`, a `View` may contain executable component
/// invocations and erased props. It is therefore owned by dot-runtime and is
/// never passed directly to a host renderer.
pub enum View {
    /// A text value.
    Text(String),
    /// A host element with a kind and declarative children.
    Element {
        /// Host element kind.
        kind: String,
        /// Optional key scoped to this view's parent's children.
        key: Option<String>,
        /// Child views in display order.
        children: Vec<View>,
    },
    /// A transparent grouping of sibling views.
    Fragment(Vec<View>),
    /// A function component invocation.
    Function(FunctionInvocation),
    /// An object component declaration. Its runtime-owned value is attached
    /// when the evaluator matches and mounts this component occurrence.
    Object(ObjectInvocation),
}

/// A function invocation keeps props and its renderer together until evaluation.
pub struct FunctionInvocation {
    component_type: ComponentTypeId,
    name: &'static str,
    key: Option<String>,
    props: Box<dyn Any>,
    render: Box<FunctionRenderer>,
}

/// An object component occurrence awaiting runtime-owned instance attachment.
pub struct ObjectInvocation {
    component_type: ComponentTypeId,
    name: &'static str,
    key: Option<String>,
    factory: Option<Box<ObjectFactory>>,
}

impl View {
    /// Creates a text view.
    #[must_use]
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(value.into())
    }

    /// Creates a host element view.
    #[must_use]
    pub fn element(kind: impl Into<String>, children: impl IntoIterator<Item = View>) -> Self {
        Self::Element {
            kind: kind.into(),
            key: None,
            children: children.into_iter().collect(),
        }
    }

    /// Creates a transparent group that can emit zero, one, or many siblings.
    #[must_use]
    pub fn fragment(children: impl IntoIterator<Item = View>) -> Self {
        Self::Fragment(children.into_iter().collect())
    }

    /// Declares a function component invocation with typed props at the call site.
    ///
    /// The concrete props type is checked again when the evaluator invokes the
    /// erased renderer. The function item's Rust type is the component definition
    /// identity; props are supplied anew on each view construction.
    pub fn function<P, F, E>(props: P, render: F) -> Self
    where
        P: 'static,
        F: for<'a> Fn(&P, &mut ComponentContext<'a>) -> Result<View, E> + 'static,
        E: fmt::Display + 'static,
    {
        Self::Function(FunctionInvocation {
            component_type: ComponentTypeId::of::<F>(),
            name: std::any::type_name::<F>(),
            key: None,
            props: Box::new(props),
            render: Box::new(move |erased_props, context| {
                let props = erased_props.downcast_ref::<P>().ok_or_else(|| {
                    ComponentRenderError::new("function component props type mismatch")
                })?;
                render(props, context).map_err(|error| ComponentRenderError::new(error.to_string()))
            }),
        })
    }

    /// Declares an object component occurrence by its concrete component type.
    ///
    /// The evaluator will match this declaration to a component instance and
    /// obtain the runtime-owned object value before calling its render method.
    #[must_use]
    pub fn object<C: ComponentDefinition + ObjectComponent + Default>() -> Self {
        Self::object_with(C::default())
    }

    /// Declares an object component using an explicitly constructed value.
    ///
    /// The runtime takes ownership of the value when this declaration is
    /// evaluated. This supports object components with constructor arguments
    /// and avoids requiring every object component to implement Default.
    #[must_use]
    pub fn object_with<C: ComponentDefinition + ObjectComponent>(component: C) -> Self {
        Self::Object(ObjectInvocation {
            component_type: ComponentTypeId::of::<C>(),
            name: C::NAME,
            key: None,
            factory: Some(Box::new(move || Box::new(component))),
        })
    }

    /// Assigns a sibling key to an element or component occurrence.
    #[must_use]
    pub fn with_key(self, key: impl Into<String>) -> Self {
        let key = Some(key.into());
        match self {
            Self::Element { kind, children, .. } => Self::Element {
                kind,
                key,
                children,
            },
            Self::Function(mut invocation) => {
                invocation.key = key;
                Self::Function(invocation)
            }
            Self::Object(mut invocation) => {
                invocation.key = key;
                Self::Object(invocation)
            }
            view @ (Self::Text(_) | Self::Fragment(_)) => {
                // Text and fragments are transparent/non-identity-bearing.
                // Keep the API total without attaching a key to either.
                view
            }
        }
    }

    /// Returns the stable sibling key, if this view can carry one.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        match self {
            Self::Element { key, .. } => key.as_deref(),
            Self::Function(invocation) => invocation.key.as_deref(),
            Self::Object(invocation) => invocation.key.as_deref(),
            Self::Text(_) | Self::Fragment(_) => None,
        }
    }

    /// Returns direct children for host elements and fragments.
    ///
    /// Component children are produced by evaluation and are not available
    /// before their renderer is invoked.
    #[must_use]
    pub fn children(&self) -> &[View] {
        match self {
            Self::Element { children, .. } | Self::Fragment(children) => children,
            Self::Text(_) | Self::Function(_) | Self::Object(_) => &[],
        }
    }

    /// Returns the component definition identity for component declarations.
    #[must_use]
    pub fn component_type_id(&self) -> Option<ComponentTypeId> {
        match self {
            Self::Function(invocation) => Some(invocation.component_type),
            Self::Object(invocation) => Some(invocation.component_type),
            Self::Text(_) | Self::Element { .. } | Self::Fragment(_) => None,
        }
    }

    #[allow(dead_code)] // Used by the recursive evaluator introduced in this milestone.
    pub(crate) fn invoke_function(
        &self,
        context: &mut ComponentContext<'_>,
    ) -> Result<View, ComponentRenderError> {
        let Self::Function(invocation) = self else {
            return Err(ComponentRenderError::new(
                "attempted to invoke a non-function view",
            ));
        };
        (invocation.render)(invocation.props.as_ref(), context)
    }

    #[allow(dead_code)] // Used by the recursive evaluator introduced in this milestone.
    pub(crate) fn create_object(&mut self) -> Option<Box<dyn ObjectComponent>> {
        match self {
            Self::Object(invocation) => invocation.factory.take().map(|factory| factory()),
            _ => None,
        }
    }

    /// Returns the diagnostic name of an object component declaration.
    #[must_use]
    pub fn object_name(&self) -> Option<&'static str> {
        match self {
            Self::Object(invocation) => Some(invocation.name),
            _ => None,
        }
    }

    #[allow(dead_code)] // Used by the recursive evaluator introduced in this milestone.
    pub(crate) fn function_name(&self) -> Option<&'static str> {
        match self {
            Self::Function(invocation) => Some(invocation.name),
            _ => None,
        }
    }

    /// Validates duplicate keys in this view's declared child structure.
    ///
    /// This is convenient for a single root view. For a root component that
    /// returns multiple sibling views, use View::validate_sibling_keys
    /// directly so no synthetic fragment is required.
    pub fn validate_declared_keys(&self) -> Result<(), ComponentRenderError> {
        match self {
            Self::Fragment(children) | Self::Element { children, .. } => {
                Self::validate_sibling_keys(children)
            }
            Self::Text(_) | Self::Function(_) | Self::Object(_) => Ok(()),
        }
    }

    /// Validates duplicate keys in a sibling collection before evaluation.
    ///
    /// Fragments are transparent, so keys on their descendants share the
    /// surrounding parent's sibling scope. Element children form a new scope.
    /// Component output is not available until invocation and must be validated
    /// again immediately after that component returns, before evaluating its
    /// children. This function never invokes user code.
    pub fn validate_sibling_keys(views: &[View]) -> Result<(), ComponentRenderError> {
        fn flatten<'a>(view: &'a View, siblings: &mut Vec<&'a View>) {
            match view {
                View::Fragment(children) => {
                    for child in children {
                        flatten(child, siblings);
                    }
                }
                other => siblings.push(other),
            }
        }

        let mut flattened = Vec::new();
        for view in views {
            flatten(view, &mut flattened);
        }

        let mut first_indices = BTreeMap::<&str, usize>::new();
        for (index, view) in flattened.iter().enumerate() {
            if let Some(key) = view.key() {
                if let Some(first_index) = first_indices.get(key) {
                    return Err(ComponentRenderError::new(format!(
                        "duplicate sibling key '{key}' at positions {first_index} and {index}"
                    )));
                }
                first_indices.insert(key, index);
            }

            if let View::Element { children, .. } = view {
                Self::validate_sibling_keys(children)?;
            }
        }
        Ok(())
    }

    /// Projects a host-only view subtree into zero or more core nodes.
    ///
    /// Fragments are flattened rather than represented as synthetic host
    /// elements. Component invocations are rejected because only the recursive
    /// evaluator may project them after successful evaluation.
    pub fn into_host_nodes(self) -> Result<Vec<Node>, ComponentRenderError> {
        match self {
            Self::Text(value) => Ok(vec![Node::text(value)]),
            Self::Element {
                kind,
                key,
                children,
            } => {
                let mut host_children = Vec::new();
                for child in children {
                    host_children.extend(child.into_host_nodes()?);
                }
                let node = Node::element(kind, host_children);
                Ok(vec![match key {
                    Some(key) => node.with_key(key),
                    None => node,
                }])
            }
            Self::Fragment(children) => {
                let mut nodes = Vec::new();
                for child in children {
                    nodes.extend(child.into_host_nodes()?);
                }
                Ok(nodes)
            }
            Self::Function(_) | Self::Object(_) => Err(ComponentRenderError::new(
                "component invocation must be evaluated before host projection",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ObjectComponent, View};
    use dot_core::ComponentDefinition;

    #[derive(Default)]
    struct Panel;
    impl ComponentDefinition for Panel {
        const NAME: &'static str = "Panel";
    }

    impl ObjectComponent for Panel {
        fn render(
            &self,
            _: &mut super::super::ComponentContext<'_>,
        ) -> Result<dot_core::Node, super::super::ComponentRenderError> {
            Ok(dot_core::Node::text("panel"))
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    struct TitleProps(String);

    struct ConstructedPanel {
        title: String,
    }

    impl ComponentDefinition for ConstructedPanel {
        const NAME: &'static str = "ConstructedPanel";
    }

    impl ObjectComponent for ConstructedPanel {
        fn render(
            &self,
            _: &mut super::super::ComponentContext<'_>,
        ) -> Result<dot_core::Node, super::super::ComponentRenderError> {
            Ok(dot_core::Node::text(self.title.clone()))
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    fn title(
        props: &TitleProps,
        _: &mut super::super::ComponentContext<'_>,
    ) -> Result<View, &'static str> {
        Ok(View::text(props.0.clone()))
    }

    #[test]
    fn function_views_keep_props_typed_at_the_call_site() {
        let view = View::function(TitleProps(String::from("hello")), title);
        assert!(view.component_type_id().is_some());
        assert!(view.function_name().unwrap().contains("title"));
    }

    #[test]
    fn function_invocation_receives_the_typed_props_value() {
        let view = View::function(TitleProps(String::from("hello from props")), title);
        let state = super::super::StateStore::default();
        let mut context =
            super::super::ComponentContext::new(super::super::ComponentInstanceId(1), &state);

        let output = view.invoke_function(&mut context).unwrap();
        let nodes = output.into_host_nodes().unwrap();
        assert_eq!(nodes[0].text_content(), "hello from props");
    }

    #[test]
    fn object_views_expose_definition_identity_and_key() {
        let mut view = View::object::<Panel>().with_key("panel");
        assert!(view.component_type_id().is_some());
        assert_eq!(view.key(), Some("panel"));
        assert_eq!(view.object_name(), Some("Panel"));
        assert!(view.create_object().is_some());
    }

    #[test]
    fn object_with_accepts_constructor_values_without_default() {
        let mut view = View::object_with(ConstructedPanel {
            title: String::from("configured"),
        });

        assert_eq!(view.object_name(), Some("ConstructedPanel"));
        assert!(view.create_object().is_some());
        assert!(view.create_object().is_none());
    }

    #[test]
    fn fragments_flatten_without_creating_host_pseudo_elements() {
        let view = View::fragment([
            View::text("first"),
            View::fragment([View::element("Label", [View::text("second")])]),
        ]);

        let nodes = view.into_host_nodes().unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].text_content(), "first");
        assert_eq!(nodes[1].kind(), Some("Label"));
        assert_eq!(nodes[1].text_content(), "second");
    }

    #[test]
    fn keyed_host_elements_keep_their_key_during_projection() {
        let nodes = View::element("Card", [View::text("content")])
            .with_key("card")
            .into_host_nodes()
            .unwrap();

        assert_eq!(nodes[0].key(), Some("card"));
        assert_eq!(nodes[0].kind(), Some("Card"));
    }

    #[test]
    fn sibling_key_validation_accepts_root_siblings_without_a_fragment() {
        let siblings = [
            View::element("Left", []).with_key("left"),
            View::object::<Panel>().with_key("right"),
        ];

        assert!(View::validate_sibling_keys(&siblings).is_ok());
    }

    #[test]
    fn sibling_key_validation_rejects_duplicate_root_component_keys() {
        let siblings = [
            View::object::<Panel>().with_key("duplicate"),
            View::object::<Panel>().with_key("duplicate"),
        ];

        let error = View::validate_sibling_keys(&siblings).unwrap_err();
        assert_eq!(
            error.message(),
            "duplicate sibling key 'duplicate' at positions 0 and 1"
        );
    }

    #[test]
    fn declared_key_validation_rejects_duplicates_across_fragments() {
        let view = View::fragment([
            View::element("Card", []).with_key("same"),
            View::fragment([View::object::<Panel>().with_key("same")]),
        ]);

        let error = view.validate_declared_keys().unwrap_err();
        assert_eq!(
            error.message(),
            "duplicate sibling key 'same' at positions 0 and 1"
        );
    }

    #[test]
    fn declared_key_validation_allows_reuse_in_separate_element_parents() {
        let view = View::element(
            "Root",
            [
                View::element("Left", [View::text("left")]),
                View::element("Right", [View::element("Card", []).with_key("item")]),
            ],
        );

        assert!(view.validate_declared_keys().is_ok());
    }

    #[test]
    fn host_projection_rejects_uninvoked_components() {
        let error = View::object::<Panel>().into_host_nodes().err().unwrap();
        assert_eq!(
            error.message(),
            "component invocation must be evaluated before host projection"
        );
    }
}
