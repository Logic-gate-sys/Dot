//! Demonstrates component instance state surviving a keyed sibling move.

use dot_core::{ComponentDefinition, Node};
use dot_runtime::{ComponentRuntime, StateSlotId};

struct Profile;
impl ComponentDefinition for Profile {
    const NAME: &'static str = "Profile";
}

struct Settings;
impl ComponentDefinition for Settings {
    const NAME: &'static str = "Settings";
}

fn main() {
    let mut runtime = ComponentRuntime::new();

    runtime
        .commit(Node::element(
            "Root",
            [
                Node::component::<Profile>([Node::text("Profile")]).with_key("profile"),
                Node::component::<Settings>([Node::text("Settings")]).with_key("settings"),
            ],
        ))
        .expect("initial tree should be valid");

    let profile_id = runtime
        .instances()
        .find(|instance| instance.component_type() == dot_core::ComponentTypeId::of::<Profile>())
        .expect("profile component should be mounted")
        .id();

    let visit_count = StateSlotId::new(0);
    runtime
        .set_state(profile_id, visit_count, 7_u32)
        .expect("mounted component should accept state");

    let commit = runtime
        .commit(Node::element(
            "Root",
            [
                Node::component::<Settings>([Node::text("Settings")]).with_key("settings"),
                Node::component::<Profile>([Node::text("Profile")]).with_key("profile"),
            ],
        ))
        .expect("reordered tree should be valid");

    let preserved = runtime
        .state::<u32>(profile_id, visit_count)
        .expect("profile instance should still be mounted")
        .expect("state slot should still exist");

    println!("Profile state after keyed move: {preserved}");
    println!("Lifecycle events: {:?}", commit.events());
}
