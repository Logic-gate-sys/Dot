# Roadmap

Milestones are complete only when acceptance criteria are demonstrated in code and tests.

## M0 — Repository foundation

- [x] Establish a Cargo workspace.
- [x] Add a minimal platform-independent core crate.
- [x] Add a headless test harness for tree inspection.
- [ ] Add CI for formatting, linting, and tests.
- [ ] Validate the workspace with a Rust toolchain.

## M1 — Headless runtime

- [ ] Define component identity and lifecycle.
- [ ] Add a deterministic event model and interaction dispatch.
- [ ] Add reactive update scheduling and subscription semantics.
- [ ] Expand selectors and property/accessibility assertions.
- [ ] Add examples that compile and run in CI.

## M2 — UI authoring and styling

- [ ] Prototype a declarative view macro.
- [ ] Evaluate diagnostics and IDE support.
- [ ] Define theme tokens, utility classes, reusable styles, and variants.
- [ ] Specify and test style precedence.

## M3 — Native vertical slice

- [ ] Choose and document the rendering/bridge architecture.
- [ ] Render a minimal interactive application on Android.
- [ ] Validate lifecycle, input, accessibility, and packaging.
- [ ] Deliver an equivalent iOS proof of concept.

## M4 — Developer experience and ecosystem

- [ ] Build the dot CLI around Cargo and native toolchains.
- [ ] Add project templates and agent-readable documentation.
- [ ] Document third-party crate conventions.
- [ ] Add optional packages without making them mandatory core dependencies.
