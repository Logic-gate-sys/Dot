# DOT

**A Rust-first framework for building native Android and iOS applications.**

DOT aims to make native application development approachable without hiding Rust or forcing a single application architecture. The project is built around a small composable core, declarative UI authoring, a Cargo-native library ecosystem, flexible styling, and testing from day one.

> Status: experimental foundation. The current implementation is a platform-independent headless runtime prototype with focused core modules, reactive values, explicit user-component boundaries, press handlers, component-aware keyed reconciliation, and a headless component instance runtime. The runtime preserves component identity and state slots across commits, invokes function and object components through a headless execution API, and stages state writes until successful renders. Nested component orchestration, automatic rerendering, effect scheduling, and native rendering are not implemented. Native rendering, Android/iOS lifecycle integration, packaging, the public UI macro, and the CLI are not implemented. APIs are not stable.

## Principles

- Rust and Cargo first. DOT libraries are ordinary Rust crates; the CLI will wrap Cargo rather than create a competing package manager.
- Small core. Specialized capabilities such as navigation, networking integrations, authentication, AI, and charts remain optional packages.
- Native-first. Android and iOS are the target platforms.
- Flexible architecture. Applications choose their own module structure and programming style.
- Simple, consistent authoring. The intended UI experience is declarative and JSX-like, with Rust semantics and useful diagnostics.
- Composable styling. Theme tokens, utility classes, reusable styles, and component variants should work together predictably.
- Testing from day one. Headless component tests and deterministic state/event tests shape the runtime API.
- Agent-friendly, human-first. Predictable APIs, structured diagnostics, machine-readable documentation, and small examples help developers and coding agents.

## Current workspace

| Crate | Responsibility |
|---|---|
| `dot-core` | Modular headless tree, component identity boundaries, signals, test IDs, press dispatch, and keyed reconciliation |
| `dot-runtime` | Headless component execution, instance identity, typed state slots, and lifecycle commits |
| `dot-test` | Headless mounting, tap simulation, and UI assertions |
| `dot-macros` | Declarative UI and style macros (planned) |
| `dot` | Public facade and prelude (planned) |
| `dot-cli` | Project, build, check, test, and package workflows (planned) |

Run the current headless examples:

```bash
cargo run -p dot-test --example counter
cargo run -p dot-runtime --example keyed_state
cargo run -p dot-runtime --example component_execution
```

## Roadmap

1. Establish the workspace, design constraints, CI, and baseline tests.
2. Complete a platform-independent headless component/runtime prototype.
3. Prototype the declarative UI macro and diagnostics.
4. Define theme tokens, reusable styles, variants, and utility syntax.
5. Deliver a minimal native Android vertical slice, then validate iOS.
6. Build CLI workflows, templates, documentation, and ecosystem conventions.
7. Add optional ecosystem packages without expanding the mandatory core.

Native support will only be claimed after an emulator/device build has been demonstrated.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [docs](docs/) directory for architecture, testing, and roadmap decisions.
