//! Integration tests for preserving component boundaries around rendered output.

use dot_core::{ComponentDefinition, Node};
use dot_runtime::{ComponentContext, ComponentRuntime, ObjectComponent, View};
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
    ) -> Result<View, dot_runtime::ComponentRenderError> {
        Ok(View::element(
            "Card",
            [View::text(self.title.clone()), View::text("!")],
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
fn parent_view(child: &Node, _context: &mut ComponentContext<'_>) -> Result<Node, String> {
    Ok(Node::element("Parent", [child.clone()]))
}

#[test]
fn nested_object_boundary_keeps_its_instance_when_parent_function_renders_again() {
    let initial_child = Node::component::<ObjectCard>([]);
    let initial_parent =
        Node::function_component(parent_view, [Node::element("Parent", [initial_child])]);
    let mut runtime = ComponentRuntime::new();
    runtime.commit(initial_parent).unwrap();

    let (parent_id, child_id) = {
        let mut instances = runtime.instances();
        (
            instances.next().unwrap().id(),
            instances.next().unwrap().id(),
        )
    };

    runtime
        .mount_object(
            child_id,
            ObjectCard {
                title: String::from("Nested"),
            },
        )
        .unwrap();
    let child_boundary = runtime
        .render_object_boundary::<ObjectCard>(child_id)
        .unwrap();
    let parent_boundary = runtime
        .render_function_boundary(parent_id, parent_view, &child_boundary)
        .unwrap();
    runtime.commit(parent_boundary).unwrap();

    assert_eq!(runtime.instances().count(), 2);
    assert!(runtime.instance(parent_id).is_some());
    assert!(runtime.instance(child_id).is_some());
    assert_eq!(runtime.root().unwrap().text_content(), "Nested!");
}
fn nested_label(props: &String, _context: &mut ComponentContext<'_>) -> Result<View, String> {
    Ok(View::text(format!("nested:{props}")))
}

struct DeclarativePanel;

impl ComponentDefinition for DeclarativePanel {
    const NAME: &'static str = "DeclarativePanel";
}

impl ObjectComponent for DeclarativePanel {
    fn render(
        &self,
        _context: &mut ComponentContext<'_>,
    ) -> Result<View, dot_runtime::ComponentRenderError> {
        Ok(View::fragment([
            View::text("before"),
            View::function(String::from("child"), nested_label),
        ]))
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[test]
fn object_render_view_preserves_fragments_and_nested_function_invocations() {
    let mut runtime = ComponentRuntime::new();
    runtime
        .commit(Node::component::<DeclarativePanel>([]))
        .unwrap();
    let instance_id = runtime.instances().next().unwrap().id();
    runtime.mount_object(instance_id, DeclarativePanel).unwrap();

    let view = runtime.render_object_view(instance_id).unwrap();
    let children = view.children();

    assert_eq!(children.len(), 2);
    assert_eq!(children[0].key(), None);
    assert!(children[1].component_type_id().is_some());
}

#[test]
fn declarative_function_view_invokes_typed_props_and_returns_a_view() {
    let mut runtime = ComponentRuntime::new();
    runtime
        .commit(Node::function_component(nested_label, []))
        .unwrap();
    let instance_id = runtime.instances().next().unwrap().id();
    let invocation = View::function(String::from("DOT"), nested_label);

    let output = runtime
        .render_function_view(instance_id, &invocation)
        .unwrap();
    let nodes = output.into_host_nodes().unwrap();

    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].text_content(), "nested:DOT");
}

#[test]
fn instance_path_lookup_tracks_keyed_component_moves() {
    let mut runtime = ComponentRuntime::new();
    let first = Node::component::<ObjectCard>([]).with_key("first");
    let second = Node::component::<ObjectCard>([]).with_key("second");
    runtime
        .commit(Node::element("Root", [first.clone(), second.clone()]))
        .unwrap();

    let (first_id, second_id) = {
        let mut instances = runtime.instances();
        (
            instances.next().unwrap().id(),
            instances.next().unwrap().id(),
        )
    };
    assert_eq!(
        runtime
            .instance_at_path(&dot_core::NodePath::new(vec![0]))
            .unwrap()
            .id(),
        first_id
    );
    assert_eq!(
        runtime
            .instance_at_path(&dot_core::NodePath::new(vec![1]))
            .unwrap()
            .id(),
        second_id
    );

    runtime
        .commit(Node::element("Root", [second, first]))
        .unwrap();

    assert_eq!(
        runtime
            .instance_at_path(&dot_core::NodePath::new(vec![0]))
            .unwrap()
            .id(),
        second_id
    );
    assert_eq!(
        runtime
            .instance_at_path(&dot_core::NodePath::new(vec![1]))
            .unwrap()
            .id(),
        first_id
    );
    assert_eq!(runtime.instance(first_id).unwrap().path().as_slice(), &[1]);
    assert_eq!(runtime.instance(second_id).unwrap().path().as_slice(), &[0]);
}
