# Decision: component instances and lifecycle ownership

- Status: Accepted design constraint; implementation deferred until the component authoring model exists
- Date: 2026-12-15
- Scope: future component runtime and retained state

## Context

The current `Node` is a rebuilt UI description. Its elements represent host-facing node kinds and may carry test IDs and event callbacks, but the model does not yet distinguish a user-defined component instance from a native host element. The keyed reconciler now returns both change operations and a complete old-to-new retained-node mapping.

Adding lifecycle callbacks or component state directly to `Node` would turn an ephemeral description into a persistent runtime object. Storing state by `NodePath` alone would also be incorrect: paths are snapshot-relative and change when keyed siblings move.

## Decision

1. Keep `Node` as an immutable-style render description. Do not store component state, effect cleanup, or mount status in its variants.
2. Component instances and their state slots belong to a runtime layer that depends on `dot-core`, not in `dot-core` itself.
3. Do not treat every host element as a user component. The authoring model must first define what a component is and where its identity begins and ends.
4. Use the reconciler's retained match mapping as the initial input for preserving instances across snapshots. A retained match preserves identity; a replacement, removal, or insertion does not.
5. Do not use snapshot paths as persistent component IDs. The runtime must allocate stable instance IDs and update their current paths from retained matches.
6. Keep lifecycle execution separate from diff calculation. Reconciliation describes what changed; the runtime commits the new tree and coordinates lifecycle effects.

## Lifecycle expectations to validate

The first runtime prototype should test these expected semantics before making them a stable API:

- Newly created component instances mount once.
- Retained instances preserve their state across keyed moves and ordinary updates.
- Replaced and removed instances release owned state and run cleanup exactly once.
- A key reused under a different parent does not transfer an instance.
- Parent/child mount and unmount ordering is deterministic and documented.
- Failed reconciliation leaves the previous committed tree and instance store intact.
- Tests run headlessly without requiring Android or iOS.

The precise lifecycle callback API, state-slot model, effect scheduling, and commit rollback behavior remain open until a component definition model is available.

## Package boundary

Keep the current contracts and matcher in `dot-core`. Introduce a separate runtime crate only when it contains the actual component-instance and commit implementation; do not create an empty placeholder crate. The runtime may depend on `dot-core`, but core must never depend on the runtime. The public facade can later re-export the recommended APIs.

## Alternatives considered

- **Store state on `Node`:** rejected because every render creates a new description and native host nodes are not synonymous with user components.
- **Use `NodePath` as the instance ID:** rejected because keyed moves and sibling insertions change paths without changing logical identity.
- **Implement lifecycle inside reconciliation:** rejected because pure matching should remain deterministic, headless, and side-effect free.
- **Create a runtime crate immediately with no component model:** rejected because its API and ownership boundary would be speculative.

## Consequences

- The reconciler now exposes retained old-to-new matches so a future runtime can preserve identity without interpreting operation order.
- Component-instance storage remains a roadmap item until component boundaries and state ownership are specified.
- The runtime can evolve independently from native rendering and optional integrations.
