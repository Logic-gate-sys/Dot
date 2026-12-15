//! Deterministic, platform-independent matching between two node-tree snapshots.
//!
//! Paths in every operation refer to the immutable old or new snapshot, never
//! to a tree after earlier operations have been applied. This keeps plans
//! unambiguous for renderers and headless tests.

use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use crate::{DuplicateKey, Node, PressHandler};

/// Identifies which input snapshot contains a validation error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TreeSide {
    /// The previously rendered tree.
    Old,
    /// The newly rendered tree.
    New,
}

/// A path of child indices from the root of a tree snapshot.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub struct NodePath(Vec<usize>);

impl NodePath {
    /// Creates a path from child indices. The empty path identifies the root.
    #[must_use]
    pub fn new(indices: impl Into<Vec<usize>>) -> Self {
        Self(indices.into())
    }

    /// Returns the child indices from the root to this node.
    #[must_use]
    pub fn as_slice(&self) -> &[usize] {
        &self.0
    }

    fn child(&self, index: usize) -> Self {
        let mut path = self.0.clone();
        path.push(index);
        Self(path)
    }
}

/// The kind of node retained by reconciliation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MatchedNodeKind {
    /// A text node whose identity matched across snapshots.
    Text,
    /// An element node whose kind and identity matched across snapshots.
    Element,
    /// A user-defined component boundary with the same definition identity.
    Component,
}

/// A node identity retained from the old snapshot into the new snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconcileMatch {
    old_path: NodePath,
    new_path: NodePath,
    kind: MatchedNodeKind,
}

impl ReconcileMatch {
    /// Returns the node's location in the old snapshot.
    #[must_use]
    pub fn old_path(&self) -> &NodePath {
        &self.old_path
    }

    /// Returns the node's location in the new snapshot.
    #[must_use]
    pub fn new_path(&self) -> &NodePath {
        &self.new_path
    }

    /// Returns whether the retained node is text or an element.
    #[must_use]
    pub fn kind(&self) -> MatchedNodeKind {
        self.kind
    }
}

/// A validation failure that prevents a deterministic reconciliation plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconcileError {
    side: TreeSide,
    parent_path: NodePath,
    duplicates: Vec<DuplicateKey>,
}

impl ReconcileError {
    /// Returns whether the invalid keys were found in the old or new snapshot.
    #[must_use]
    pub fn side(&self) -> TreeSide {
        self.side
    }

    /// Returns the path to the parent whose direct children have duplicate keys.
    #[must_use]
    pub fn parent_path(&self) -> &NodePath {
        &self.parent_path
    }

    /// Returns all duplicate-key pairs found among that parent's children.
    #[must_use]
    pub fn duplicates(&self) -> &[DuplicateKey] {
        &self.duplicates
    }
}

impl fmt::Display for ReconcileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "duplicate sibling keys in the {:?} tree at path {:?}: {:?}",
            self.side,
            self.parent_path.as_slice(),
            self.duplicates
        )
    }
}

impl std::error::Error for ReconcileError {}

/// A single structural or content operation in a reconciliation plan.
///
/// Every path is relative to the corresponding immutable input snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReconcileOperation {
    /// Create the node at this location in the new snapshot.
    Insert {
        /// Destination path in the new snapshot.
        new_path: NodePath,
    },
    /// Remove the node at this location in the old snapshot.
    Remove {
        /// Source path in the old snapshot.
        old_path: NodePath,
    },
    /// Place a matched node at its new sibling position.
    Move {
        /// Source path in the old snapshot.
        old_path: NodePath,
        /// Destination path in the new snapshot.
        new_path: NodePath,
    },
    /// Replace a node because its matched identity now has a different kind.
    Replace {
        /// Path of the node being replaced in the old snapshot.
        old_path: NodePath,
        /// Path of the replacement in the new snapshot.
        new_path: NodePath,
    },
    /// Update the text value of a matched text node.
    UpdateText {
        /// Path of the previous text node.
        old_path: NodePath,
        /// Path of the updated text node.
        new_path: NodePath,
    },
    /// Refresh a matched element's test ID or press handler.
    ///
    /// This operation is emitted only when one of those current element
    /// bindings differs between the two snapshots.
    UpdateElement {
        /// Path of the previous element.
        old_path: NodePath,
        /// Path of the updated element.
        new_path: NodePath,
    },
}

