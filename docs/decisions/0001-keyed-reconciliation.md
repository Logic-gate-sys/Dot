# Decision: keyed reconciliation contract

- Status: Implemented as an experimental headless matcher
- Date: 2026-12-15
- Scope: `dot-core` tree identity and future reconciliation

## Context

DOT rebuilds a declarative node tree from application state. Stable keys exist on node descriptions. The headless matcher now implements the initial matching contract, while retained component state and native lifecycle remain unimplemented. Those rules must be testable without a native renderer and must not force application developers into a particular state-management or project architecture.

## Decision

The first reconciler will be a deterministic, platform-independent tree matcher. It will produce a reconciliation plan; it will not mutate native views, own application state, or call platform lifecycle APIs.

### Identity rules

1. A keyed element is matched only to a sibling element with the same key under the same parent.
2. A key is scoped to its immediate parent. Moving a keyed element to a different parent is a removal from the old parent and an insertion under the new parent; identity does not migrate across parents.
3. A key may not be attached to a text node. Text nodes are matched positionally within the unkeyed sequence.
4. Unkeyed elements are matched positionally against the unkeyed sequence, not by searching ahead for a matching kind. This avoids surprising identity changes when siblings are inserted or reordered without keys.
5. An element's identity is retained only when its matching identity slot also has a compatible element kind. A kind change is a replacement, not an update.
6. Duplicate sibling keys are a validation error. Reconciliation must not silently choose one duplicate.

### Planned operations

The plan should represent, in deterministic order:
- insert a new child;
- remove an old child;
- move a matched keyed child to a new sibling index;
- update a matched node's properties/content;
- recursively reconcile matched element children;
- replace a node when its kind changes.

Paths/indices in a plan must be defined relative to a documented snapshot so that applying a plan cannot depend on earlier operations accidentally shifting later indices. Prefer stable node handles or explicit old/new indices over ambiguous sequential indices.

### Lifecycle boundary

The matcher may report that an identity was inserted, retained, moved, or removed. It does not itself execute mount/update/unmount callbacks. A later runtime layer will own component instances and lifecycle ordering, and a renderer adapter will translate committed changes into platform operations.

Application state must not be stored inside the ephemeral `Node` description. State retention belongs to a separate component-instance store keyed by reconciled identity. This keeps rendering descriptions inspectable and makes headless tests representative.

## Modularity

Keep the first matcher in a focused internal tree/reconcile module within `dot-core` while the API is experimental. Do not add renderer or platform dependencies. If reconciliation later needs independent public contracts or a distinct dependency/release boundary, extract a dedicated crate rather than splitting prematurely.

Expose only the stable result/error types needed by the public headless testing surface. Keep matching helpers and mutable implementation details private. The `dot-test` crate should test the public reconciliation contract without reaching into private internals.

## Implemented plan semantics

- `reconcile(old, new)` validates both complete snapshots first and reports the first parent path containing duplicate sibling keys.
- Operations contain old-snapshot and/or new-snapshot paths. Paths always refer to the original inputs; they are never interpreted against a partially mutated tree.
- Traversal is deterministic: matched/inserted new children are visited in new sibling order, then unmatched old children are removed in old sibling order. Parent element binding updates precede their child operations.
- A matched node whose absolute sibling index changes receives a `Move` operation, including when a keyed insertion shifts an unkeyed node's physical index.
- Same-kind element binding updates are emitted when its test ID or press-handler allocation changes. Identical cloned handlers are recognized by shared `Rc` identity.
- The matcher returns a plan plus a complete retained-node mapping (old path to new path, with text/element kind). Unchanged nodes are included; replacements are excluded. This mapping is the intended input to a future component-instance store.
- Applying operations, retaining component instances, and coordinating lifecycle are intentionally outside this module.

## Consequences

- Developers get deterministic behavior when they supply stable keys.
- Unkeyed sibling insertion/reordering has intentionally positional semantics; documentation and diagnostics should recommend keys for dynamic collections.
- Reparenting is a lifecycle boundary.
- The reconciler can be tested independently of Android/iOS.
- The design does not yet decide component hook/state APIs, lifecycle callback names, scheduler behavior, or native renderer architecture.

## Alternatives considered

- **Global key lookup:** rejected because it makes keys ambiguous across component boundaries and permits identity to jump between parents.
- **Kind-based matching for unkeyed nodes:** rejected because a same-kind sibling can accidentally inherit another sibling's state after insertion or reorder.
- **Mutate native views during diff:** rejected because it couples core matching to platform renderers and prevents reliable headless testing.
- **Implement lifecycle callbacks in `Node`:** rejected because node descriptions are rebuilt values, not persistent component instances.

## Acceptance criteria for implementation

- Duplicate keys fail with a structured error.
- Keyed insert, remove, reorder, and same-key kind replacement are covered by deterministic tests.
- Unkeyed positional matching is covered by tests.
- Cross-parent moves are represented as removal plus insertion.
- Plan operations have unambiguous snapshot/index semantics.
- No native or optional-package dependency is added to `dot-core`.
- The public API and examples explain when keys are required.
