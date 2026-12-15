# Testing strategy

Testing is a framework requirement, not an afterthought. Application behavior should be testable without launching a native window.

## Test layers

1. **Unit tests:** pure functions, state transitions, style resolution, and runtime primitives.
2. **Headless component tests:** mount a UI builder and inspect text, element presence, properties, and accessibility metadata.
3. **Interaction tests:** dispatch events through the same handler path used by the application, then rebuild and inspect the resulting UI.
4. **Integration tests:** verify navigation, storage, networking, and optional packages at their public boundaries.
5. **Visual regression tests:** compare stable screenshots on pinned platform/runtime versions.
6. **Device tests:** validate lifecycle, permissions, input, accessibility, and platform-specific behavior on emulators and devices.

## Current support

The current prototype provides:

- Cloneable single-threaded `Signal<T>` values with synchronous subscriber notifications.
- Scoped subscriptions: dropping `Subscription` unregisters the callback.
- A headless node tree with optional stable keys and test IDs.
- Explicit user-component boundaries that can wrap zero, one, or multiple rendered host nodes.
- A separate dot-runtime crate with runtime-allocated component instance IDs, typed state slots, and deterministic mount/update/unmount commit records.
- Transactional headless commits: duplicate-key validation failures preserve the previously committed tree, instances, and state.
- Type-based component definitions via `ComponentDefinition`, and function-item definition markers via `Node::function_component`.
- Component-aware reconciliation that retains same-definition boundaries across updates and keyed moves, and replaces a boundary when its definition type changes.
- A pure keyed reconciler that compares old/new tree snapshots and returns explicit insert, remove, move, replace, text-update, and element-binding-update operations.
- Structured reconciliation errors that identify duplicate sibling keys and the invalid parent path.
- Press handlers that bubble from target to root.
- `PressEvent::stop_propagation` to stop ancestor handlers.
- `TestApp::mount` for static trees and `mount_with` for rebuildable UI.
- `TestApp::refresh` to rebuild after state changes made outside an interaction.
- `TestApp::refresh_with_plan` to transactionally rebuild and inspect a reconciliation plan; invalid duplicate-key snapshots leave the previous tree mounted.
- `TestApp::tap`, `refresh`, text/existence/kind/child-count assertions, and sibling-key uniqueness assertions.

Component boundaries are render-tree descriptions; `Node::component` uses a type implementing `ComponentDefinition`, while `Node::function_component` uses a function item's process-local type identity. `dot-runtime` invokes function components with per-call props and `ComponentContext`, and owns object components implementing `ObjectComponent`. Context state writes are committed only when rendering succeeds. Tests cover prop updates, persistent state, failed-render rollback, object updates, and object ownership. Nested component orchestration, effect scheduling, automatic rerendering, and native rendering remain unimplemented. The harness does not render screenshots or launch native applications.

## Snapshot reconciliation

Use `reconcile(old, new)` or `ReconcilePlan::between(old, new)` to compare two headless trees. The returned operations use paths anchored to the immutable old and new snapshots, so their meaning does not change as a renderer applies updates. The plan's `matches()` mapping includes every retained node, even when it has no update operation, and excludes replacements. Keyed children match by key within one parent; unkeyed children match by ordinal position among unkeyed siblings. Duplicate sibling keys in either tree are rejected.

The public component runtime API is covered by integration tests in `crates/dot-runtime/tests/instance_lifecycle.rs`; the keyed-state example can be run with `cargo run -p dot-runtime --example keyed_state`.

The public core API is covered by integration tests in `crates/dot-core/tests/reconciliation.rs`. Unit tests cover insertion, removal, reordering, kind replacement, text updates, element binding changes, duplicate-key diagnostics, and cross-parent identity boundaries. Component tests cover multi-node output, function-item/type-based definitions, retained component matches, keyed movement, and replacement on component type changes. Runtime tests cover state retention, state disposal, reparenting, lifecycle order, and rollback.

## Example

```rust
use dot_core::{Node, Signal};
use dot_test::TestApp;

let count = Signal::new(0);
let app_count = count.clone();

let mut app = TestApp::mount_with(move || {
    let button_count = app_count.clone();
    Node::element(
        "Column",
        [
            Node::text(format!("Count: {}", app_count.get())),
            Node::element("Button", [Node::text("Increment")])
                .with_test_id("increment")
                .on_press(move |_| button_count.update(|value| *value += 1)),
        ],
    )
});

app.assert_text("Count: 0");
assert!(app.tap("increment"));
app.assert_text("Count: 1");
```

## Quality gates

Every pull request should run formatting, linting, and workspace tests:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests should be deterministic, avoid wall-clock sleeps, and expose clear failure messages. Prefer stable test IDs over fragile positional selectors.


## Stable key validation

`TestApp::assert_no_duplicate_keys` checks that keyed siblings are unambiguous throughout the tree. Key uniqueness is checked per parent, not globally: separate branches may reuse a key. This catches ambiguous identity declarations before matching. The `reconcile` API also validates both complete snapshots and returns a structured error instead of producing an ambiguous plan. The runtime consumes retained matches to preserve component instances; it does not put instance state into Node or NodePath.


## Component boundary tests

`dot-runtime` integration tests verify that function and object component invocation can return host output without losing the enclosing component boundary. Each test commits the returned boundary and confirms that the original instance identity is retained. These tests validate the composition primitive; recursive nested invocation and automatic scheduling remain future work.
