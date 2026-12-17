# Architecture

## Current implementation boundary

DOT is being built around a platform-independent runtime contract first. Core behavior must be exercisable without Android, iOS, a GPU, or a windowing system. A renderer will consume this contract; it must not define the public programming model accidentally.

## Initial crates

- **dot-core:** platform-independent tree, identity, state, event, and reconciliation contracts. It must not depend on Android/iOS SDKs, a renderer, networking, or optional DOT packages.
- **dot-runtime:** component instance identity, state slots, and headless commit lifecycle. It depends on dot-core; core does not depend on it.
- **dot-test:** development-time helpers built on public core contracts. It is not a production runtime dependency.
- **dot-macros:** planned declarative UI and style macros, introduced after the tree/component contracts stabilize.
- **dot:** planned public facade and prelude.
- **dot-cli:** planned developer tooling. Cargo remains the package manager.

## Modularity and package boundaries

Modularity is a product requirement, not just an internal code-organization preference. DOT must remain easy to extend by contributors without requiring them to understand or modify the entire framework.

### Dependency direction

Use a one-way dependency graph:

- **Core contracts** define platform-independent types and traits. They must not depend on renderers, platform SDKs, optional DOT packages, or application-level integrations.
- **Runtime and renderer crates** depend on core contracts and implement execution or platform behavior behind explicit interfaces.
- **Authoring crates** (macros, style tooling, diagnostics) translate developer-facing syntax into supported runtime contracts; they must not become hidden owners of runtime state.
- **Optional packages** depend on the smallest stable public interfaces they need. Core must never depend back on an optional package.
- **The facade crate** re-exports the recommended public surface; it should not become a dumping ground for implementation code.
- **CLI and tooling** orchestrate Cargo and native toolchains rather than duplicating package management or embedding runtime implementation.

Avoid dependency cycles. Prefer small traits and focused crates over a single crate with unrelated feature areas. Split a crate when it has a distinct responsibility, dependency set, release concern, or contributor ownership boundary—not merely to create more crates.

### Optional capabilities

Navigation, networking integrations, authentication, storage adapters, charts, AI/agent tooling, and other specialized capabilities should be independently addable Rust crates. The base application should not compile or pull in these capabilities unless the developer opts in. Use Cargo features for narrowly scoped compile-time variants within a package; use separate crates when a capability has its own API, dependency tree, or release lifecycle.

### Contributor-facing module design

Within each crate, keep public API, internal implementation, platform adapters, and tests clearly separated. Prefer focused modules with explicit ownership (for example, `event`, `state`, `tree`, `layout`, `accessibility`) over oversized catch-all files. Re-export intentionally from the crate root and keep implementation details private by default. Public types should have docs and examples; errors should identify the failing operation and suggest a correction where possible.

### Current dot-runtime module map

The headless runtime is split by responsibility:

- `identity`: opaque runtime component IDs, state-slot IDs, and current instance paths.
- `component`: the object-component trait contract.
- `context`: per-render state access and staged state writes.
- `error`: state, render, and object-mount diagnostics.
- `lifecycle`: commit results and deterministic lifecycle events.
- `runtime`: snapshot commits, instance retention, function/object invocation, and state ownership.
- `view`: runtime-owned declarative view descriptors, typed-at-call-site function props, one-shot object factories (`View::object` / `View::object_with`), transparent fragment flattening, declared sibling-key preflight, and host-only projection. Component invocations are intentionally rejected by host projection until evaluated.
- `occurrence`: pure parent-scoped matching of previous and next declarative component siblings. It flattens transparent fragments, matches keyed entries by key and unkeyed entries by unkeyed ordinal, and retains only same-definition component pairs. Callers must validate duplicate keys first and invoke the matcher separately for each parent; it never executes user code or transfers identity between parents.
- `lib`: the public re-export facade and focused crate-level tests.

Keep the module dependency direction inward: runtime orchestration may use identity, context, component, lifecycle, and error contracts; those contracts must not depend back on the runtime implementation. The crate root should remain a facade rather than becoming the next implementation catch-all.

New extension points must include:
- a documented public contract and dependency direction;
- unit and integration tests at the public boundary;
- an example showing how a contributor or application uses it;
- feature/dependency notes, including what remains optional;
- a short design decision record when the choice affects multiple crates or constrains future implementations.

## Runtime model

### Node identity

A node may have an explicit stable key via `with_key`. `reconcile` compares old and new snapshots and returns a deterministic `ReconcilePlan` containing insert, remove, move, replace, text-update, and element-binding-update operations. Every operation path is anchored to the immutable old or new snapshot, so consumers do not need to interpret indices after earlier operations have shifted the tree. The plan also exposes retained old-to-new node matches, including unchanged nodes, as the future instance store's identity-preservation input. Duplicate sibling keys in either snapshot return a structured `ReconcileError` before matching begins. Keys are scoped to one parent's direct children, so the same key may be reused in separate branches. Keyed nodes match by key; unkeyed nodes match by ordinal position in the unkeyed sibling sequence. A kind change replaces the matched node, and reparenting is a removal plus insertion. Dynamic collections should use keys; unkeyed positional matching intentionally does not infer identity from element kind. The matcher is platform-independent and does not yet retain component instances or execute mount/update/unmount lifecycle.