/// An immutable, deterministic set of changes between two node-tree snapshots.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReconcilePlan {
    operations: Vec<ReconcileOperation>,
    matches: Vec<ReconcileMatch>,
}

impl ReconcilePlan {
    /// Compares two trees and returns the operations needed to represent the new tree.
    ///
    /// Duplicate keys in either snapshot are rejected before matching begins.
    pub fn between(old: &Node, new: &Node) -> Result<Self, ReconcileError> {
        reconcile(old, new)
    }

    /// Returns operations in deterministic traversal order.
    #[must_use]
    pub fn operations(&self) -> &[ReconcileOperation] {
        &self.operations
    }

    /// Returns every node retained between the old and new snapshots.
    ///
    /// This includes unchanged nodes and nodes that also have update or move
    /// operations. Replaced nodes are not included.
    #[must_use]
    pub fn matches(&self) -> &[ReconcileMatch] {
        &self.matches
    }

    /// Returns true when both snapshots produce no changes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.operations.is_empty()
    }
}

/// Builds a deterministic reconciliation plan for two node-tree snapshots.
///
/// Keys match siblings only within the same parent. Unkeyed nodes match by
/// their ordinal position in the unkeyed sibling sequence. A matched node
/// whose kind changes is replaced. Reparenting is represented as a removal
/// from the old parent and an insertion under the new parent.
pub fn reconcile(old: &Node, new: &Node) -> Result<ReconcilePlan, ReconcileError> {
    validate_tree(old, &NodePath::default(), TreeSide::Old)?;
    validate_tree(new, &NodePath::default(), TreeSide::New)?;

    let mut plan = ReconcilePlan::default();
    diff_node(
        old,
        new,
        &NodePath::default(),
        &NodePath::default(),
        &mut plan.operations,
        &mut plan.matches,
    );
    Ok(plan)
}

fn validate_tree(node: &Node, path: &NodePath, side: TreeSide) -> Result<(), ReconcileError> {
    let children = node.children();
    let mut first_indices = BTreeMap::<&str, usize>::new();
    let mut duplicates = Vec::new();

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
    }

    if !duplicates.is_empty() {
        return Err(ReconcileError {
            side,
            parent_path: path.clone(),
            duplicates,
        });
    }

    for (index, child) in children.iter().enumerate() {
        validate_tree(child, &path.child(index), side)?;
    }
    Ok(())
}

fn diff_node(
    old: &Node,
    new: &Node,
    old_path: &NodePath,
    new_path: &NodePath,
    operations: &mut Vec<ReconcileOperation>,
    matches: &mut Vec<ReconcileMatch>,
) {
    match (old, new) {
        (Node::Text(old_text), Node::Text(new_text)) => {
            matches.push(ReconcileMatch {
                old_path: old_path.clone(),
                new_path: new_path.clone(),
                kind: MatchedNodeKind::Text,
            });
            if old_text != new_text {
                operations.push(ReconcileOperation::UpdateText {
                    old_path: old_path.clone(),
                    new_path: new_path.clone(),
                });
            }
        }
        (
            Node::Element {
                kind: old_kind,
                test_id: old_test_id,
                children: old_children,
                on_press: old_handler,
                ..
            },
            Node::Element {
                kind: new_kind,
                test_id: new_test_id,
                children: new_children,
                on_press: new_handler,
                ..
            },
        ) if old_kind == new_kind => {
            matches.push(ReconcileMatch {
                old_path: old_path.clone(),
                new_path: new_path.clone(),
                kind: MatchedNodeKind::Element,
            });
            if old_test_id != new_test_id || !same_handler(old_handler, new_handler) {
                operations.push(ReconcileOperation::UpdateElement {
                    old_path: old_path.clone(),
                    new_path: new_path.clone(),
                });
            }
            diff_children(
                old_children,
                new_children,
                old_path,
                new_path,
                operations,
                matches,
            );
        }
        (
            Node::Component {
                component_type: old_type,
                children: old_children,
                ..
            },
            Node::Component {
                component_type: new_type,
                children: new_children,
                ..
            },
        ) if old_type == new_type => {
            matches.push(ReconcileMatch {
                old_path: old_path.clone(),
                new_path: new_path.clone(),
                kind: MatchedNodeKind::Component,
            });
            diff_children(
                old_children,
                new_children,
                old_path,
                new_path,
                operations,
                matches,
            );
        }
        _ => operations.push(ReconcileOperation::Replace {
            old_path: old_path.clone(),
            new_path: new_path.clone(),
        }),
    }
}

