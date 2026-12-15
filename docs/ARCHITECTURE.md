# Architecture

## Current implementation boundary

The first milestone is a platform-independent, headless runtime prototype. Core behavior must be exercisable without Android, iOS, a GPU, or a windowing system. This keeps behavior testable and prevents the renderer from dictating the public programming model too early.

## Initial crates

- **dot-core:** platform-independent primitives. It must not depend on Android/iOS SDKs, a renderer, networking, or optional DOT packages.
- **dot-test:** development-time helpers built on public core contracts. It is not a production runtime dependency.
- **dot-macros:** planned declarative UI and style macros, introduced after the tree/component contracts stabilize.
- **dot:** planned public facade and prelude.
- **dot-cli:** planned developer tooling. Cargo remains the package manager.

## Runtime constraints

1. Keep the initial core safe Rust; isolate and review any future unsafe platform boundary.
2. Make state ownership and update semantics explicit.
3. Keep UI descriptions inspectable without rendering.
4. Give interactive elements stable identifiers for testing and accessibility.
5. Keep platform lifecycle and rendering behind adapters.
6. Do not promise cross-platform parity until behavior is validated on both targets.

## Open design decisions

- Reactive scheduling: synchronous updates versus a queued runtime.
- Component identity and lifecycle semantics.
- Event propagation, cancellation, and gesture abstraction.
- Layout engine and native rendering strategy.
- Accessibility semantics and focus management.
- Styling resolution order and compile-time validation.
- Native bridge strategy for Android and iOS.

These decisions require working prototypes and documented trade-offs; avoid stabilizing APIs prematurely.
