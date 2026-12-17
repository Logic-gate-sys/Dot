# Roadmap

Milestones are complete only when acceptance criteria are demonstrated in code and tests.

## M0 — Repository foundation

- [x] Establish a Cargo workspace.
- [x] Add a minimal platform-independent core crate.
- [x] Add a headless test harness for tree inspection.
- [x] Add CI for formatting, linting, and tests.
- [x] Validate the current workspace with a successful Rust toolchain run (format, Clippy, and tests).

## M1 — Headless runtime

- [x] Add explicit stable node keys (identity metadata only).
- [x] Validate sibling-key uniqueness before reconciliation.
- [x] Implement the keyed tree matcher described in [ADR 0001](decisions/0001-keyed-reconciliation.md), including snapshot paths and duplicate-key errors.
- [x] Define component-instance storage and headless mount/update/unmount commit lifecycle separately from tree descriptions ([ADR 0002](decisions/0002-component-instance-lifecycle.md)).
- [x] Add a basic press event model and test-ID dispatch.
- [x] Add target-to-root press bubbling and propagation stopping.
- [x] Add headless interaction tests that rebuild and inspect the UI tree.
- [ ] Define reactive subscriptions, batching, and scheduling beyond synchronous signals.
- [ ] Expand selectors and property/accessibility assertions.
- [x] Add a runnable counter example.

## M2 — UI authoring and styling

### Component authoring

- [x] Record the component authoring and identity design direction ([ADR 0003](decisions/0003-component-authoring-and-identity.md)).
- [x] Prototype a component boundary that can wrap multiple host nodes.
- [x] Define a shared boundary/identity contract for function-item and type-based component definitions (render invocation remains deferred).
- [x] Prototype process-local component type identity, separate from sibling keys and diagnostic names.
- [x] Implement runtime-allocated component instance identity and typed state slots in dot-runtime.
- [x] Test keyed moves, type replacement, parent-scoped keys, state disposal, and lifecycle ordering headlessly.
- [x] Prototype function-component invocation with per-render props and a component state context.
- [x] Prototype runtime-owned object components with typed prop updates.
- [x] Define render-error behavior: failed renders discard staged state writes.
- [x] Add the initial runtime-owned `View` description for host nodes, fragments, and typed function/object component declarations.
- [ ] Implement transactional recursive nested-component evaluation ([ADR 0004](decisions/0004-recursive-component-evaluation.md)).
- [ ] Define state-driven rerender scheduling after recursive evaluation is stable.
- [ ] Prototype a declarative view macro after the component contract is validated.

### Styling and tooling

- [ ] Evaluate diagnostics and IDE support.
- [ ] Define theme tokens, utility classes, reusable styles, and variants.
- [ ] Specify and test style precedence.

## M3 — Native vertical slice

- [ ] Choose and document the rendering/bridge architecture.
- [ ] Render a minimal interactive application on Android.
- [ ] Validate lifecycle, input, accessibility, and packaging.
- [ ] Deliver an equivalent iOS proof of concept.

## M4 — Developer experience and ecosystem

- [x] Document modular crate boundaries and contributor expectations.
- [ ] Build the dot CLI around Cargo and native toolchains.
- [ ] Add project templates and agent-readable documentation.
- [ ] Document third-party crate conventions.
- [ ] Add optional packages without making them mandatory core dependencies.