fn same_handler(old: &Option<PressHandler>, new: &Option<PressHandler>) -> bool {
    match (old, new) {
        (None, None) => true,
        (Some(old), Some(new)) => Rc::ptr_eq(old, new),
        _ => false,
    }
}

fn diff_children(
    old_children: &[Node],
    new_children: &[Node],
    old_parent: &NodePath,
    new_parent: &NodePath,
    operations: &mut Vec<ReconcileOperation>,
    matches: &mut Vec<ReconcileMatch>,
) {
    let old_keyed: BTreeMap<&str, usize> = old_children
        .iter()
        .enumerate()
        .filter_map(|(index, child)| child.key().map(|key| (key, index)))
        .collect();
    let old_unkeyed: Vec<usize> = old_children
        .iter()
        .enumerate()
        .filter_map(|(index, child)| child.key().is_none().then_some(index))
        .collect();
    let mut matched_old = vec![false; old_children.len()];
    let mut unkeyed_ordinal = 0;

    for (new_index, new_child) in new_children.iter().enumerate() {
        let old_index = if let Some(key) = new_child.key() {
            old_keyed.get(key).copied()
        } else {
            let matched = old_unkeyed.get(unkeyed_ordinal).copied();
            unkeyed_ordinal += 1;
            matched
        };

        let new_path = new_parent.child(new_index);
        let Some(old_index) = old_index else {
            operations.push(ReconcileOperation::Insert { new_path });
            continue;
        };

        matched_old[old_index] = true;
        let old_path = old_parent.child(old_index);
        if old_index != new_index {
            operations.push(ReconcileOperation::Move {
                old_path: old_path.clone(),
                new_path: new_path.clone(),
            });
        }
        diff_node(
            &old_children[old_index],
            new_child,
            &old_path,
            &new_path,
            operations,
            matches,
        );
    }

    for (old_index, was_matched) in matched_old.into_iter().enumerate() {
        if !was_matched {
            operations.push(ReconcileOperation::Remove {
                old_path: old_parent.child(old_index),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NodePath, ReconcileOperation as Op, ReconcilePlan, TreeSide, reconcile};
    use crate::Node;

    fn path(indices: &[usize]) -> NodePath {
        NodePath::new(indices.to_vec())
    }

    #[test]
    fn keyed_insert_and_shift_are_reported_against_snapshots() {
        let old = Node::element("Column", [Node::element("Row", []).with_key("a")]);
        let new = Node::element(
            "Column",
            [
                Node::element("Row", []).with_key("new"),
                Node::element("Row", []).with_key("a"),
            ],
        );
        let plan = reconcile(&old, &new).unwrap();
        assert_eq!(
            plan.operations(),
            &[
                Op::Insert {
                    new_path: path(&[0]),
                },
                Op::Move {
                    old_path: path(&[0]),
                    new_path: path(&[1]),
                },
            ]
        );
    }

    #[test]
    fn keyed_removal_and_reorder_are_reported() {
        let old = Node::element(
            "Column",
            [
                Node::element("Row", []).with_key("a"),
                Node::element("Row", []).with_key("b"),
            ],
        );
        let new = Node::element("Column", [Node::element("Row", []).with_key("b")]);
        let plan = ReconcilePlan::between(&old, &new).unwrap();
        assert!(plan.operations().contains(&Op::Move {
            old_path: path(&[1]),
            new_path: path(&[0]),
        }));
        assert!(plan.operations().contains(&Op::Remove {
            old_path: path(&[0]),
        }));
    }

    #[test]
    fn same_key_with_changed_kind_is_replaced() {
        let old = Node::element("Column", [Node::element("Row", []).with_key("item")]);
        let new = Node::element("Column", [Node::element("Card", []).with_key("item")]);
        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.operations().contains(&Op::Replace {
            old_path: path(&[0]),
            new_path: path(&[0]),
        }));
    }

    struct ProfileComponent;
    impl crate::ComponentDefinition for ProfileComponent {
        const NAME: &'static str = "ProfileComponent";
    }

    struct SettingsComponent;
    impl crate::ComponentDefinition for SettingsComponent {
        const NAME: &'static str = "SettingsComponent";
    }

    fn profile_function() {}

    fn settings_function() {}

    #[test]
    fn component_boundary_retains_identity_and_reconciles_multiple_output_nodes() {
        let old = Node::element(
            "Root",
            [Node::component::<ProfileComponent>([
                Node::element("Label", [Node::text("Before")]),
                Node::element("Button", []),
            ])
            .with_key("profile")],
        );
        let new = Node::element(
            "Root",
            [Node::component::<ProfileComponent>([
                Node::element("Label", [Node::text("After")]),
                Node::element("Button", []),
            ])
            .with_key("profile")],
        );

        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.matches().iter().any(|matched| {
            matched.kind() == super::MatchedNodeKind::Component && matched.old_path() == &path(&[0])
                && matched.new_path() == &path(&[0])
        }));
        assert!(plan.operations().contains(&Op::UpdateText {
            old_path: path(&[0, 0, 0]),
            new_path: path(&[0, 0, 0]),
        }));
    }

    #[test]
    fn keyed_component_move_retains_component_type_identity() {
        let old = Node::element(
            "Root",
            [
                Node::component::<ProfileComponent>([Node::text("Profile")]).with_key("profile"),
                Node::component::<SettingsComponent>([Node::text("Settings")]).with_key("settings"),
            ],
        );
        let new = Node::element(
            "Root",
            [
                Node::component::<SettingsComponent>([Node::text("Settings")]).with_key("settings"),
                Node::component::<ProfileComponent>([Node::text("Profile")]).with_key("profile"),
            ],
        );

        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.operations().contains(&Op::Move {
            old_path: path(&[0]),
            new_path: path(&[1]),
        }));
        assert!(plan.matches().iter().any(|matched| {
            matched.kind() == super::MatchedNodeKind::Component
                && matched.old_path() == &path(&[0])
                && matched.new_path() == &path(&[1])
        }));
    }

    #[test]
    fn same_key_with_different_component_type_is_replaced() {
        let old = Node::element(
            "Root",
            [Node::component::<ProfileComponent>([Node::text("Old")]).with_key("screen")],
        );
        let new = Node::element(
            "Root",
            [Node::component::<SettingsComponent>([Node::text("New")]).with_key("screen")],
        );

        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.operations().contains(&Op::Replace {
            old_path: path(&[0]),
            new_path: path(&[0]),
        }));
        assert!(!plan.matches().iter().any(|matched| {
            matched.kind() == super::MatchedNodeKind::Component
                && matched.old_path() == &path(&[0])
        }));
    }

    #[test]
    fn function_items_provide_distinct_component_definition_types() {
        let old = Node::element(
            "Root",
            [
                Node::function_component(profile_function, [Node::text("Profile")])
                    .with_key("screen"),
            ],
        );
        let same = Node::element(
            "Root",
            [
                Node::function_component(profile_function, [Node::text("Profile")])
                    .with_key("screen"),
            ],
        );
        let changed = Node::element(
            "Root",
            [
                Node::function_component(settings_function, [Node::text("Settings")])
                    .with_key("screen"),
            ],
        );

        assert!(reconcile(&old, &same).unwrap().is_empty());
        assert!(
            reconcile(&old, &changed)
                .unwrap()
                .operations()
                .contains(&Op::Replace {
                    old_path: path(&[0]),
                    new_path: path(&[0]),
                })
        );
    }

    #[test]
    fn changed_text_is_updated() {
        let old = Node::element("Text", [Node::text("before")]);
        let new = Node::element("Text", [Node::text("after")]);
        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.operations().contains(&Op::UpdateText {
            old_path: path(&[0]),
            new_path: path(&[0]),
        }));
    }

    #[test]
    fn unkeyed_nodes_match_by_unkeyed_ordinal_position() {
        let old = Node::element(
            "Column",
            [Node::element("Button", []), Node::element("Label", [])],
        );
        let new = Node::element(
            "Column",
            [Node::element("Label", []), Node::element("Button", [])],
        );
        let plan = reconcile(&old, &new).unwrap();
        assert_eq!(
            plan.operations()
                .iter()
                .filter(|operation| matches!(operation, Op::Replace { .. }))
                .count(),
            2
        );
        assert!(
            !plan
                .operations()
                .iter()
                .any(|operation| matches!(operation, Op::Move { .. }))
        );
    }

    #[test]
    fn identical_unkeyed_tree_has_no_changes() {
        let old = Node::element("Column", [Node::text("same")]);
        let new = Node::element("Column", [Node::text("same")]);
        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.is_empty());
        assert_eq!(plan.matches().len(), 2);
    }

    #[test]
    fn changed_test_id_emits_element_update() {
        let old = Node::element("Button", []).with_test_id("before");
        let new = Node::element("Button", []).with_test_id("after");
        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.operations().contains(&Op::UpdateElement {
            old_path: path(&[]),
            new_path: path(&[]),
        }));
    }

    #[test]
    fn replacing_press_handler_emits_element_update() {
        let old = Node::element("Button", []).on_press(|_| {});
        let new = Node::element("Button", []).on_press(|_| {});
        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.operations().contains(&Op::UpdateElement {
            old_path: path(&[]),
            new_path: path(&[]),
        }));
    }

    #[test]
    fn cloning_a_tree_preserves_press_handler_identity() {
        let original = Node::element("Button", []).on_press(|_| {});
        let cloned = original.clone();
        let plan = reconcile(&original, &cloned).unwrap();
        assert!(plan.is_empty());
    }

    #[test]
    fn duplicate_keys_in_old_tree_are_reported_with_nested_parent_path() {
        let old = Node::element(
            "Column",
            [Node::element(
                "Group",
                [
                    Node::element("Row", []).with_key("same"),
                    Node::element("Row", []).with_key("same"),
                ],
            )],
        );
        let new = Node::element("Column", []);
        let error = reconcile(&old, &new).unwrap_err();
        assert_eq!(error.side(), TreeSide::Old);
        assert_eq!(error.parent_path().as_slice(), &[0]);
    }

    #[test]
    fn matching_key_does_not_transfer_identity_across_parents() {
        let old = Node::element(
            "Root",
            [
                Node::element("Group", [Node::element("Row", []).with_key("item")])
                    .with_key("left"),
                Node::element("Group", []).with_key("right"),
            ],
        );
        let new = Node::element(
            "Root",
            [
                Node::element("Group", []).with_key("left"),
                Node::element("Group", [Node::element("Row", []).with_key("item")])
                    .with_key("right"),
            ],
        );
        let plan = reconcile(&old, &new).unwrap();
        assert!(plan.operations().contains(&Op::Remove {
            old_path: path(&[0, 0]),
        }));
        assert!(plan.operations().contains(&Op::Insert {
            new_path: path(&[1, 0]),
        }));
    }

    #[test]
    fn duplicate_keys_in_new_tree_return_structured_error() {
        let old = Node::element("Column", []);
        let new = Node::element(
            "Column",
            [
                Node::element("Row", []).with_key("same"),
                Node::element("Row", []).with_key("same"),
            ],
        );
        let error = reconcile(&old, &new).unwrap_err();
        assert_eq!(error.side(), TreeSide::New);
        assert_eq!(error.parent_path(), &path(&[]));
        assert_eq!(error.duplicates().len(), 1);
        assert_eq!(error.duplicates()[0].key, "same");
    }
}
