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

fn page(props: &String, context: &mut dot_runtime::ComponentContext<'_>) -> Result<Node, String> {
    let visits = context
        .state_or_insert_with(StateSlotId::new(4), || 0_u32)
        .map_err(|error| error.to_string())?;
    context.set_state(StateSlotId::new(4), visits + 1);
    Ok(Node::text(format!("{props}:{visits}")))
}

#[test]
fn function_component_render_contract_is_available_to_crate_consumers() {
    let mut runtime = ComponentRuntime::new();
    runtime
        .commit(Node::function_component(page, [Node::text("placeholder")]))
        .unwrap();
    let instance = runtime.instances().next().unwrap().id();

    let first = runtime
        .render_function(instance, page, &String::from("first"))
        .unwrap();
    let second = runtime
        .render_function(instance, page, &String::from("updated"))
        .unwrap();

    assert_eq!(first.text_content(), "first:0");
    assert_eq!(second.text_content(), "updated:1");
}

struct StatefulObject {
    label: String,
}

impl ComponentDefinition for StatefulObject {
    const NAME: &'static str = "StatefulObject";
}

impl dot_runtime::ObjectComponent for StatefulObject {
    fn render(
        &self,
        context: &mut dot_runtime::ComponentContext<'_>,
    ) -> Result<dot_runtime::View, dot_runtime::ComponentRenderError> {
        let count = context
            .state_or_insert_with(StateSlotId::new(2), || 0_u32)
            .map_err(|error| dot_runtime::ComponentRenderError::new(error.to_string()))?;
        context.set_state(StateSlotId::new(2), count + 1);
        Ok(dot_runtime::View::text(format!("{}:{count}", self.label)))
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[test]
fn object_component_mount_update_and_render_contract_is_public() {
    let mut runtime = ComponentRuntime::new();
    runtime
        .commit(Node::component::<StatefulObject>([]))
        .unwrap();
    let instance = runtime.instances().next().unwrap().id();
    runtime
        .mount_object(
            instance,
            StatefulObject {
                label: String::from("before"),
            },
        )
        .unwrap();
    runtime
        .object_mut::<StatefulObject>(instance)
        .unwrap()
        .label = String::from("after");

    let output = runtime.render_object(instance).unwrap();

    assert_eq!(output.text_content(), "after:0");
    assert_eq!(
        runtime.state::<u32>(instance, StateSlotId::new(2)).unwrap(),
        Some(1)
    );
}
