//! Headless testing helpers for DOT UI trees.

use dot_core::Node;

/// A mounted headless UI tree used by component tests.
///
/// This initial harness provides deterministic tree inspection. Interaction
/// dispatch will be added alongside the event model rather than simulated
/// before the runtime can support it.
pub struct TestApp {
    root: Node,
}

impl TestApp {
    /// Mounts a prebuilt UI tree.
    #[must_use]
    pub fn mount(root: Node) -> Self {
        Self { root }
    }

    /// Returns the mounted root node.
    #[must_use]
    pub fn root(&self) -> &Node {
        &self.root
    }

    /// Asserts that the rendered text contains expected text.
    pub fn assert_text(&self, expected: &str) {
        let actual = self.root.text_content();
        assert!(
            actual.contains(expected),
            "expected rendered text to contain {expected:?}, got {actual:?}"
        );
    }

    /// Asserts that an element with the given test identifier exists.
    pub fn assert_exists(&self, test_id: &str) {
        assert!(
            self.root.find_by_test_id(test_id).is_some(),
            "expected an element with test id {test_id:?} to exist"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::TestApp;
    use dot_core::Node;

    #[test]
    fn test_app_can_assert_text_and_elements() {
        let app = TestApp::mount(Node::element(
            "Column",
            [Node::element("Button", [Node::text("Continue")]).with_test_id("continue")],
        ));
        app.assert_text("Continue");
        app.assert_exists("continue");
    }
}
