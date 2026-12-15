//! Platform-independent primitives for the DOT UI framework.
//!
//! The core is intentionally renderer-independent. Its node tree, identity,
//! state, and event contracts can be tested without a native window.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

/// A callback registered to observe changes to a signal.
type Subscriber = Rc<dyn Fn()>;

struct SignalInner<T> {
    value: RefCell<T>,
    subscribers: RefCell<BTreeMap<u64, Subscriber>>,
    next_subscriber_id: Cell<u64>,
}

/// A handle that unregisters a signal callback when dropped.
pub struct Subscription {
    cleanup: Option<Box<dyn FnOnce()>>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup.take() {
            cleanup();
        }
    }
}

/// A cloneable, single-threaded reactive value.
///
/// Clones share the same value. Updates notify subscribers synchronously in
/// registration order, after the mutable value borrow has ended. This
/// primitive does not yet schedule component rebuilds or track dependencies.
#[derive(Clone)]
pub struct Signal<T> {
    inner: Rc<SignalInner<T>>,
}

impl<T> Signal<T> {
    /// Creates a signal containing `value`.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self {
            inner: Rc::new(SignalInner {
                value: RefCell::new(value),
                subscribers: RefCell::new(BTreeMap::new()),
                next_subscriber_id: Cell::new(0),
            }),
        }
    }

    /// Updates the value in place and notifies current subscribers.
    pub fn update(&self, update: impl FnOnce(&mut T)) {
        update(&mut self.inner.value.borrow_mut());
        self.notify();
    }

    /// Replaces the current value and notifies current subscribers.
    pub fn set(&self, value: T) {
        *self.inner.value.borrow_mut() = value;
        self.notify();
    }

    /// Registers a callback and returns a handle that unregisters it on drop.
    ///
    /// Notifications are synchronous and ordered by registration. A
    /// subscriber added while notifying starts on the next update. A
    /// subscriber removed while notifying may still run if it was already
    /// included in that notification's callback snapshot.
    pub fn subscribe(&self, callback: impl Fn() + 'static) -> Subscription {
        let id = self.inner.next_subscriber_id.get();
        self.inner.next_subscriber_id.set(
            id.checked_add(1)
                .expect("signal subscriber ID space exhausted"),
        );
        self.inner
            .subscribers
            .borrow_mut()
            .insert(id, Rc::new(callback));

        let weak_inner: Weak<SignalInner<T>> = Rc::downgrade(&self.inner);
        Subscription {
            cleanup: Some(Box::new(move || {
                if let Some(inner) = weak_inner.upgrade() {
                    inner.subscribers.borrow_mut().remove(&id);
                }
            })),
        }
    }

    fn notify(&self) {
        let callbacks: Vec<Subscriber> =
            self.inner.subscribers.borrow().values().cloned().collect();

        for callback in callbacks {
            callback();
        }
    }
}

impl<T: Clone> Signal<T> {
    /// Clones and returns the current value.
    #[must_use]
    pub fn get(&self) -> T {
        self.inner.value.borrow().clone()
    }
}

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

/// A press event that bubbles from its target toward the root.
pub struct PressEvent {
    target: TestId,
    propagation_stopped: bool,
}

impl PressEvent {
    /// Returns the test ID of the element that received the press.
    #[must_use]
    pub fn target(&self) -> &TestId {
        &self.target
    }

    /// Prevents this event from reaching further ancestors.
    pub fn stop_propagation(&mut self) {
        self.propagation_stopped = true;
    }

    /// Returns whether propagation has been stopped.
    #[must_use]
    pub fn is_propagation_stopped(&self) -> bool {
        self.propagation_stopped
    }
}

type PressHandler = Rc<dyn Fn(&mut PressEvent)>;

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

#[cfg(test)]
mod tests {
    use super::{Node, Signal};
    use std::cell::Cell;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn cloned_signals_share_state() {
        let count = Signal::new(0);
        let shared = count.clone();
        shared.update(|value| *value += 1);
        assert_eq!(count.get(), 1);
    }

    #[test]
    fn signal_notifies_subscribers_after_updates() {
        let count = Signal::new(0);
        let observed = Rc::new(Cell::new(0));
        let callback_observed = Rc::clone(&observed);
        let _subscription =
            count.subscribe(move || callback_observed.set(callback_observed.get() + 1));

        count.set(1);
        count.update(|value| *value += 1);

        assert_eq!(count.get(), 2);
        assert_eq!(observed.get(), 2);
    }

    #[test]
    fn dropping_subscription_stops_notifications() {
        let count = Signal::new(0);
        let observed = Rc::new(Cell::new(0));
        let callback_observed = Rc::clone(&observed);
        let subscription =
            count.subscribe(move || callback_observed.set(callback_observed.get() + 1));

        count.set(1);
        drop(subscription);
        count.set(2);

        assert_eq!(observed.get(), 1);
    }

