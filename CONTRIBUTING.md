# Contributing

DOT is experimental. Public APIs and crate boundaries may change while the runtime is being validated.

## Before proposing a change

- Describe the problem and intended developer experience.
- Explain alternatives and trade-offs.
- State whether the change belongs in core or an optional crate.
- Include testing impact and migration implications.
- Avoid adding dependencies to core without a compelling reason.

## Development checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

If you cannot run a check locally, say so explicitly. Do not report an unexecuted check as passing.

## Design principle

Prefer a small number of composable, discoverable concepts over a large framework-specific vocabulary. Make the common path easy while preserving Rust escape hatches.

## Working in a modular repository

Before adding a feature, identify its natural owner:

| Concern | Expected home |
| --- | --- |
| Platform-independent contracts and primitives | `dot-core` (kept deliberately small) |
| Headless assertions and test utilities | `dot-test` |
| Declarative syntax and compile-time diagnostics | `dot-macros` / authoring tooling |
| Android/iOS rendering and lifecycle | Dedicated renderer/platform crates |
| Navigation, networking, auth, storage, charts, AI | Optional capability crates |
| Project creation and build orchestration | `dot-cli` |

These are responsibility guidelines, not a requirement to create every planned crate immediately. Add a crate when there is a meaningful API, dependency, or contributor boundary. Do not create circular dependencies or make core depend on optional capabilities.

### Pull request checklist

- [ ] The change has one clear crate/module owner.
- [ ] Public APIs are intentional, documented, and demonstrated by an example.
- [ ] Optional features remain optional; core dependencies stay minimal.
- [ ] Tests cover behavior through the public contract, including relevant failure cases.
- [ ] Platform-specific code is isolated behind a documented boundary.
- [ ] Architecture changes include a short decision record explaining trade-offs.
- [ ] Formatting, Clippy, and workspace tests were run, or any unrun checks are clearly disclosed.

### Design records

For decisions that affect multiple crates, public extension points, or platform strategy, add a short record under `docs/decisions/`. Include context, the decision, alternatives considered, consequences, and what evidence would justify revisiting it. Small local implementation choices do not need a formal record.
