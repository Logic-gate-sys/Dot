# Decision: component instances and lifecycle ownership

- Status: Accepted; initial headless instance store and commit lifecycle implemented
- Date: 2026-12-15
- Scope: component runtime, retained state, and lifecycle ordering

## Context

The current Node is a rebuilt UI description. Its host elements carry test IDs and event callbacks, while user-defined component boundaries are represented separately by Node::Component. The keyed reconciler returns deterministic change operations and a complete old-to-new retained-node mapping.

Adding lifecycle callbacks or component state directly to Node would turn an ephemeral description into a persistent runtime object. Storing state by NodePath alone would also be incorrect: paths are snapshot-relative and change when keyed siblings move.

## Decision

1. Keep Node as a render description. Do not store component state, effect cleanup, or mount status in its variants.
2. Component instances and state slots belong to dot-runtime, which depends on dot-core. Core must not depend on the runtime.
3. Use the reconciler's retained component matches as the input for preserving instances across snapshots. A retained match preserves identity; a replacement, removal, or reparenting does not.
4. Allocate a runtime-owned ComponentInstanceId for each mounted component occurrence. NodePath is only the current location, never the persistent identity.
5. Keep reconciliation pure. The runtime computes a plan first, then commits the new tree, instance map, and state ownership.
6. Emit deterministic lifecycle records: unmount deepest-first, then mount/update in new-tree preorder.
7. Keep state slots owned by component instance IDs. Removing an instance drops its stored values; a keyed move retains them.

## Implemented headless contract

The dot-runtime crate currently provides:

- ComponentRuntime::commit for initial mount and subsequent snapshots.
- ComponentInstanceId and ComponentInstance records with current snapshot paths.
- StateSlotId and typed state, set_state, and state_or_insert_with operations.
- LifecycleEvent::Mounted, Updated, and Unmounted records.
- Retained instance identity across keyed sibling moves.
- Replacement and reparenting semantics that do not transfer instance state.
- Transactional behavior for reconciliation validation errors: the previous tree, instance map, and state slots remain intact.
- Headless tests for mount order, update retention, keyed moves, type replacement, unmount order, state disposal, and rollback.

Updated is a commit notification for a retained component in each successful new snapshot. The current runtime does not decide whether a component's render function should be invoked; render invocation and props are still open.

## Lifecycle expectations and remaining work

Validated in the headless prototype:

- Newly encountered component boundaries receive new instance IDs.
- Retained components preserve their IDs and state across keyed moves and updates.
- Replaced, removed, and reparented components lose their old instance IDs and state.
- State values are dropped when their owning component unmounts.
- Mount/update order and child-before-parent unmount order are deterministic.
- Failed duplicate-key validation leaves the previous committed snapshot and state intact.
- Tests run without Android or iOS.

Not implemented yet:

- User-defined effect cleanup callbacks and effect scheduling.
- Construction/update/disposal of object-oriented component values.
- Function-component invocation and props/context passing.
- Automatic reactive invalidation, batching, or scheduling.
- Renderer/native lifecycle integration.

## Package boundary

dot-core owns pure node descriptions, key validation, and deterministic reconciliation. dot-runtime owns component instance identity, state slots, and headless commit lifecycle. The runtime may depend on dot-core, but core must never depend on the runtime. Authoring syntax and macros translate developer-facing code into the component contract; they do not own persistent state.

## Alternatives considered

- **Store state on Node:** rejected because each render creates a new description and host elements are not user component boundaries.
- **Use NodePath as the instance ID:** rejected because keyed moves and sibling insertions change paths without changing logical identity.
- **Implement lifecycle inside reconciliation:** rejected because pure matching must remain deterministic and side-effect free.
- **Treat sibling keys as global IDs:** rejected because keys are scoped to one parent's direct children.
- **Create a runtime crate before the component model exists:** rejected; the crate was added only after component boundaries and a tested commit contract existed.

## Consequences

The first runtime layer is useful for headless identity and state-retention tests, but it is not yet a complete UI execution runtime. Props, render invocation, effects, reactive scheduling, and native integration remain separate milestones.
