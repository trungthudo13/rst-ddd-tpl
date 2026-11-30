# Domain Unit Tests

Applies to `apps/domain/src/tests/`. Follow the
[domain layer rules](../../AGENTS.md).

- Verify that domain objects enforce business rules, invariants, and state
  transitions. Keep these unit tests here, grouped by domain module.
- Exercise domain objects directly. Keep tests independent of HTTP, databases,
  network listeners, process environment, and external services.
- Cover valid construction, normalization, rejected inputs, successful state
  changes, and preservation of identity and other protected state. Verify that
  rejected changes leave the object unchanged.
- Register test modules in `src/tests.rs`, included from `src/lib.rs` through
  `#[cfg(test)] mod tests;` so they compile only during testing.

Run `cargo test -p domain` from the workspace root. Run `cargo lint` for the
repository rules and workspace Clippy.
