# Architecture

## Current implementation boundary

DOT is being built around a platform-independent runtime contract first. Core behavior must be exercisable without Android, iOS, a GPU, or a windowing system. A renderer will consume this contract; it must not define the public programming model accidentally.

## Initial crates

- **dot-core:** platform-independent primitives. It must not depend on Android/iOS SDKs, a renderer, networking, or optional DOT packages.
- **dot-test:** development-time helpers built on public core contracts. It is not a production runtime dependency.
- **dot-macros:** planned declarative UI and style macros, introduced after the tree/component contracts stabilize.
- **dot:** planned public facade and prelude.
- **dot-cli:** planned developer tooling. Cargo remains the package manager.

## Runtime model

### Node identity

A node may have an explicit stable key via `with_key`. Keys are intended to let a future reconciler distinguish a logical child from a different child occupying the same position after a rebuild. Keys are currently metadata only: there is no reconciler, retained component state, or mount/unmount lifecycle yet. `Node::duplicate_keys` validates sibling-key uniqueness recursively. Keys are scoped to one parent's direct children, so the same key may be reused in separate branches. This validation is a prerequisite for deterministic keyed reconciliation, not reconciliation itself.

Test IDs are separate. A key identifies logical UI identity; a test ID gives tests and automation a stable way to find an element. They must not be conflated.

### Events

Press events target an element identified by test ID and bubble from the target toward the root. A handler can stop further bubbling. The current prototype has only press events; capture phase, cancellation results, pointer gestures, keyboard input, and native event adapters remain future work.

### State

`Signal<T>` is a cloneable, single-threaded shared value. Reads and writes are synchronous. `subscribe` registers a callback and returns a `Subscription`; dropping the handle unregisters that callback. Updates notify a snapshot of subscribers in registration order, after the value borrow has ended. Subscribers added during a notification begin receiving updates on the next change. A callback panic propagates to the caller and stops the remaining callbacks for that notification. There is no batching, scheduler, dependency tracking, or automatic component invalidation yet.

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
- Component lifecycle and reconciliation semantics.
- Capture/bubble event phases, event cancellation, and gesture abstraction.
- Layout engine and native rendering strategy.
- Accessibility semantics and focus management.
- Styling resolution order and compile-time validation.
- Native bridge strategy for Android and iOS.

These decisions require working prototypes and documented trade-offs; avoid stabilizing APIs prematurely.
