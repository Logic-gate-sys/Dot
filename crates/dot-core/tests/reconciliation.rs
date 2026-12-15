//! Integration tests for the public reconciliation API.

use dot_core::{MatchedNodeKind, Node, ReconcileOperation, TreeSide, reconcile};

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
