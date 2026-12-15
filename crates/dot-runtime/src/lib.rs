//! Headless component instance identity, state slots, and lifecycle commits.
//!
//! This runtime consumes the pure tree and reconciliation contracts from
//! dot-core. It does not invoke component render functions or perform native
//! rendering; it owns the identity and state associated with component
//! boundaries already present in a rendered tree snapshot.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use dot_core::{
    ComponentDefinition, ComponentTypeId, MatchedNodeKind, Node, NodePath, ReconcileError,
    ReconcilePlan, reconcile,
};

/// Runtime-allocated identity for one mounted component occurrence.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ComponentInstanceId(u64);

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
    id: ComponentInstanceId,
    component_type: ComponentTypeId,
    path: NodePath,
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

/// A lifecycle notification produced by a successful tree commit.
///
/// Unmount notifications are ordered deepest-first. Mount and update
/// notifications follow new-tree preorder (parent before child).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LifecycleEvent {
    /// A new component instance entered the committed tree.
    Mounted {
        /// Runtime identity of the new instance.
        instance_id: ComponentInstanceId,
        /// Location in the newly committed tree.
        path: NodePath,
    },
    /// A retained component instance received a newly committed render snapshot.
    Updated {
        /// Runtime identity preserved from the previous snapshot.
        instance_id: ComponentInstanceId,
        /// Previous snapshot location.
        old_path: NodePath,
        /// New snapshot location.
        new_path: NodePath,
    },
    /// A component instance left the committed tree.
    Unmounted {
        /// Runtime identity of the removed instance.
        instance_id: ComponentInstanceId,
        /// Location in the previous snapshot.
        path: NodePath,
    },
}

/// The result of committing one rendered tree snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentCommit {
    plan: Option<ReconcilePlan>,
    events: Vec<LifecycleEvent>,
}

impl ComponentCommit {
    /// Returns the reconciliation plan, or None for the initial mount.
    #[must_use]
    pub fn plan(&self) -> Option<&ReconcilePlan> {
        self.plan.as_ref()
    }

    /// Returns lifecycle events in deterministic commit order.
    #[must_use]
    pub fn events(&self) -> &[LifecycleEvent] {
        &self.events
    }
}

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

