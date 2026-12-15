//! Platform-independent primitives for the DOT UI framework.
//!
//! The core is intentionally renderer-independent. Its node tree, identity,
//! state, and event contracts can be tested without a native window.
//!
//! The crate root is a deliberate public facade. Implementations live in
//! focused modules so contributors can work on one responsibility at a time.

mod component;
mod event;
mod identity;
mod reconcile;
mod state;
mod tree;

pub use component::{ComponentDefinition, ComponentTypeId};
pub use event::{PressEvent, PressHandler};
pub use identity::TestId;
pub use reconcile::{
    MatchedNodeKind, NodePath, ReconcileError, ReconcileMatch, ReconcileOperation, ReconcilePlan,
    TreeSide, reconcile,
};
pub use state::{Signal, Subscription};
pub use tree::{DuplicateKey, Node};

#[cfg(test)]
mod tests;
