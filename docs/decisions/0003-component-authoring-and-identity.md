# Decision: component authoring model and identity

- Status: Accepted design direction; function/object execution prototype implemented
- Date: 2026-12-15
- Scope: component authoring, component boundaries, and identity passed to the future runtime

## Context

DOT currently describes host-facing UI with `Node::Text` and `Node::Element`. This is sufficient for headless tree tests and reconciliation, but it cannot express the boundary of a user-defined component. A component may render several host elements, and its state must survive changes to those rendered elements when the component itself is retained.

The framework must support both functional and object-oriented programming styles without creating two incompatible runtime models. Component authoring must also remain independent of Android/iOS rendering and optional packages.

## Decision

### 1. One component model, two authoring styles

Functional and object-oriented components are two ways to define a component, not two different kinds of runtime entity.

- A functional component is a render function. Any persistent state it uses must be owned by the runtime through an explicit component context/slot contract, not by local variables recreated during rendering.
- An object-oriented component is a user-defined type implementing the component contract. Its per-instance data is owned by a runtime-managed component instance; the framework must define construction, update, and disposal semantics before exposing this as stable API.
- Both styles must lower to the same component definition, component boundary, instance identity, and lifecycle protocol.

Do not make functional components secretly allocate persistent objects, or make object-oriented components a privileged path with different reconciliation semantics.

### 2. Separate the three identities

The model must distinguish:

1. **Component type identity:** which component definition is being rendered. It is stable for the definition within a process and is not supplied by a user's display name.
2. **Component instance identity:** a runtime-allocated identity for one mounted occurrence. It survives retained updates and keyed sibling moves, but not replacement or removal.
3. **Sibling key:** an optional application-provided identity hint used to match a child occurrence among one parent's direct children. It is not globally unique and is not itself the persistent instance ID.

Test IDs and accessibility identifiers remain separate from all three.

A type mismatch at a matched component position is replacement, even if the key is unchanged. Reusing a key under another parent does not transfer the instance. Unkeyed components follow the documented positional matching rule.

### 3. Preserve explicit component boundaries

The rendered representation must retain component boundaries until the runtime has performed component matching and instance preservation. Flattening a component immediately into its host nodes would lose the identity boundary for components that render multiple nodes or no host node.

A component boundary wraps its rendered output as a subtree. It is not a native host element and must not be sent directly to a platform renderer. The renderer receives the host-facing output after runtime evaluation.

### 4. Keep runtime ownership above core

- `dot-core` remains the owner of pure tree, key validation, and deterministic reconciliation contracts.
- dot-runtime owns component instance IDs, typed state slots, headless commits, and lifecycle records. Render invocation, props/context, effect scheduling, and native rendering remain future work.
- The runtime may depend on `dot-core`; core must not depend on the runtime.
- Authoring syntax and macros translate user code into the shared component contract. They do not own persistent state.
- Do not create a runtime crate until it contains a working component-instance store and headless commit path.

### 5. Keep the first prototype deliberately small

The first prototype should support:
- one component rendering a subtree containing multiple host elements;
- both a function-defined component and a type implementing the component contract;
- stable component type identity independent of a human-readable name;
- sibling keys and unkeyed positional matching;
- instance identity retained across ordinary updates and keyed moves;
- replacement when component type changes at a matched position;
- parent-scoped keys, with no cross-parent instance transfer;
- headless tests for mount, update, replacement, removal, and deterministic cleanup.

Defer hooks syntax, effect scheduling, async rendering, concurrent rendering, hot reload, serialization of component instances, and cross-process identity until the basic model is proven.

## API constraints for the prototype

The prototype must answer these questions with executable tests before the API is stabilized:

- How is a component definition represented without relying on a display string?
- How do generic function components and concrete component types share one runtime interface?
- How are props passed and updated without requiring every component to clone arbitrary data?
- How does the runtime own state for functional components while preserving ordinary Rust ownership for object-oriented components?
- When is an instance created, updated, and dropped, and what happens if rendering fails?
- How does a component boundary appear in the intermediate tree while remaining invisible to the native host renderer?

Prefer ordinary Rust traits, functions, and types over a custom package manager or a large macro system. Introduce macros only when they materially improve ergonomics and diagnostics.

## Initial execution contract

The first executable API is intentionally explicit and headless:

- A function component is identified by its function item's Rust type. The caller supplies current props on every call to `ComponentRuntime::render_function`.
- A function receives a `ComponentContext` scoped to its `ComponentInstanceId`. State slots are explicitly indexed for now; generated hook slots are deferred until render ordering and diagnostics are specified.
- A successful render commits the context's staged state writes. A failed render returns `ComponentRenderError` and discards all staged writes from that invocation.
- An object component implements `ObjectComponent` and `ComponentDefinition`. The runtime owns its concrete value after `mount_object`; callers can update its fields through typed `object_mut` access before rendering.
- Object component rendering uses shared access to the object and the same `ComponentContext` state store. The object value is dropped when its component instance is removed or replaced.
- Function components using the legacy `render_function` entry point return a core `Node`; declarative function invocations created with `View::function` return a runtime-owned `View`. Object components return `View` directly, allowing fragments and nested function/object declarations. `render_object` remains a compatibility projection for exactly one host node; `render_object_view` exposes the declarative result. The caller still retains the component boundary in the committed component tree; these invocation helpers do not themselves commit a new root.

The API does not yet recursively evaluate nested component invocations. It also does not schedule another render when state changes, provide effect cleanup, or define async/suspense behavior. Those are separate runtime milestones rather than implicit behavior.

## Alternatives considered

- **Treat every host element as a component:** rejected because host elements are renderer primitives, not user-defined state/lifecycle boundaries.
- **Flatten component output before reconciliation:** rejected because a component that emits multiple host nodes would have no stable identity boundary.
- **Use component names as type identity:** rejected because names can collide or change and are intended for diagnostics, not identity.
- **Use sibling keys as instance IDs:** rejected because keys are parent-scoped and may be reused elsewhere.
- **Separate functional and object-oriented runtimes:** rejected because it duplicates reconciliation and lifecycle semantics and creates an unnecessary conceptual split.
- **Put component instances in `dot-core`:** rejected because core must remain a pure, platform-independent contract layer.

## Consequences

The component-tree boundary and definition identity contract exists in dot-core. dot-runtime now consumes retained component matches to preserve runtime instance IDs and typed state slots, invokes function and runtime-owned object components with per-render context, stages state writes until successful render, and provides helpers that retain boundaries around output. It also supports path lookup for the current committed snapshot. Recursive evaluation of nested component declarations, whole-subtree render transactions, automatic invalidation, effects, and native rendering remain unimplemented; the proposed direction for recursive evaluation is recorded in [ADR 0004](0004-recursive-component-evaluation.md).
