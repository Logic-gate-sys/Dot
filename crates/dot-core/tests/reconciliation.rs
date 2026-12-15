//! Integration tests for the public reconciliation API.

use dot_core::{
    ComponentDefinition, MatchedNodeKind, Node, ReconcileOperation, TreeSide, reconcile,
};

#[test]
fn public_reconciliation_api_reports_keyed_insertions_and_moves() {
    let old = Node::element("Column", [Node::element("Row", []).with_key("stable")]);
    let new = Node::element(
        "Column",
        [
            Node::element("Row", []).with_key("inserted"),
            Node::element("Row", []).with_key("stable"),
        ],
    );

    let plan = reconcile(&old, &new).expect("valid sibling keys should reconcile");

    assert!(plan.operations().iter().any(|operation| matches!(
        operation,
        ReconcileOperation::Insert { new_path } if new_path.as_slice() == [0]
    )));
    assert!(plan.operations().iter().any(|operation| matches!(
        operation,
        ReconcileOperation::Move { old_path, new_path }
            if old_path.as_slice() == [0] && new_path.as_slice() == [1]
    )));
    assert!(plan.matches().iter().any(|matched| {
        matched.kind() == MatchedNodeKind::Element
            && matched.old_path().as_slice() == [0]
            && matched.new_path().as_slice() == [1]
    }));
}

#[test]
fn public_reconciliation_api_exposes_structured_duplicate_key_errors() {
    let old = Node::element("Column", []);
    let new = Node::element(
        "Column",
        [
            Node::element("Row", []).with_key("duplicate"),
            Node::element("Row", []).with_key("duplicate"),
        ],
    );

    let error = reconcile(&old, &new).expect_err("duplicate sibling keys must fail");

    assert_eq!(error.side(), TreeSide::New);
    assert!(error.parent_path().as_slice().is_empty());
    assert!(error.to_string().contains("duplicate sibling keys"));
}

struct UserCard;
impl ComponentDefinition for UserCard {
    const NAME: &'static str = "UserCard";
}

fn profile_component() {}

#[test]
fn public_component_api_keeps_definition_identity_separate_from_name_and_key() {
    let typed = Node::component::<UserCard>([
        Node::element("Label", [Node::text("Ada")]),
        Node::element("Button", [Node::text("Open")]),
    ])
    .with_key("user-card");

    let functional = Node::function_component(
        profile_component,
        [
            Node::element("Label", [Node::text("Grace")]),
            Node::element("Button", [Node::text("Open")]),
        ],
    )
    .with_key("profile");

    assert_eq!(typed.component_name(), Some("UserCard"));
    assert!(typed.component_type_id().is_some());
    assert_eq!(typed.key(), Some("user-card"));
    assert_eq!(typed.children().len(), 2);
    assert_eq!(typed.text_content(), "AdaOpen");

    assert!(functional.component_type_id().is_some());
    assert_eq!(functional.children().len(), 2);
    assert_eq!(functional.text_content(), "GraceOpen");
}

#[test]
fn component_definition_is_retained_by_the_public_reconciler() {
    let old = Node::element(
        "Root",
        [Node::component::<UserCard>([Node::text("old")]).with_key("card")],
    );
    let new = Node::element(
        "Root",
        [Node::component::<UserCard>([Node::text("new")]).with_key("card")],
    );

    let plan = reconcile(&old, &new).expect("component snapshots should reconcile");

    assert!(plan.matches().iter().any(|matched| {
        matched.kind() == MatchedNodeKind::Component
            && matched.old_path().as_slice() == [0]
            && matched.new_path().as_slice() == [0]
    }));
}
