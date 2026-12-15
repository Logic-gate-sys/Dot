//! Public API integration tests for component instance retention.

use dot_core::{ComponentDefinition, Node};
use dot_runtime::{ComponentRuntime, LifecycleEvent, StateSlotId};

struct Profile;
impl ComponentDefinition for Profile {
    const NAME: &'static str = "Profile";
}

struct Settings;
impl ComponentDefinition for Settings {
    const NAME: &'static str = "Settings";
}

#[test]
fn keyed_component_move_preserves_public_instance_and_state_contract() {
    let mut runtime = ComponentRuntime::new();
    runtime
        .commit(Node::element(
            "Root",
            [
                Node::component::<Profile>([Node::text("Profile")]).with_key("profile"),
                Node::component::<Settings>([Node::text("Settings")]).with_key("settings"),
            ],
        ))
        .unwrap();

    let profile_id = runtime
        .instances()
        .find(|instance| instance.component_type() == dot_core::ComponentTypeId::of::<Profile>())
        .unwrap()
        .id();
    let slot = StateSlotId::new(0);
    runtime.set_state(profile_id, slot, 12_u32).unwrap();

    let commit = runtime
        .commit(Node::element(
            "Root",
            [
                Node::component::<Settings>([Node::text("Settings")]).with_key("settings"),
                Node::component::<Profile>([Node::text("Profile")]).with_key("profile"),
            ],
        ))
        .unwrap();

    assert_eq!(runtime.state::<u32>(profile_id, slot).unwrap(), Some(12));
    assert_eq!(
        runtime.instance(profile_id).unwrap().path().as_slice(),
        &[1]
    );
    assert!(commit.events().iter().any(|event| matches!(
        event,
        LifecycleEvent::Updated { instance_id, new_path, .. }
            if *instance_id == profile_id && new_path.as_slice() == [1]
    )));
}

#[test]
fn changed_component_definition_gets_a_new_instance() {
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
    assert!(commit.events().iter().any(|event| matches!(
        event,
        LifecycleEvent::Unmounted { instance_id, .. } if *instance_id == old_id
    )));
    assert!(commit.events().iter().any(|event| matches!(
        event,
        LifecycleEvent::Mounted { instance_id, .. } if *instance_id == new_id
    )));
}
