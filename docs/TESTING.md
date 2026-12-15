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
- Press handlers that bubble from target to root.
- `PressEvent::stop_propagation` to stop ancestor handlers.
- `TestApp::mount` for static trees and `mount_with` for rebuildable UI.
- `TestApp::refresh` to rebuild after state changes made outside an interaction.
- `TestApp::tap`, `refresh`, text/existence/kind/child-count assertions, and sibling-key uniqueness assertions.

Stable keys are metadata only at this stage; they do not preserve component state because reconciliation and lifecycle are not implemented. The harness does not render screenshots or launch native applications.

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

`TestApp::assert_no_duplicate_keys` checks that keyed siblings are unambiguous throughout the tree. Key uniqueness is checked per parent, not globally: separate branches may reuse a key. This catches ambiguous identity declarations before keyed reconciliation is implemented; it does not imply that reconciliation or lifecycle retention exists.
