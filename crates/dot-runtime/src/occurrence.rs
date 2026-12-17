//! Parent-scoped matching for declarative component occurrences.
//!
//! Matching is deliberately separate from evaluation: callers validate the
//! candidate sibling keys first, then use this pure matcher to decide which
//! existing component instances may be reused before invoking user code.

use std::collections::BTreeMap;

use dot_core::ComponentTypeId;

use crate::View;

/// A component occurrence retained between two sibling snapshots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentSiblingMatch {
    previous_index: usize,
    next_index: usize,
    component_type: ComponentTypeId,
}

impl ComponentSiblingMatch {
    /// Index in the previous flattened sibling collection.
    #[must_use]
    pub fn previous_index(self) -> usize {
        self.previous_index
    }

    /// Index in the next flattened sibling collection.
    #[must_use]
    pub fn next_index(self) -> usize {
        self.next_index
    }

    /// Definition identity shared by both component occurrences.
    #[must_use]
    pub fn component_type(self) -> ComponentTypeId {
        self.component_type
    }
}

/// Matches component occurrences within one parent's previous and next views.
///
/// Fragments are transparent and are flattened before matching. Element views
/// occupy sibling positions and therefore participate in keyed/unkeyed
/// positioning, but are never returned as component matches. Keyed entries
/// match by key; unkeyed entries match by ordinal among all unkeyed siblings.
/// A candidate is retained only when both entries are components with the
/// same definition type.
///
/// The function does not recurse into element children or component output:
/// callers invoke it separately for each parent-owned sibling collection.
/// Cross-parent identity transfer is therefore impossible by construction.
///
/// Both collections must have passed `View::validate_sibling_keys` before
/// matching. This function never invokes component code.
#[must_use]
pub fn match_component_siblings(previous: &[View], next: &[View]) -> Vec<ComponentSiblingMatch> {
    fn flatten<'a>(views: &'a [View], output: &mut Vec<&'a View>) {
        for view in views {
            match view {
                View::Fragment(children) => flatten(children, output),
                other => output.push(other),
            }
        }
    }

    let mut old_flat = Vec::new();
    let mut new_flat = Vec::new();
    flatten(previous, &mut old_flat);
    flatten(next, &mut new_flat);

    let mut old_keyed = BTreeMap::<&str, usize>::new();
    let mut old_unkeyed = Vec::new();
    for (index, view) in old_flat.iter().enumerate() {
        if let Some(key) = view.key() {
            old_keyed.insert(key, index);
        } else {
            old_unkeyed.push(index);
        }
    }

    let mut matches = Vec::new();
    let mut unkeyed_ordinal = 0;
    for (next_index, next_view) in new_flat.iter().enumerate() {
        let previous_index = if let Some(key) = next_view.key() {
            old_keyed.get(key).copied()
        } else {
            let matched = old_unkeyed.get(unkeyed_ordinal).copied();
            unkeyed_ordinal += 1;
            matched
        };

        let Some(previous_index) = previous_index else {
            continue;
        };
        let (Some(previous_type), Some(next_type)) = (
            old_flat[previous_index].component_type_id(),
            next_view.component_type_id(),
        ) else {
            continue;
        };

        if previous_type == next_type {
            matches.push(ComponentSiblingMatch {
                previous_index,
                next_index,
                component_type: next_type,
            });
        }
    }

    matches
}

#[cfg(test)]
mod tests {
    use dot_core::{ComponentDefinition, ComponentTypeId};

    use crate::View;

    use super::match_component_siblings;

    #[derive(Default)]
    struct Alpha;
    impl ComponentDefinition for Alpha {
        const NAME: &'static str = "Alpha";
    }
    impl crate::ObjectComponent for Alpha {
        fn render(
            &self,
            _: &mut crate::ComponentContext<'_>,
        ) -> Result<View, crate::ComponentRenderError> {
            Ok(View::text("alpha"))
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    #[derive(Default)]
    struct Beta;
    impl ComponentDefinition for Beta {
        const NAME: &'static str = "Beta";
    }
    impl crate::ObjectComponent for Beta {
        fn render(
            &self,
            _: &mut crate::ComponentContext<'_>,
        ) -> Result<View, crate::ComponentRenderError> {
            Ok(View::text("beta"))
        }
        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    fn keyed_alpha(key: &str) -> View {
        View::object_with(Alpha).with_key(key)
    }

    fn keyed_beta(key: &str) -> View {
        View::object_with(Beta).with_key(key)
    }

    #[test]
    fn keyed_component_reorder_matches_original_occurrences() {
        let previous = [keyed_alpha("a"), keyed_beta("b")];
        let next = [keyed_beta("b"), keyed_alpha("a")];

        let matches = match_component_siblings(&previous, &next);

        assert_eq!(matches.len(), 2);
        assert_eq!(
            (matches[0].previous_index(), matches[0].next_index()),
            (1, 0)
        );
        assert_eq!(
            (matches[1].previous_index(), matches[1].next_index()),
            (0, 1)
        );
        assert_eq!(matches[0].component_type(), ComponentTypeId::of::<Beta>());
        assert_eq!(matches[1].component_type(), ComponentTypeId::of::<Alpha>());
    }

    #[test]
    fn unkeyed_components_match_by_unkeyed_sibling_ordinal() {
        let previous = [View::object::<Alpha>(), View::object::<Beta>()];
        let next = [View::object::<Beta>(), View::object::<Alpha>()];

        // The unkeyed positions are stable, but a changed definition is not
        // eligible for retaining the old component instance.
        assert!(match_component_siblings(&previous, &next).is_empty());
    }

    #[test]
    fn keyed_definition_replacement_does_not_retain_instance() {
        let previous = [keyed_alpha("screen")];
        let next = [keyed_beta("screen")];

        assert!(match_component_siblings(&previous, &next).is_empty());
    }

    #[test]
    fn fragments_are_transparent_to_sibling_matching() {
        let previous = [View::fragment([keyed_alpha("a"), keyed_beta("b")])];
        let next = [View::fragment([keyed_beta("b"), keyed_alpha("a")])];

        let matches = match_component_siblings(&previous, &next);

        assert_eq!(
            matches
                .iter()
                .map(|matched| (matched.previous_index(), matched.next_index()))
                .collect::<Vec<_>>(),
            [(1, 0), (0, 1)]
        );
    }

    #[test]
    fn matching_is_local_to_the_supplied_parent_collection() {
        let previous_left = [keyed_alpha("shared")];
        let next_left: [View; 0] = [];
        let previous_right: [View; 0] = [];
        let next_right = [keyed_alpha("shared")];

        assert!(match_component_siblings(&previous_left, &next_left).is_empty());
        assert!(match_component_siblings(&previous_right, &next_right).is_empty());
    }

    #[test]
    fn host_entries_participate_in_positioning_but_are_not_component_matches() {
        let previous = [
            View::element("Label", []).with_key("label"),
            keyed_alpha("component"),
        ];
        let next = [
            keyed_alpha("component"),
            View::element("Label", []).with_key("label"),
        ];

        let matches = match_component_siblings(&previous, &next);

        assert_eq!(matches.len(), 1);
        assert_eq!(
            (matches[0].previous_index(), matches[0].next_index()),
            (1, 0)
        );
    }
}
