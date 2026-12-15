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

The initial `dot-core` prototype provides cloneable single-threaded signals, a headless node tree, stable test IDs, and press-handler dispatch. `dot-test` provides:

- `TestApp::mount` for a static tree.
- `TestApp::mount_with` for a UI builder that is re-run after successful taps.
- `TestApp::tap` to dispatch a press handler by test ID.
- `assert_text` and `assert_exists` to inspect the latest tree.

The harness does **not** yet render screenshots, simulate a full platform input system, or launch native applications. These are separate milestones.

## Compiling API example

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
                .on_press(move || button_count.update(|value| *value += 1)),
        ],
    )
});

app.assert_text("Count: 0");
assert!(app.tap("increment"));
app.assert_text("Count: 1");
```

This uses the current low-level node API. The future component builder and declarative view syntax are not implemented yet.

## Quality gates

Every pull request should run formatting, linting, and workspace tests:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests should be deterministic, avoid wall-clock sleeps, and expose clear failure messages. Prefer stable test IDs over fragile positional selectors.