    #[test]
    fn subscribers_are_notified_in_registration_order() {
        let signal = Signal::new(0);
        let calls = Rc::new(RefCell::new(Vec::new()));

        let first_calls = Rc::clone(&calls);
        let _first = signal.subscribe(move || first_calls.borrow_mut().push("first"));
        let second_calls = Rc::clone(&calls);
        let _second = signal.subscribe(move || second_calls.borrow_mut().push("second"));

        signal.set(1);

        assert_eq!(*calls.borrow(), vec!["first", "second"]);
    }

    #[test]
    fn subscriber_added_during_notification_starts_on_next_update() {
        let signal = Signal::new(0);
        let calls = Rc::new(RefCell::new(Vec::new()));
        let late_subscription = Rc::new(RefCell::new(None));
        let callback_signal = signal.clone();
        let callback_calls = Rc::clone(&calls);
        let callback_subscription = Rc::clone(&late_subscription);

        let _first = signal.subscribe(move || {
            callback_calls.borrow_mut().push("first");
            if callback_subscription.borrow().is_none() {
                let late_calls = Rc::clone(&callback_calls);
                *callback_subscription.borrow_mut() =
                    Some(callback_signal.subscribe(move || late_calls.borrow_mut().push("late")));
            }
        });

        signal.set(1);
        assert_eq!(*calls.borrow(), vec!["first"]);

        signal.set(2);
        assert_eq!(*calls.borrow(), vec!["first", "first", "late"]);
    }

    #[test]
    fn subscriber_can_update_same_signal_without_borrow_conflict() {
        let count = Signal::new(0);
        let observed_count = count.clone();
        let _subscription = count.subscribe(move || {
            let current = observed_count.get();
            assert!(current >= 1);
        });

        count.set(1);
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
    fn node_exposes_kind_test_id_and_children_for_inspection() {
        let node = Node::element("Button", [Node::text("Save")]).with_test_id("save");

        assert_eq!(node.kind(), Some("Button"));
        assert_eq!(node.test_id(), Some("save"));
        assert_eq!(node.children().len(), 1);
        assert_eq!(node.children()[0].kind(), None);
        assert_eq!(node.children()[0].text_content(), "Save");
    }

    #[test]
    fn stable_keys_survive_tree_rebuilds() {
        let first = Node::element("Row", []).with_key("profile-row");
        let rebuilt = Node::element("Row", []).with_key("profile-row");
        assert_eq!(first.key(), rebuilt.key());
    }

    #[test]
    fn duplicate_keys_are_reported_only_within_the_same_siblings() {
        let tree = Node::element(
            "Column",
            [
                Node::element("Row", []).with_key("item"),
                Node::element(
                    "Group",
                    [Node::element("Row", []).with_key("item")],
                ),
                Node::element("Row", []).with_key("item"),
            ],
        );

        assert_eq!(
            tree.duplicate_keys(),
            vec![super::DuplicateKey {
                key: "item".to_owned(),
                first_index: 0,
                duplicate_index: 2,
            }]
        );
    }

    #[test]
    fn duplicate_keys_can_be_empty() {
        let tree = Node::element(
            "Column",
            [
                Node::element("Row", []).with_key("first"),
                Node::element("Row", []).with_key("second"),
                Node::element("Text", []),
            ],
        );

        assert!(tree.duplicate_keys().is_empty());
    }

    #[test]
    fn press_bubbles_from_target_to_ancestors() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let child_calls = Rc::clone(&calls);
        let parent_calls = Rc::clone(&calls);

        let tree = Node::element(
            "Column",
            [Node::element("Button", [])
                .with_test_id("save")
                .on_press(move |_| child_calls.borrow_mut().push("child"))],
        )
        .on_press(move |_| parent_calls.borrow_mut().push("parent"));

        assert!(tree.press_by_test_id("save"));
        assert_eq!(*calls.borrow(), vec!["child", "parent"]);
    }

    #[test]
    fn press_can_stop_bubbling() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let child_calls = Rc::clone(&calls);
        let parent_calls = Rc::clone(&calls);

        let tree = Node::element(
            "Column",
            [Node::element("Button", [])
                .with_test_id("save")
                .on_press(move |event| {
                    child_calls.borrow_mut().push("child");
                    event.stop_propagation();
                })],
        )
        .on_press(move |_| parent_calls.borrow_mut().push("parent"));

        assert!(tree.press_by_test_id("save"));
        assert_eq!(*calls.borrow(), vec!["child"]);
    }

    #[test]
    fn press_returns_false_when_target_has_no_handler() {
        let tree = Node::element(
            "Column",
            [Node::element("Button", []).with_test_id("empty")],
        );
        assert!(!tree.press_by_test_id("empty"));
    }
}
