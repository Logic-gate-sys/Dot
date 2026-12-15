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

The initial `dot-core` prototype provides cloneable single-threaded signals, a headless node tree, stable test IDs, and press-handler dispatch. `dot-test` provides `TestApp::mount` for static trees and `TestApp::mount_with` for a UI builder that is re-run after successful taps. The harness currently supports text and element assertions. It does **not** render screenshots or launch native applications.

## Example

```rust
let count = signal(0);
let mut app = TestApp::mount_with(move || {
    let button_count = count.clone();
    Column::new()
        .child(Text::new(format!("Count: {}", count.get())))
        .child(Button::new("Increment").test_id("increment")
            .on_press(move || button_count.update(|n| *n += 1)))
});

app.assert_text("Count: 0");
assert!(app.tap("increment"));
app.assert_text("Count: 1");
```

The snippet illustrates the intended test flow; its `Column`, `Text`, and `Button` builders are not implemented yet. The compiling API today constructs `Node` values directly.

## Quality gates

Every pull request should run formatting, linting, and workspace tests:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests should be deterministic, avoid wall-clock sleeps, and expose clear failure messages. Prefer stable test IDs over fragile positional selectors.
