//! Demonstrates function and object component execution through one runtime.

use dot_core::{ComponentDefinition, Node};
use dot_runtime::{ComponentContext, ComponentRenderError, ComponentRuntime, ObjectComponent, StateSlotId};

fn greeting(
    props: &String,
    context: &mut ComponentContext<'_>,
) -> Result<Node, String> {
    let renders = context
        .state_or_insert_with(StateSlotId::new(0), || 0_u32)
        .map_err(|error| error.to_string())?;
    context.set_state(StateSlotId::new(0), renders + 1);
    Ok(Node::text(format!("Hello, {props} (render {renders})")))
}

struct StatusPanel {
    status: String,
}

impl ComponentDefinition for StatusPanel {
    const NAME: &'static str = "StatusPanel";
}

impl ObjectComponent for StatusPanel {
    fn render(
        &self,
        context: &mut ComponentContext<'_>,
    ) -> Result<Node, ComponentRenderError> {
        let renders = context
            .state_or_insert_with(StateSlotId::new(0), || 0_u32)
            .map_err(|error| ComponentRenderError::new(error.to_string()))?;
        context.set_state(StateSlotId::new(0), renders + 1);
        Ok(Node::text(format!("Status: {} (render {renders})", self.status)))
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn main() {
    let mut runtime = ComponentRuntime::new();

    runtime
        .commit(Node::element(
            "Root",
            [
                Node::function_component(greeting, [Node::text("placeholder")])
                    .with_key("greeting"),
                Node::component::<StatusPanel>([Node::text("placeholder")])
                    .with_key("status"),
            ],
        ))
        .expect("initial component tree should be valid");

    let greeting_id = runtime
        .instances()
        .find(|instance| instance.path().as_slice() == [0])
        .expect("function component should be mounted")
        .id();
    let status_id = runtime
        .instances()
        .find(|instance| instance.path().as_slice() == [1])
        .expect("object component should be mounted")
        .id();

    runtime
        .mount_object(
            status_id,
            StatusPanel {
                status: String::from("starting"),
            },
        )
        .expect("object component definition should match its boundary");

    let greeting_output = runtime
        .render_function(greeting_id, greeting, &String::from("DOT"))
        .expect("function component should render");
    let status_output = runtime
        .render_object(status_id)
        .expect("object component should render");

    runtime.object_mut::<StatusPanel>(status_id).unwrap().status =
        String::from("ready");

    let updated_status = runtime
        .render_object(status_id)
        .expect("updated object component should render");

    runtime
        .commit(Node::element(
            "Root",
            [
                Node::function_component(greeting, [greeting_output]).with_key("greeting"),
                Node::component::<StatusPanel>([updated_status]).with_key("status"),
            ],
        ))
        .expect("rendered component output should commit");

    let text = runtime.root().unwrap().text_content();
    println!("{text}");

    // The first object output is deliberately rendered above to show that
    // object props can change between renders while its runtime identity stays.
    let _ = status_output;
}
