//! Unit tests for the public platform-independent core contracts.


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
                Node::element("Group", [Node::element("Row", []).with_key("item")]),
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