Test IDs are separate. A key identifies logical UI identity; a test ID gives tests and automation a stable way to find an element. They must not be conflated.

### Events

Press events target an element identified by test ID and bubble from the target toward the root. A handler can stop further bubbling. The current prototype has only press events; capture phase, cancellation results, pointer gestures, keyboard input, and native event adapters remain future work.

### State

`Signal<T>` is a cloneable, single-threaded shared value. Reads and writes are synchronous. `subscribe` registers a callback and returns a `Subscription`; dropping the handle unregisters that callback. Updates notify a snapshot of subscribers in registration order, after the value borrow has ended. Subscribers added during a notification begin receiving updates on the next change. A callback panic propagates to the caller and stops the remaining callbacks for that notification. There is no batching, scheduler, dependency tracking, or automatic component invalidation yet.

## Component authoring and lifecycle

The component model must support functional and object-oriented authoring styles through one runtime contract. They must share component boundaries, reconciliation semantics, instance identity, and lifecycle behavior; they are not separate runtime systems.

Keep three identities distinct:

- **Component type identity** identifies the definition being rendered.
- **Component instance identity** is allocated and owned by the runtime for one mounted occurrence.
- **Sibling key** is an optional, parent-scoped hint for matching child occurrences across snapshots.

Test IDs and accessibility identifiers remain separate. A component boundary must remain represented around its rendered subtree until the runtime has matched and preserved the component instance; flattening it into host nodes too early loses the identity of components that render multiple or zero host elements. Component boundaries are runtime constructs, not native host elements.

The current `Node` remains a render description and must not own persistent component state or lifecycle flags. `dot-core` owns pure tree/key/reconciliation contracts. `dot-runtime` owns component instances, state slots, render invocation, commit, and lifecycle. Function components receive current props on each invocation and a `ComponentContext`; object components implement `ObjectComponent`, return declarative `View` values, and are owned by the runtime. `render_function_view` and `render_object_view` invoke declarative components and preserve fragments and nested declarations; the older `render_object` helper projects exactly one host node for compatibility. State writes through the context are staged until an individual render succeeds. The runtime also offers boundary helpers for the legacy node-oriented composition path. These are not yet whole-pass transactional recursive evaluation. They do not recursively invoke nested components, schedule effects, or trigger automatic rerenders. Authoring macros translate syntax into this shared contract but do not own state. See [ADR 0002](decisions/0002-component-instance-lifecycle.md) for lifecycle ownership and [ADR 0003](decisions/0003-component-authoring-and-identity.md) for the authoring and identity model.

## Runtime constraints

1. Keep the initial core safe Rust; isolate and review any future unsafe platform boundary.
2. Make state ownership and update semantics explicit.
3. Keep UI descriptions inspectable without rendering.
4. Keep stable keys, test IDs, and accessibility identifiers conceptually distinct.
5. Keep platform lifecycle and rendering behind adapters.
6. Do not promise cross-platform parity until behavior is validated on both targets.
7. Keep test APIs built on the same event and tree contracts used by applications.

## Decisions still open

- Batching, scheduling, dependency tracking, and automatic component invalidation.
- Recursive composition of nested component invocations and a unified tree evaluator.
- Effect scheduling, cleanup ordering, and automatic state-driven invalidation.
- Capture/bubble event phases, event cancellation, and gesture abstraction.
- Layout engine and native rendering strategy.
- Accessibility semantics and focus management.
- Styling resolution order and compile-time validation.
- Native bridge strategy for Android and iOS.

These decisions require working prototypes and documented trade-offs; avoid stabilizing APIs prematurely.


## Recursive component evaluation direction

The next runtime milestone is a runtime-owned intermediate view description that can represent host nodes and nested component invocations before evaluation. It must not be added to `dot-core::Node`: executable renderers, erased props, and runtime state belong above the pure core contract. The runtime will match component boundaries before recursively invoking children, stage state and instance changes for the whole pass, and publish only after every component succeeds. The evaluated host tree must contain no component pseudo-elements. See [ADR 0004](decisions/0004-recursive-component-evaluation.md) for the proposed transaction, identity constraints, ownership boundaries, and acceptance tests. A first view-description layer now exists in `dot-runtime::View`: it can describe text, host elements, fragments, function invocations, and object component declarations. The pure `match_component_siblings` primitive now establishes parent-local candidate reuse before invocation: keyed reorders retain the same occurrence, unkeyed entries use ordinal matching, and changed component definitions are not retained. The caller must preflight duplicate keys and run matching independently at each parent. This is not yet the recursive evaluator: invocation orchestration, component-tree snapshots, and whole-pass transactions remain unimplemented.
