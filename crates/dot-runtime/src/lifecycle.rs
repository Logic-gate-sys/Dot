//! Lifecycle notifications and commit results.

use super::ComponentInstanceId;
use dot_core::{NodePath, ReconcilePlan};

/// A lifecycle notification produced by a successful tree commit.
///
/// Unmount notifications are ordered deepest-first. Mount and update
/// notifications follow new-tree preorder (parent before child).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LifecycleEvent {
    /// A new component instance entered the committed tree.
    Mounted {
        /// Runtime identity of the new instance.
        instance_id: ComponentInstanceId,
        /// Location in the newly committed tree.
        path: NodePath,
    },
    /// A retained component instance received a newly committed render snapshot.
    Updated {
        /// Runtime identity preserved from the previous snapshot.
        instance_id: ComponentInstanceId,
        /// Previous snapshot location.
        old_path: NodePath,
        /// New snapshot location.
        new_path: NodePath,
    },
    /// A component instance left the committed tree.
    Unmounted {
        /// Runtime identity of the removed instance.
        instance_id: ComponentInstanceId,
        /// Location in the previous snapshot.
        path: NodePath,
    },
}

/// The result of committing one rendered tree snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentCommit {
    pub(crate) plan: Option<ReconcilePlan>,
    pub(crate) events: Vec<LifecycleEvent>,
}

impl ComponentCommit {
    /// Returns the reconciliation plan, or None for the initial mount.
    #[must_use]
    pub fn plan(&self) -> Option<&ReconcilePlan> {
        self.plan.as_ref()
    }

    /// Returns lifecycle events in deterministic commit order.
    #[must_use]
    pub fn events(&self) -> &[LifecycleEvent] {
        &self.events
    }
}