/// A component implementation whose value is owned by the runtime.
///
/// Implement this alongside ComponentDefinition on a concrete component type.
/// Rendering receives shared access to the component value; update props
/// through ComponentRuntime::object_mut before rendering. Persistent mutable
/// state should use the supplied component context.
pub trait ObjectComponent: ComponentDefinition + Any {
    /// Produces this component's host-facing output.
    fn render(&self, context: &mut ComponentContext<'_>) -> Result<Node, ComponentRenderError>;

    #[doc(hidden)]
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Runtime access to state slots for the component currently being rendered.
///
/// Writes are staged for the duration of one render and become visible only
/// after that render succeeds.
pub struct ComponentContext<'a> {
    instance_id: ComponentInstanceId,
    current: &'a BTreeMap<(ComponentInstanceId, StateSlotId), Box<dyn Any>>,
    staged: BTreeMap<(ComponentInstanceId, StateSlotId), Box<dyn Any>>,
}

impl<'a> ComponentContext<'a> {
    fn new(
        instance_id: ComponentInstanceId,
        current: &'a BTreeMap<(ComponentInstanceId, StateSlotId), Box<dyn Any>>,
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

/// Owns component instance identities and state slots for committed snapshots.
///
/// This runtime is headless. It invokes registered function/object component
/// implementations and owns their state, but does not schedule effects or
/// render host nodes on a native platform.
#[derive(Default)]
pub struct ComponentRuntime {
    root: Option<Node>,
    instances: BTreeMap<ComponentInstanceId, ComponentInstance>,
    state: BTreeMap<(ComponentInstanceId, StateSlotId), Box<dyn Any>>,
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
    pub fn mount_object<C: ObjectComponent>(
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
    pub fn render_object(
        &mut self,
        instance_id: ComponentInstanceId,
    ) -> Result<Node, ComponentRenderError> {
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

#[cfg(test)]
mod tests {
    use super::{
        ComponentInstanceId, ComponentRuntime, LifecycleEvent, NodePath, StateError, StateSlotId,
    };
    use dot_core::{ComponentDefinition, Node, ReconcileOperation};
    use std::cell::Cell;
    use std::rc::Rc;

    struct Profile;
    impl ComponentDefinition for Profile {
        const NAME: &'static str = "Profile";
    }

    struct Settings;
    impl ComponentDefinition for Settings {
        const NAME: &'static str = "Settings";
    }

    struct DropProbe(Rc<Cell<usize>>);
    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    fn profile_tree() -> Node {
        Node::element(
            "Root",
            [Node::component::<Profile>([
                Node::element("Label", [Node::text("Profile")]),
                Node::element("Button", []),
            ])
            .with_key("profile")],
        )
    }

    #[test]
    fn initial_commit_mounts_components_in_parent_first_order() {
        let mut runtime = ComponentRuntime::new();
        let root = Node::component::<Profile>([Node::component::<Settings>([])]);
        let commit = runtime.commit(root).unwrap();

        assert_eq!(
            commit.events(),
            &[
                LifecycleEvent::Mounted {
                    instance_id: ComponentInstanceId(1),
                    path: NodePath::new(vec![]),
                },
                LifecycleEvent::Mounted {
                    instance_id: ComponentInstanceId(2),
                    path: NodePath::new(vec![0]),
                },
            ]
        );
    }

    #[test]
    fn keyed_move_preserves_instance_identity_and_state() {
        let mut runtime = ComponentRuntime::new();
        runtime
            .commit(Node::element(
                "Root",
                [
                    Node::component::<Profile>([Node::text("P")]).with_key("profile"),
                    Node::component::<Settings>([Node::text("S")]).with_key("settings"),
                ],
            ))
            .unwrap();

        let profile_id = runtime
            .instances()
            .find(|instance| {
                instance.component_type() == dot_core::ComponentTypeId::of::<Profile>()
            })
            .unwrap()
            .id();
        let slot = StateSlotId::new(0);
        runtime
            .set_state(profile_id, slot, String::from("kept"))
            .unwrap();

        let commit = runtime
            .commit(Node::element(
                "Root",
                [
                    Node::component::<Settings>([Node::text("S")]).with_key("settings"),
                    Node::component::<Profile>([Node::text("P")]).with_key("profile"),
                ],
            ))
            .unwrap();

        assert_eq!(
            runtime.state::<String>(profile_id, slot).unwrap(),
            Some(String::from("kept"))
        );
        assert_eq!(
            runtime.instance(profile_id).unwrap().path().as_slice(),
            &[1]
        );
        assert!(commit.events().iter().any(|event| matches!(
            event,
            LifecycleEvent::Updated { instance_id, old_path, new_path }
                if *instance_id == profile_id
                    && old_path.as_slice() == [0]
                    && new_path.as_slice() == [1]
        )));
    }

    #[test]
    fn component_type_replacement_unmounts_old_and_mounts_new_instance() {
        let mut runtime = ComponentRuntime::new();
        runtime
            .commit(Node::element(
                "Root",
                [Node::component::<Profile>([]).with_key("screen")],
            ))
            .unwrap();
        let old_id = runtime.instances().next().unwrap().id();

        let commit = runtime
            .commit(Node::element(
                "Root",
                [Node::component::<Settings>([]).with_key("screen")],
            ))
            .unwrap();
        let new_id = runtime.instances().next().unwrap().id();

        assert_ne!(old_id, new_id);
        assert!(commit.events().contains(&LifecycleEvent::Unmounted {
            instance_id: old_id,
            path: NodePath::new(vec![0]),
        }));
        assert!(commit.events().contains(&LifecycleEvent::Mounted {
            instance_id: new_id,
            path: NodePath::new(vec![0]),
        }));
        assert!(matches!(
            commit.plan().unwrap().operations(),
            [
                ReconcileOperation::Move { .. },
                ReconcileOperation::Replace { .. }
            ] | [ReconcileOperation::Replace { .. }]
        ));
    }

    #[test]
    fn reusing_a_key_under_another_parent_does_not_transfer_instance_state() {
        let mut runtime = ComponentRuntime::new();
        runtime
            .commit(Node::element(
                "Root",
                [
                    Node::element(
                        "Group",
                        [Node::component::<Profile>([Node::text("P")]).with_key("item")],
                    )
                    .with_key("left"),
                    Node::element("Group", []).with_key("right"),
                ],
            ))
            .unwrap();
        let old_id = runtime.instances().next().unwrap().id();
        let slot = StateSlotId::new(0);
        runtime
            .set_state(old_id, slot, String::from("left-state"))
            .unwrap();

        let commit = runtime
            .commit(Node::element(
                "Root",
                [
                    Node::element("Group", []).with_key("left"),
                    Node::element(
                        "Group",
                        [Node::component::<Profile>([Node::text("P")]).with_key("item")],
                    )
                    .with_key("right"),
                ],
            ))
            .unwrap();
        let new_id = runtime.instances().next().unwrap().id();

        assert_ne!(old_id, new_id);
        assert_eq!(runtime.state::<String>(new_id, slot).unwrap(), None);
        assert!(commit.events().contains(&LifecycleEvent::Unmounted {
            instance_id: old_id,
            path: NodePath::new(vec![0, 0]),
        }));
        assert!(commit.events().contains(&LifecycleEvent::Mounted {
            instance_id: new_id,
            path: NodePath::new(vec![1, 0]),
        }));
    }

    #[test]
    fn state_slots_initialize_once_and_reject_type_changes() {
        let mut runtime = ComponentRuntime::new();
        runtime.commit(Node::component::<Profile>([])).unwrap();
        let id = runtime.instances().next().unwrap().id();
        let slot = StateSlotId::new(3);
        let initialized = runtime
            .state_or_insert_with(id, slot, || String::from("first"))
            .unwrap();
        let retained = runtime
            .state_or_insert_with(id, slot, || String::from("second"))
            .unwrap();

        assert_eq!(initialized, "first");
        assert_eq!(retained, "first");
        assert_eq!(
            runtime.state::<u32>(id, slot),
            Err(StateError::TypeMismatch {
                instance_id: id,
                slot,
            })
        );
    }

    fn greeting(props: &String, context: &mut super::ComponentContext<'_>) -> Result<Node, String> {
        let count = context
            .state_or_insert_with(StateSlotId::new(0), || 0_u32)
            .map_err(|error| error.to_string())?;
        context.set_state(StateSlotId::new(0), count + 1);
        Ok(Node::text(format!("{props} {count}")))
    }

    fn failing_render(_: &(), context: &mut super::ComponentContext<'_>) -> Result<Node, String> {
        context.set_state(StateSlotId::new(1), 999_u32);
        Err(String::from("deliberate render failure"))
    }

    struct ObjectProfile {
        title: String,
    }

    impl ComponentDefinition for ObjectProfile {
        const NAME: &'static str = "ObjectProfile";
    }

    impl super::ObjectComponent for ObjectProfile {
        fn render(
            &self,
            context: &mut super::ComponentContext<'_>,
        ) -> Result<Node, super::ComponentRenderError> {
            let renders = context
                .state_or_insert_with(StateSlotId::new(0), || 0_u32)
                .map_err(|error| super::ComponentRenderError::new(error.to_string()))?;
            context.set_state(StateSlotId::new(0), renders + 1);
            Ok(Node::text(self.title.clone()))
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    #[test]
    fn function_component_receives_updated_props_and_persistent_context_state() {
        let mut runtime = ComponentRuntime::new();
        runtime
            .commit(Node::function_component(greeting, [Node::text("initial")]))
            .unwrap();
        let id = runtime.instances().next().unwrap().id();

        let first = runtime
            .render_function(id, greeting, &String::from("Hello"))
            .unwrap();
        let second = runtime
            .render_function(id, greeting, &String::from("Welcome"))
            .unwrap();

        assert_eq!(first.text_content(), "Hello 0");
        assert_eq!(second.text_content(), "Welcome 1");
        assert_eq!(
            runtime.state::<u32>(id, StateSlotId::new(0)).unwrap(),
            Some(2)
        );
    }

    #[test]
    fn failed_function_render_discards_staged_state_writes() {
        let mut runtime = ComponentRuntime::new();
        runtime
            .commit(Node::function_component(
                failing_render,
                [Node::text("old")],
            ))
            .unwrap();
        let id = runtime.instances().next().unwrap().id();
        runtime.set_state(id, StateSlotId::new(1), 5_u32).unwrap();

        let error = match runtime.render_function(id, failing_render, &()) {
            Ok(_) => panic!("expected the component render to fail"),
            Err(error) => error,
        };

        assert_eq!(error.message(), "deliberate render failure");
        assert_eq!(
            runtime.state::<u32>(id, StateSlotId::new(1)).unwrap(),
            Some(5)
        );
    }

    #[test]
    fn object_component_is_runtime_owned_and_receives_prop_updates() {
        let mut runtime = ComponentRuntime::new();
        runtime
            .commit(Node::component::<ObjectProfile>([]))
            .unwrap();
        let id = runtime.instances().next().unwrap().id();
        runtime
            .mount_object(
                id,
                ObjectProfile {
                    title: String::from("Before"),
                },
            )
            .unwrap();

        runtime.object_mut::<ObjectProfile>(id).unwrap().title = String::from("After");
        let output = runtime.render_object(id).unwrap();

        assert_eq!(output.text_content(), "After");
        assert_eq!(
            runtime.state::<u32>(id, StateSlotId::new(0)).unwrap(),
            Some(1)
        );
    }

    #[test]
    fn object_component_is_dropped_when_its_boundary_unmounts() {
        let mut runtime = ComponentRuntime::new();
        runtime
            .commit(Node::component::<ObjectProfile>([]))
            .unwrap();
        let id = runtime.instances().next().unwrap().id();
        runtime
            .mount_object(
                id,
                ObjectProfile {
                    title: String::from("Drop me"),
                },
            )
            .unwrap();

        runtime.commit(Node::text("removed")).unwrap();

        assert!(runtime.object_mut::<ObjectProfile>(id).is_none());
    }

    #[test]
    fn invalid_snapshot_rolls_back_tree_instances_and_state() {
        let mut runtime = ComponentRuntime::new();
        runtime.commit(profile_tree()).unwrap();
        let id = runtime.instances().next().unwrap().id();
        let slot = StateSlotId::new(2);
        runtime.set_state(id, slot, 41_u32).unwrap();

        let invalid = Node::element(
            "Root",
            [
                Node::component::<Profile>([]).with_key("duplicate"),
                Node::component::<Settings>([]).with_key("duplicate"),
            ],
        );
        assert!(runtime.commit(invalid).is_err());

        assert!(runtime.root().unwrap().text_content().contains("Profile"));
        assert_eq!(runtime.instances().count(), 1);
        assert_eq!(runtime.state::<u32>(id, slot).unwrap(), Some(41));
    }

    #[test]
    fn removing_component_drops_its_state_slot_once() {
        let drops = Rc::new(Cell::new(0));
        let mut runtime = ComponentRuntime::new();
        runtime.commit(Node::component::<Profile>([])).unwrap();
        let id = runtime.instances().next().unwrap().id();
        runtime
            .set_state(id, StateSlotId::new(0), DropProbe(Rc::clone(&drops)))
            .unwrap();

        let commit = runtime.commit(Node::element("Root", [])).unwrap();

        assert_eq!(drops.get(), 1);
        assert!(matches!(
            commit.events(),
            [LifecycleEvent::Unmounted { instance_id, .. }]
                if *instance_id == id
        ));
        assert_eq!(
            runtime.state::<u32>(id, StateSlotId::new(0)),
            Err(StateError::UnknownInstance(id))
        );
    }

    #[test]
    fn unmount_events_are_child_before_parent() {
        let mut runtime = ComponentRuntime::new();
        runtime
            .commit(Node::component::<Profile>([
                Node::component::<Settings>([]),
            ]))
            .unwrap();

        let commit = runtime.commit(Node::text("removed")).unwrap();
        let unmounted: Vec<_> = commit
            .events()
            .iter()
            .filter_map(|event| match event {
                LifecycleEvent::Unmounted { instance_id, .. } => Some(*instance_id),
                _ => None,
            })
            .collect();

        assert_eq!(unmounted, [ComponentInstanceId(2), ComponentInstanceId(1)]);
    }
}
