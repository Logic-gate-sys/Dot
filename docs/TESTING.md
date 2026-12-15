# Testing strategy

Testing is a framework requirement, not an afterthought. The core API should be designed so application behavior can be tested without launching a native window.

## Test layers

1. **Unit tests:** pure functions, state transitions, style resolution, and runtime primitives.
2. **Headless component tests:** mount a UI description and inspect text, element presence, properties, and accessibility metadata.
3. **Interaction tests:** dispatch events through the same event path used by the application and assert resulting state/UI changes.
4. **Integration tests:** verify navigation, storage, networking, and optional packages at their public boundaries.
5. **Visual regression tests:** compare stable screenshots on pinned platform/runtime versions.
6. **Device tests:** validate lifecycle, permissions, input, accessibility, and platform-specific behavior on emulators and devices.

## Current support

The current dot-test crate provides a minimal headless tree-inspection harness with text-content and test-ID assertions. It does **not** yet dispatch interactions, render screenshots, or launch native applications.

## Quality gates

Every pull request should run formatting, linting, and workspace tests. Native jobs can be added when platform toolchains and a minimal renderer exist.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Tests should be deterministic, avoid wall-clock sleeps, and expose clear failure messages. Prefer stable test IDs over fragile positional selectors.
