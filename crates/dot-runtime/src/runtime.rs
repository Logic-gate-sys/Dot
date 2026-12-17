//! Component instance store and headless execution engine.

use super::{
    ComponentCommit, ComponentContext, ComponentInstance, ComponentInstanceId,
    ComponentRenderError, LifecycleEvent, ObjectComponent, ObjectMountError, StateError,
    StateSlotId, StateStore, View,
};
use dot_core::{
    ComponentDefinition, ComponentTypeId, MatchedNodeKind, Node, NodePath, ReconcileError,
    reconcile,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Owns component instance identities and state slots for committed snapshots.
///
/// This runtime is headless. It invokes registered function/object component
/// implementations and owns their state, but does not schedule effects or
/// render host nodes on a native platform.
#[derive(Default)]
pub struct ComponentRuntime {
    root: Option<Node>,
    instances: BTreeMap<ComponentInstanceId, ComponentInstance>,
    state: StateStore,
    next_instance_id: u64,
    objects: BTreeMap<ComponentInstanceId, Box<dyn ObjectComponent>>,
}

impl ComponentRuntime {
    /// Creates an empty component runtime.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently committed tree, if the runtime has been mounted.
    #[must_use]
    pub fn root(&self) -> Option<&Node> {
        self.root.as_ref()
    }

    /// Returns all mounted component instances in allocation order.
    pub fn instances(&self) -> impl Iterator<Item = &ComponentInstance> {
        self.instances.values()
    }

    /// Looks up a mounted component instance by its runtime identity.
    #[must_use]
    pub fn instance(&self, id: ComponentInstanceId) -> Option<&ComponentInstance> {
        self.instances.get(&id)
    }

    /// Looks up a mounted component by its path in the current committed tree.
    ///
    /// Paths are snapshot-relative and may change after a keyed sibling move.
    /// Use the returned instance ID, rather than retaining a path, when tracking
    /// a component across commits.
    #[must_use]
    pub fn instance_at_path(&self, path: &NodePath) -> Option<&ComponentInstance> {
        self.instances
            .values()
            .find(|instance| instance.path == *path)
    }

    /// Commits a new rendered tree and updates component identity/state ownership.
    ///
    /// Retained component definitions preserve their instance IDs and state,
    /// including across keyed sibling moves. A changed definition type,
    /// removal, or reparenting creates a new instance boundary. Reconciliation
    /// errors leave the committed tree, instance store, and state slots intact.
    ///
    /// Unmount events are emitted deepest-first before new-tree preorder mount
    /// and update events. State slots for unmounted instances are dropped once.
    pub fn commit(&mut self, next: Node) -> Result<ComponentCommit, ReconcileError> {
        let (plan, retained_by_new_path, retained_ids) = if let Some(previous) = &self.root {
            let plan = reconcile(previous, &next)?;
            let old_by_path: BTreeMap<Vec<usize>, ComponentInstanceId> = self
                .instances
                .values()
                .map(|instance| (instance.path.as_slice().to_vec(), instance.id))
                .collect();
            let mut retained_by_new_path = BTreeMap::new();
            let mut retained_ids = BTreeSet::new();

            for matched in plan.matches() {
                if matched.kind() != MatchedNodeKind::Component {
                    continue;
                }
                if let Some(instance_id) = old_by_path.get(matched.old_path().as_slice()) {
                    retained_by_new_path
                        .insert(matched.new_path().as_slice().to_vec(), *instance_id);
                    retained_ids.insert(*instance_id);
                }
            }

            (Some(plan), retained_by_new_path, retained_ids)
        } else {
            // Reuse core validation for the initial snapshot as well.
            reconcile(&Node::text(""), &next)?;
            (None, BTreeMap::new(), BTreeSet::new())
        };

        let mut events = Vec::new();
        let mut removed: Vec<&ComponentInstance> = self
            .instances
            .values()
            .filter(|instance| !retained_ids.contains(&instance.id))
            .collect();
        removed.sort_by(|left, right| {
            right
                .path
                .as_slice()
                .len()
                .cmp(&left.path.as_slice().len())
                .then_with(|| right.path.as_slice().cmp(left.path.as_slice()))
        });

        for instance in removed {
            events.push(LifecycleEvent::Unmounted {
                instance_id: instance.id,
                path: instance.path.clone(),
            });
        }

        let mut descriptors = Vec::new();
        collect_components(&next, &mut Vec::new(), &mut descriptors);
        let mut next_instances = BTreeMap::new();

        for (path, component_type) in descriptors {
            if let Some(instance_id) = retained_by_new_path.get(&path).copied() {
                let old_instance = self
                    .instances
                    .get(&instance_id)
                    .expect("retained matches must refer to a mounted instance");
                events.push(LifecycleEvent::Updated {
                    instance_id,
                    old_path: old_instance.path.clone(),
                    new_path: NodePath::new(path.clone()),
                });
                next_instances.insert(
                    instance_id,
                    ComponentInstance {
                        id: instance_id,
                        component_type,
                        path: NodePath::new(path),
                    },
                );
            } else {
                let instance_id = self.allocate_instance_id();
                events.push(LifecycleEvent::Mounted {
                    instance_id,
                    path: NodePath::new(path.clone()),
                });
                next_instances.insert(
                    instance_id,
                    ComponentInstance {
                        id: instance_id,
                        component_type,
                        path: NodePath::new(path),
                    },
                );
            }
        }

        self.state
            .retain(|(instance_id, _), _| next_instances.contains_key(instance_id));
        self.objects
            .retain(|instance_id, _| next_instances.contains_key(instance_id));
        self.instances = next_instances;
        self.root = Some(next);

        Ok(ComponentCommit { plan, events })
    }

    /// Mounts a user-defined object component into an existing component boundary.
    ///
    /// The component type must match the type used to create the corresponding
    /// Node::component::<T> boundary. Object values are owned by the runtime
    /// and are dropped automatically when that boundary is removed or replaced.
    pub fn mount_object<C: ObjectComponent + ComponentDefinition>(
        &mut self,
        instance_id: ComponentInstanceId,
        component: C,
    ) -> Result<(), ObjectMountError> {
        let Some(instance) = self.instances.get(&instance_id) else {
            return Err(ObjectMountError::UnknownInstance(instance_id));
        };
        if instance.component_type != ComponentTypeId::of::<C>() {
            return Err(ObjectMountError::TypeMismatch(instance_id));
        }
        if self.objects.contains_key(&instance_id) {
            return Err(ObjectMountError::AlreadyMounted(instance_id));
        }
        self.objects.insert(instance_id, Box::new(component));
        Ok(())
    }

    /// Provides mutable access to a mounted object component for prop updates.
    pub fn object_mut<C: ObjectComponent>(
        &mut self,
        instance_id: ComponentInstanceId,
    ) -> Option<&mut C> {
        self.objects
            .get_mut(&instance_id)
            .and_then(|component| component.as_any_mut().downcast_mut::<C>())
    }

    /// Invokes a mounted object component and commits its state-slot writes on success.
    /// Invokes a mounted object component and returns its declarative view.
    ///
    /// State writes are committed only after the component returns successfully.
    /// The returned view may contain nested component invocations; evaluating
    /// those invocations is the responsibility of the recursive view evaluator.
    pub fn render_object_view(
        &mut self,
        instance_id: ComponentInstanceId,
    ) -> Result<View, ComponentRenderError> {
        let Some(component) = self.objects.get(&instance_id) else {
            return Err(ComponentRenderError::new(
                "no object component is mounted for this instance",
            ));
        };
        let mut context = ComponentContext::new(instance_id, &self.state);
        let rendered = component.render(&mut context)?;
        let staged = std::mem::take(&mut context.staged);
        drop(context);
        self.state.extend(staged);
        Ok(rendered)
    }

    /// Invokes an object component and projects a single host node for the
    /// legacy node-oriented API. Use render_object_view when output may be a
    /// fragment, multiple nodes, or nested component invocations.
    pub fn render_object(
        &mut self,
        instance_id: ComponentInstanceId,
    ) -> Result<Node, ComponentRenderError> {
        let nodes = self.render_object_view(instance_id)?.into_host_nodes()?;
        if nodes.len() != 1 {
            return Err(ComponentRenderError::new(
                "render_object requires exactly one host node; use render_object_view for zero or multiple nodes",
            ));
        }
        Ok(nodes.into_iter().next().expect("length checked above"))
    }

    /// Invokes a function component with the current props and a runtime state context.
    ///
    /// The function item's concrete Rust type must match the definition identity
    /// used in Node::function_component. Props are supplied on every invocation,
    /// so updated props are observed without replacing the component instance.
    /// State writes made through the context are committed only when rendering
    /// succeeds; writes from a failed render are discarded.
    pub fn render_function<P, F, E>(
        &mut self,
        instance_id: ComponentInstanceId,
        render: F,
        props: &P,
    ) -> Result<Node, ComponentRenderError>
    where
        P: 'static,
        F: Fn(&P, &mut ComponentContext<'_>) -> Result<Node, E> + 'static,
        E: fmt::Display,
    {
        let Some(instance) = self.instances.get(&instance_id) else {
            return Err(ComponentRenderError::new(
                "cannot render a function component that is not mounted",
            ));
        };
        if instance.component_type != ComponentTypeId::of::<F>() {
            return Err(ComponentRenderError::new(
                "function item type does not match the mounted component definition",
            ));
        }
        let mut context = ComponentContext::new(instance_id, &self.state);
        let rendered = render(props, &mut context)
            .map_err(|error| ComponentRenderError::new(error.to_string()))?;
        let staged = std::mem::take(&mut context.staged);
        drop(context);
        self.state.extend(staged);
        Ok(rendered)
    }

    /// Invokes a declarative function view for an existing component instance.
    ///
    /// The invocation's stored props and renderer are type-checked against the
    /// mounted instance definition. State writes are committed only after the
    /// renderer succeeds. The returned view may contain further component
    /// declarations; recursive evaluation is a separate runtime operation.
    pub fn render_function_view(
        &mut self,
        instance_id: ComponentInstanceId,
        invocation: &View,
    ) -> Result<View, ComponentRenderError> {
        let Some(instance) = self.instances.get(&instance_id) else {
            return Err(ComponentRenderError::new(
                "cannot render a function component that is not mounted",
            ));
        };
        if invocation.component_type_id() != Some(instance.component_type) {
            return Err(ComponentRenderError::new(
                "function view definition does not match the mounted component instance",
            ));
        }

        let mut context = ComponentContext::new(instance_id, &self.state);
        let rendered = invocation.invoke_function(&mut context)?;
        let staged = std::mem::take(&mut context.staged);
        drop(context);
        self.state.extend(staged);
        Ok(rendered)
    }

    /// Reads a cloned value from a component's state slot.
    pub fn state<T: Clone + 'static>(
        &self,
        instance_id: ComponentInstanceId,
        slot: StateSlotId,
    ) -> Result<Option<T>, StateError> {
        if !self.instances.contains_key(&instance_id) {
            return Err(StateError::UnknownInstance(instance_id));
        }

        self.state
            .get(&(instance_id, slot))
            .map(|value| {
                value
                    .downcast_ref::<T>()
                    .cloned()
                    .ok_or(StateError::TypeMismatch { instance_id, slot })
            })
            .transpose()
    }

    /// Stores a value in a component's state slot, replacing any previous value.
    pub fn set_state<T: 'static>(
        &mut self,
        instance_id: ComponentInstanceId,
        slot: StateSlotId,
        value: T,
    ) -> Result<(), StateError> {
        if !self.instances.contains_key(&instance_id) {
            return Err(StateError::UnknownInstance(instance_id));
        }
        self.state.insert((instance_id, slot), Box::new(value));
        Ok(())
    }

    /// Returns a cloned slot value or initializes the slot exactly once.
    pub fn state_or_insert_with<T: Clone + 'static>(
        &mut self,
        instance_id: ComponentInstanceId,
        slot: StateSlotId,
        initialize: impl FnOnce() -> T,
    ) -> Result<T, StateError> {
        if !self.instances.contains_key(&instance_id) {
            return Err(StateError::UnknownInstance(instance_id));
        }

        if let Some(value) = self.state.get(&(instance_id, slot)) {
            return value
                .downcast_ref::<T>()
                .cloned()
                .ok_or(StateError::TypeMismatch { instance_id, slot });
        }

        let value = initialize();
        self.state
            .insert((instance_id, slot), Box::new(value.clone()));
        Ok(value)
    }

    fn allocate_instance_id(&mut self) -> ComponentInstanceId {
        self.next_instance_id = self
            .next_instance_id
            .checked_add(1)
            .expect("component instance ID space exhausted");
        ComponentInstanceId(self.next_instance_id)
    }
}

fn collect_components(
    node: &Node,
    path: &mut Vec<usize>,
    output: &mut Vec<(Vec<usize>, ComponentTypeId)>,
) {
    if let Some(component_type) = node.component_type_id() {
        output.push((path.clone(), component_type));
    }

    for (index, child) in node.children().iter().enumerate() {
        path.push(index);
        collect_components(child, path, output);
        path.pop();
    }
}
