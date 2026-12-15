//! Runs a small counter through the headless DOT test harness.

use dot_core::{Node, Signal};
use dot_test::TestApp;

fn main() {
    let count = Signal::new(0);
    let app_count = count.clone();

    let mut app = TestApp::mount_with(move || {
        let button_count = app_count.clone();

        Node::element(
            "Column",
            [
                Node::text(format!("Count: {}", app_count.get())),
                Node::element("Button", [Node::text("Increment")])
                    .with_test_id("increment")
                    .on_press(move |_| button_count.update(|value| *value += 1)),
            ],
        )
    });

    app.assert_text("Count: 0");
    assert!(app.tap("increment"));
    app.assert_text("Count: 1");
    assert!(app.tap("increment"));
    app.assert_text("Count: 2");
}
