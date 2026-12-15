//! Headless testing helpers for DOT UI trees.

use dot_core::{Node, ReconcileError, ReconcilePlan, reconcile};

/// A mounted headless UI tree used by component tests.
pub struct TestApp {
    root: Node,
    render: Box<dyn FnMut() -> Node>,
}

impl TestApp {
    /// Mounts a prebuilt, static UI tree.
    #[must_use]
    pub fn mount(root: Node) -> Self {
        let snapshot = root.clone();
        Self {
            root,
            render: Box::new(move || snapshot.clone()),
        }
    }

    /// Mounts a UI builder that is called again after each successful interaction.
    #[must_use]
    pub fn mount_with(render: impl FnMut() -> Node + 'static) -> Self {
        let mut render = Box::new(render);
        let root = render();
        Self { root, render }
    }

    /// Returns the latest mounted UI tree.
    #[must_use]
    pub fn root(&self) -> &Node {
        &self.root
    }

    /// Rebuilds the mounted tree using its original render function.
    ///
    /// Call this after changing state outside an interaction when a test needs
    /// to observe the newly rendered result.
    pub fn refresh(&mut self) {
        self.root = (self.render)();
    }

    /// Rebuilds the tree and returns its reconciliation plan.
    ///
    /// If either snapshot contains duplicate sibling keys, the error is
    /// returned and the previously mounted tree remains unchanged.
    pub fn refresh_with_plan(&mut self) -> Result<ReconcilePlan, ReconcileError> {
        let next = (self.render)();
        let plan = reconcile(&self.root, &next)?;
        self.root = next;
        Ok(plan)
    }

    /// Dispatches a press to an element and refreshes the tree after success.
    ///
    /// Returns false when no matching element has a press handler.
    pub fn tap(&mut self, test_id: &str) -> bool {
        if !self.root.press_by_test_id(test_id) {
            return false;
        }

        self.refresh();
        true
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

    /// Asserts that no element with the given test identifier exists.
    pub fn assert_not_exists(&self, test_id: &str) {
        assert!(
            self.root.find_by_test_id(test_id).is_none(),
            "expected no element with test id {test_id:?} to exist"
        );
    }

    /// Asserts that the rendered tree has no duplicate sibling keys.
    pub fn assert_no_duplicate_keys(&self) {
        let duplicates = self.root.duplicate_keys();
        assert!(
            duplicates.is_empty(),
            "expected unique sibling keys throughout the tree, found {duplicates:?}"
        );
    }

    /// Asserts that an element has the expected node kind.
    pub fn assert_kind(&self, test_id: &str, expected_kind: &str) {
        let node = self
            .root
            .find_by_test_id(test_id)
            .unwrap_or_else(|| panic!("expected an element with test id {test_id:?} to exist"));
        assert_eq!(
            node.kind(),
            Some(expected_kind),
            "expected element {test_id:?} to have kind {expected_kind:?}"
        );
    }

    /// Asserts that an element has the expected number of direct children.
    pub fn assert_child_count(&self, test_id: &str, expected_count: usize) {
        let node = self
            .root
            .find_by_test_id(test_id)
            .unwrap_or_else(|| panic!("expected an element with test id {test_id:?} to exist"));
        assert_eq!(
            node.children().len(),
            expected_count,
            "expected element {test_id:?} to have {expected_count} direct children"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::TestApp;
    use dot_core::{Node, ReconcileOperation, Signal};
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn test_app_can_assert_text_and_elements() {
        let app = TestApp::mount(Node::element(
            "Column",
            [Node::element("Button", [Node::text("Continue")]).with_test_id("continue")],
        ));

        app.assert_text("Continue");
        app.assert_exists("continue");
        app.assert_not_exists("cancel");
        app.assert_kind("continue", "Button");
        app.assert_child_count("continue", 1);
    }

    #[test]
    fn test_app_can_assert_key_uniqueness() {
        let app = TestApp::mount(Node::element(
            "Column",
            [
                Node::element("Row", []).with_key("first"),
                Node::element("Row", []).with_key("second"),
            ],
        ));

        app.assert_no_duplicate_keys();
    }

    #[test]
    fn tap_updates_signal_and_remounts_component_tree() {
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
        assert!(!app.tap("unknown"));
    }

    #[test]
    fn refresh_with_plan_reports_text_changes() {
        let count = Signal::new(0);
        let render_count = count.clone();
        let mut app = TestApp::mount_with(move || {
            Node::element(
                "Column",
                [Node::text(format!("Count: {}", render_count.get()))],
            )
        });

        count.set(1);
        let plan = app.refresh_with_plan().unwrap();

        assert!(
            plan.operations()
                .iter()
                .any(|operation| matches!(operation, ReconcileOperation::UpdateText { .. }))
        );
        app.assert_text("Count: 1");
    }

    #[test]
    fn refresh_with_invalid_keys_keeps_the_previous_tree_mounted() {
        let invalid = Rc::new(Cell::new(false));
        let render_invalid = Rc::clone(&invalid);
        let mut app = TestApp::mount_with(move || {
            if render_invalid.get() {
                Node::element(
                    "Column",
                    [
                        Node::element("Row", []).with_key("duplicate"),
                        Node::element("Row", []).with_key("duplicate"),
                    ],
                )
            } else {
                Node::element("Column", [Node::text("valid snapshot")])
            }
        });

        invalid.set(true);
        assert!(app.refresh_with_plan().is_err());
        app.assert_text("valid snapshot");
    }

    #[test]
    fn refresh_rebuilds_after_external_state_changes() {
        let count = Signal::new(0);
        let render_count = count.clone();
        let mut app = TestApp::mount_with(move || {
            Node::element(
                "Column",
                [Node::text(format!("Count: {}", render_count.get()))],
            )
        });

        app.assert_text("Count: 0");
        count.set(7);
        app.refresh();
        app.assert_text("Count: 7");
    }

    #[test]
    fn tap_bubbles_to_parent_handler() {
        let parent_taps = Signal::new(0);
        let observed = parent_taps.clone();
        let mut app = TestApp::mount_with(move || {
            let parent_count = observed.clone();
            Node::element(
                "Column",
                [Node::element("Button", [Node::text("Tap")])
                    .with_test_id("child")
                    .on_press(|_| {})],
            )
            .on_press(move |_| parent_count.update(|count| *count += 1))
        });

        assert!(app.tap("child"));
        assert_eq!(parent_taps.get(), 1);
    }
}
