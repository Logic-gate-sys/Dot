//! Platform-independent primitives for the DOT UI framework.
//!
//! This crate deliberately has no platform or rendering dependencies. The
//! initial API is a small headless prototype and is expected to evolve.

use std::cell::RefCell;
use std::rc::Rc;

/// A cloneable, single-threaded reactive value.
///
/// Clones point to the same underlying value. This first implementation is
/// intentionally main-thread oriented; scheduling semantics are not defined yet.
#[derive(Clone)]
pub struct Signal<T> {
    value: Rc<RefCell<T>>,
}

impl<T> Signal<T> {
    /// Creates a signal containing `value`.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self {
            value: Rc::new(RefCell::new(value)),
        }
    }

    /// Updates the value in place.
    pub fn update(&self, update: impl FnOnce(&mut T)) {
        update(&mut self.value.borrow_mut());
    }

    /// Replaces the current value.
    pub fn set(&self, value: T) {
        *self.value.borrow_mut() = value;
    }
}

impl<T: Clone> Signal<T> {
    /// Clones and returns the current value.
    #[must_use]
    pub fn get(&self) -> T {
        self.value.borrow().clone()
    }
}

/// A stable identifier useful for tests, accessibility, and automation.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct TestId(String);

impl TestId {
    /// Creates a test identifier.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the identifier text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A platform-independent node in the headless UI tree.
#[derive(Clone)]
pub enum Node {
    /// A text node.
    Text(String),
    /// A UI element with optional test ID, children, and press behavior.
    Element {
        /// Element type, such as Column, Text, or Button.
        kind: String,
        /// Optional stable identifier for tests and automation.
        test_id: Option<TestId>,
        /// Child nodes in display order.
        children: Vec<Node>,
        /// Callback invoked when a press is dispatched to this element.
        on_press: Option<Rc<dyn Fn()>>,
    },
}

impl Node {
    /// Creates a text node.
    #[must_use]
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(value.into())
    }

    /// Creates an element node.
    #[must_use]
    pub fn element(kind: impl Into<String>, children: impl IntoIterator<Item = Node>) -> Self {
        Self::Element {
            kind: kind.into(),
            test_id: None,
            children: children.into_iter().collect(),
            on_press: None,
        }
    }

    /// Attaches a test identifier to an element.
    #[must_use]
    pub fn with_test_id(self, id: impl Into<String>) -> Self {
        match self {
            Self::Element {
                kind,
                children,
                on_press,
                ..
            } => Self::Element {
                kind,
                test_id: Some(TestId::new(id)),
                children,
                on_press,
            },
            text => text,
        }
    }

    /// Registers a callback invoked when this element receives a press event.
    #[must_use]
    pub fn on_press(self, handler: impl Fn() + 'static) -> Self {
        match self {
            Self::Element {
                kind,
                test_id,
                children,
                ..
            } => Self::Element {
                kind,
                test_id,
                children,
                on_press: Some(Rc::new(handler)),
            },
            text => text,
        }
    }

    /// Returns the concatenated text content of this node and its descendants.
    #[must_use]
    pub fn text_content(&self) -> String {
        match self {
            Self::Text(value) => value.clone(),
            Self::Element { children, .. } => {
                children.iter().map(Self::text_content).collect()
            }
        }
    }

    /// Finds the first element with the given test identifier.
    #[must_use]
    pub fn find_by_test_id(&self, id: &str) -> Option<&Self> {
        match self {
            Self::Text(_) => None,
            Self::Element {
                test_id, children, ..
            } => {
                if test_id
                    .as_ref()
                    .is_some_and(|candidate| candidate.as_str() == id)
                {
                    return Some(self);
                }
                children.iter().find_map(|child| child.find_by_test_id(id))
            }
        }
    }

    /// Dispatches a press event to the first matching element with a handler.
    ///
    /// Returns true when a handler was found and invoked.
    pub fn press_by_test_id(&self, id: &str) -> bool {
        match self {
            Self::Text(_) => false,
            Self::Element {
                test_id,
                children,
                on_press,
                ..
            } => {
                let handler = test_id
                    .as_ref()
                    .filter(|candidate| candidate.as_str() == id)
                    .and_then(|_| on_press.as_ref())
                    .map(Rc::clone);

                if let Some(handler) = handler {
                    handler();
                    return true;
                }

                children.iter().any(|child| child.press_by_test_id(id))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Node, Signal};
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn cloned_signals_share_state() {
        let count = Signal::new(0);
        let shared = count.clone();

        shared.update(|value| *value += 1);

        assert_eq!(count.get(), 1);
    }

    #[test]
    fn node_collects_descendant_text() {
        let tree = Node::element(
            "Column",
            [
                Node::text("Hello "),
                Node::element("Text", [Node::text("DOT")]),
            ],
        );

        assert_eq!(tree.text_content(), "Hello DOT");
    }

    #[test]
    fn node_can_be_found_by_test_id() {
        let tree = Node::element(
            "Column",
            [Node::element("Button", [Node::text("Tap")]).with_test_id("submit")],
        );

        assert!(tree.find_by_test_id("submit").is_some());
        assert!(tree.find_by_test_id("missing").is_none());
    }

    #[test]
    fn press_dispatch_invokes_matching_handler() {
        let calls = Rc::new(Cell::new(0));
        let observed = Rc::clone(&calls);
        let tree = Node::element(
            "Column",
            [Node::element("Button", [])
                .with_test_id("save")
                .on_press(move || observed.set(observed.get() + 1))],
        );

        assert!(tree.press_by_test_id("save"));
        assert_eq!(calls.get(), 1);
        assert!(!tree.press_by_test_id("missing"));
    }
}
