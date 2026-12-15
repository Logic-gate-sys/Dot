//! Integration tests for preserving component boundaries around rendered output.

use dot_core::{ComponentDefinition, Node};
use dot_runtime::{ComponentContext, ComponentRuntime, ObjectComponent};
use std::any::Any;

struct CardProps(String);

fn function_card(props: &CardProps, _context: &mut ComponentContext<'_>) -> Result<Node, String> {
    Ok(Node::element(
        "Card",
        [Node::text(props.0.clone()), Node::text("!")],
    ))
}

struct ObjectCard {
    title: String,
}

impl ComponentDefinition for ObjectCard {
    const NAME: &'static str = "ObjectCard";
}

impl ObjectComponent for ObjectCard {
    fn render(
        &self,
        _context: &mut ComponentContext<'_>,
    ) -> Result<Node, dot_runtime::ComponentRenderError> {
        Ok(Node::element(
            "Card",
            [Node::text(self.title.clone()), Node::text("!")],
        ))
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[test]
fn function_boundary_preserves_component_identity_around_host_output() {
    let mut runtime = ComponentRuntime::new();
    runtime
        .commit(Node::function_component(function_card, []))
        .unwrap();
    let instance_id = runtime.instances().next().unwrap().id();

    let boundary = runtime
        .render_function_boundary(
            instance_id,
            function_card,
            &CardProps(String::from("Hello")),
        )
        .unwrap();

    assert_eq!(boundary.text_content(), "Hello!");
    assert_eq!(boundary.children().len(), 1);
    runtime.commit(boundary).unwrap();

    assert_eq!(runtime.instances().count(), 1);
    assert_eq!(runtime.instances().next().unwrap().id(), instance_id);
}

#[test]
fn object_boundary_preserves_instance_around_host_output() {
    let mut runtime = ComponentRuntime::new();
    runtime.commit(Node::component::<ObjectCard>([])).unwrap();
    let instance_id = runtime.instances().next().unwrap().id();
    runtime
        .mount_object(
            instance_id,
            ObjectCard {
                title: String::from("Before"),
            },
        )
        .unwrap();

    runtime.object_mut::<ObjectCard>(instance_id).unwrap().title = String::from("After");
    let boundary = runtime
        .render_object_boundary::<ObjectCard>(instance_id)
        .unwrap();

    assert_eq!(boundary.text_content(), "After!");
    assert_eq!(boundary.children().len(), 1);
    runtime.commit(boundary).unwrap();

    assert_eq!(runtime.instances().count(), 1);
    assert_eq!(runtime.instances().next().unwrap().id(), instance_id);
}
