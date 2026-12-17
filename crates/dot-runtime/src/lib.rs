//! Headless component execution and lifecycle runtime for DOT.
//!
//! The runtime depends on dot-core and owns component instance identity,
//! persistent state slots, function/object component invocation, and commits.

mod boundary;
mod component;
mod context;
mod error;
mod identity;
mod lifecycle;
mod occurrence;
mod runtime;
mod view;

pub use component::ObjectComponent;
pub use context::ComponentContext;
pub(crate) use context::StateStore;
pub use error::{ComponentRenderError, ObjectMountError, StateError};
pub use identity::{ComponentInstance, ComponentInstanceId, StateSlotId};
pub use lifecycle::{ComponentCommit, LifecycleEvent};
pub use occurrence::{ComponentSiblingMatch, match_component_siblings};
pub use runtime::ComponentRuntime;
pub use view::{FunctionInvocation, ObjectInvocation, View};

#[cfg(test)]
mod tests {
    use super::{ComponentInstanceId, ComponentRuntime, LifecycleEvent, StateError, StateSlotId};
    use dot_core::{ComponentDefinition, Node, NodePath, ReconcileOperation};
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
        ) -> Result<super::View, super::ComponentRenderError> {
            let renders = context
                .state_or_insert_with(StateSlotId::new(0), || 0_u32)
                .map_err(|error| super::ComponentRenderError::new(error.to_string()))?;
            context.set_state(StateSlotId::new(0), renders + 1);
            Ok(super::View::text(self.title.clone()))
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
