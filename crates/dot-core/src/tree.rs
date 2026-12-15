//! Declarative node descriptions and tree inspection utilities.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::{PressEvent, PressHandler, TestId};

/// A duplicate stable key found among the children of one element.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DuplicateKey {
    /// The duplicated key value.
    pub key: String,
    /// Index of the first child carrying this key.
    pub first_index: usize,
    /// Index of the later child carrying this key.
    pub duplicate_index: usize,
}

/// A platform-independent node in the headless UI tree.
#[derive(Clone)]
pub enum Node {
    /// A text node.
    Text(String),
    /// A UI element with identity, children, and optional press behavior.
    Element {
        /// Element type, such as Column, Text, or Button.
        kind: String,
        /// Optional stable key for preserving identity across tree rebuilds.
        key: Option<String>,
        /// Optional stable identifier for tests and automation.
        test_id: Option<TestId>,
        /// Child nodes in display order.
        children: Vec<Node>,
        /// Callback invoked during press-event bubbling.
        on_press: Option<PressHandler>,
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
            key: None,
            test_id: None,
            children: children.into_iter().collect(),
            on_press: None,
        }
    }

    /// Assigns a stable key to an element.
    ///
    /// Keys are intended to remain stable when a parent rebuilds its children.
    #[must_use]
    pub fn with_key(self, key: impl Into<String>) -> Self {
        match self {
            Self::Element {
                kind,
                test_id,
                children,
                on_press,
                ..
            } => Self::Element {
                kind,
                key: Some(key.into()),
                test_id,
                children,
                on_press,
            },
            text => text,
        }
    }

    /// Returns this element's stable key, if it has one.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        match self {
            Self::Text(_) => None,
            Self::Element { key, .. } => key.as_deref(),
        }
    }

    /// Returns the element type, or `None` for a text node.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        match self {
            Self::Text(_) => None,
            Self::Element { kind, .. } => Some(kind),
        }
    }

    /// Returns the test identifier attached to this element, if any.
    #[must_use]
    pub fn test_id(&self) -> Option<&str> {
        match self {
            Self::Text(_) => None,
            Self::Element { test_id, .. } => test_id.as_ref().map(TestId::as_str),
        }
    }

    /// Returns this element's children, or an empty slice for a text node.
    #[must_use]
    pub fn children(&self) -> &[Node] {
        match self {
            Self::Text(_) => &[],
            Self::Element { children, .. } => children,
        }
    }

    /// Finds duplicate keys among siblings throughout this subtree.
    ///
    /// Keys are scoped to one parent's direct children. Reusing a key in a
    /// different branch is valid; repeating it among siblings is ambiguous
    /// and is reported in child traversal order.
    #[must_use]
    pub fn duplicate_keys(&self) -> Vec<DuplicateKey> {
        fn visit(node: &Node, duplicates: &mut Vec<DuplicateKey>) {
            let children = node.children();
            let mut first_indices = BTreeMap::<&str, usize>::new();

            for (index, child) in children.iter().enumerate() {
                if let Some(key) = child.key() {
                    if let Some(first_index) = first_indices.get(key) {
                        duplicates.push(DuplicateKey {
                            key: key.to_owned(),
                            first_index: *first_index,
                            duplicate_index: index,
                        });
                    } else {
                        first_indices.insert(key, index);
                    }
                }
                visit(child, duplicates);
            }
        }

        let mut duplicates = Vec::new();
        visit(self, &mut duplicates);
        duplicates
    }

    /// Attaches a test identifier to an element.
    #[must_use]
    pub fn with_test_id(self, id: impl Into<String>) -> Self {
        match self {
            Self::Element {
                kind,
                key,
                children,
                on_press,
                ..
            } => Self::Element {
                kind,
                key,
                test_id: Some(TestId::new(id)),
                children,
                on_press,
            },
            text => text,
        }
    }

    /// Registers a callback invoked during press-event bubbling.
    #[must_use]
    pub fn on_press(self, handler: impl Fn(&mut PressEvent) + 'static) -> Self {
        match self {
            Self::Element {
                kind,
                key,
                test_id,
                children,
                ..
            } => Self::Element {
                kind,
                key,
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
            Self::Element { children, .. } => children.iter().map(Self::text_content).collect(),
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

    /// Dispatches a press event and bubbles it from the target to its ancestors.
    ///
    /// Returns true when an element with the requested test ID was found and
    /// had a press handler. Ancestor handlers run unless propagation is stopped.
    pub fn press_by_test_id(&self, id: &str) -> bool {
        let mut handlers = Vec::new();
        if !self.collect_press_path(id, &mut handlers) || handlers.is_empty() {
            return false;
        }

        let mut event = PressEvent {
            target: TestId::new(id),
            propagation_stopped: false,
        };

        for handler in handlers {
            handler(&mut event);
            if event.is_propagation_stopped() {
                break;
            }
        }
        true
    }

    fn collect_press_path(&self, id: &str, handlers: &mut Vec<PressHandler>) -> bool {
        match self {
            Self::Text(_) => false,
            Self::Element {
                test_id,
                children,
                on_press,
                ..
            } => {
                let is_target = test_id
                    .as_ref()
                    .is_some_and(|candidate| candidate.as_str() == id);

                if is_target {
                    if let Some(handler) = on_press {
                        handlers.push(Rc::clone(handler));
                    }
                    return true;
                }

                for child in children {
                    if child.collect_press_path(id, handlers) {
                        if let Some(handler) = on_press {
                            handlers.push(Rc::clone(handler));
                        }
                        return true;
                    }
                }
                false
            }
        }
    }
}
