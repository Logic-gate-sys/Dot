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
