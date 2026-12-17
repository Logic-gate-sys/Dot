# Decision: recursive component evaluation boundary

- Status: Proposed architecture; implementation not yet started
- Date: 2026-12-15
- Scope: nested component composition, render transactions, and the boundary between runtime descriptions and host nodes

## Problem

The legacy runtime can invoke a function component returning `Node`; object components now return runtime-owned `View` descriptions, which may contain nested declarations. `View::function` also describes executable function invocations. The runtime still cannot recursively evaluate those declarations or commit a complete render pass. Callers must manually find and invoke child components, which makes composition order application-managed and prevents the framework from defining a complete render transaction.

Adding recursion directly to `dot-core::Node` would mix executable component definitions and props with the pure host-tree/reconciliation contract. Flattening children before matching would also discard the component boundaries needed to preserve state.

## Proposed direction

Introduce a runtime-owned intermediate view description (working name: `View`) in `dot-runtime`. It represents both host output and component invocations before they are evaluated. It is distinct from `dot_core::Node`, which remains the platform-independent, inspectable host tree and reconciliation input.

The view model should support:

- host elements and text;
- function-component invocations with typed-at-the-call-site props and an erased, type-checked renderer;
- object-component declarations/instances using the same component identity and lifecycle protocol;
- child collections and sibling keys;
- zero, one, or many output nodes from a component.

The public authoring API should eventually make this model feel declarative. The first implementation should prefer explicit Rust constructors and typed functions over introducing a large macro before the execution semantics are proven.

## Evaluation transaction

A render pass must be atomic across the whole component subtree:

1. Build the next view description from the root entry point.
2. Validate sibling keys throughout the candidate view before invoking user code.
3. Match component occurrences against the previous committed component structure. Allocate provisional IDs for new occurrences, but do not publish them yet.
4. Evaluate components in deterministic parent-before-child order. Each invocation receives its own `ComponentContext`; state reads see committed state plus writes already staged for that same invocation.
5. Recursively evaluate each component's returned child view. A child component must have a stable instance ID before its state context is created.
6. Project the evaluated result to a host `Node` tree while retaining a parallel component-boundary snapshot for future reconciliation. Component boundaries must not become native host elements.
7. If every invocation succeeds, atomically publish the new root, component instances, object ownership changes, state writes, and lifecycle records.
8. If any invocation or validation fails, discard provisional IDs, staged state writes, and provisional object changes. The previous committed tree and runtime state remain unchanged.

The precise ordering of state visibility between parent and child renders must be specified before implementation. The initial prototype should not permit a child to observe uncommitted parent state unless that behavior is explicitly designed and tested.

## Identity and reconciliation constraints

- Component type identity, instance identity, and sibling keys remain separate.
- Keys are scoped to the direct children of one component/host parent.
- Keyed reordering preserves the matching child instance and state.
- Reparenting is removal plus insertion; a key must not transfer an instance across parents.
- A type change at a matched keyed position replaces the old instance.
- Component boundaries remain represented even when a component emits no host nodes or multiple host nodes.
- Paths are snapshot-relative diagnostics, never persistent identities.
- Function and object components use one matching, state ownership, and lifecycle system.

The runtime should reconcile the component invocation structure, not infer component identity from the flattened host output. Host-node reconciliation remains useful for host updates and tests, but it is not a substitute for component-boundary matching.

## Ownership and module boundaries

- `dot-core` remains free of renderer closures, erased props, component instances, and runtime state.
- `dot-runtime` owns the intermediate view, renderer registry/erasure, recursive evaluator, transaction staging, component instances, and projection to host nodes.
- `dot-core` remains the owner of pure `Node`, keys, paths, and deterministic reconciliation primitives.
- A future renderer consumes the evaluated host representation; it must not invoke user components.
- `dot-test` should test the same public view/evaluation contract used by applications, without becoming a runtime dependency.
- Macros should be introduced only after the explicit view API is stable enough to target.

Keep implementation modules cohesive: view representation, erased invocation, evaluation, transaction staging, and host projection should have distinct responsibilities if their APIs and tests warrant separate modules. Do not split them into tiny crates.

## Required tests before calling this milestone complete

- nested function -> function, function -> object, object -> function, and object -> object composition;
- a component returning zero, one, and multiple host nodes;
- stable state and instance identity when keyed children reorder;
- correct unmount and state disposal when a nested child is removed or replaced;
- duplicate keys rejected before any user component is invoked;
- parent and child render failures both roll back the entire pass;
- a failure after an earlier sibling rendered does not publish that sibling's staged writes;
- no state or object instance is transferred when a keyed child moves to another parent;
- deterministic invocation and lifecycle ordering;
- host projection contains no component pseudo-elements;
- headless integration tests exercise the same API exposed to application code.

## Deferred

Reactive invalidation, batching, scheduling, effects, cleanup callbacks, async components, suspense, concurrent rendering, hot reload, and native rendering remain separate milestones. Recursive evaluation should first be correct and transactional in a synchronous headless environment.

## Implementation status

The initial View descriptor layer and sibling-key preflight are implemented. Function declarations retain typed-at-call-site props and erased renderers; ComponentRuntime::render_function_view invokes them against a mounted function instance. Object components now return View, and ComponentRuntime::render_object_view exposes fragments and nested declarations; the legacy render_object helper remains a single-host-node compatibility projection. Both declarative entry points return View and commit only the individual component invocation's state writes after that invocation succeeds. Integration coverage verifies that an object component can return a fragment containing a nested function invocation. Recursive occurrence matching, evaluator orchestration, and whole-pass transaction staging are still not implemented. The architecture remains proposed until those semantics and acceptance tests are complete.
