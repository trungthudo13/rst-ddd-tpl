# Repository Rust lint tool

`rslint` is this workspace's development tool for enforcing repository-specific
Rust rules and running Clippy. It automates selected conventions from
[AGENTS.md](../../AGENTS.md) and [ARCHITECTURE.md](../../ARCHITECTURE.md).
It is a workspace binary, separate from the application's runtime dependencies.

## Usage

Run these commands from the repository root:

| Command | Purpose |
| --- | --- |
| `cargo lint` | Run all repository checks, followed by workspace Clippy with warnings treated as errors. |
| `cargo lint --errors-only` | Audit service error contracts and exhaustive HTTP error mapping, without the other checks or Clippy. |
| `cargo test --locked --package rslint` | Run the lint tool's own tests. |

The `lint` alias in [.cargo/config.toml](../../.cargo/config.toml) runs
`cargo run --locked --package rslint --`.

## Repository checks

| Rule | What it enforces |
| --- | --- |
| `repo::no_comments` | Rust files contain no line, block, or documentation comments. |
| `repo::mapper_location` | Representation conversions live in capability-specific `mappers/` directories; `mappers.rs` contains declarations and re-exports only. |
| `repo::named_arguments` | Struct constructions are assigned to local variables before being passed as function arguments. |
| `repo::shared_errors` | Runtime service failures use `shared::Error`; the HTTP error adapter explicitly handles every variant without catch-all arms. |
| `repo::shared_values` | Service enums and named constants, including test and associated declarations, are defined under `apps/shared/src/` and imported elsewhere. |

The full command then runs:

```bash
cargo clippy --workspace --locked --all-targets -- -D warnings
```

## Source organization

| Source | Responsibility |
| --- | --- |
| [src/main.rs](src/main.rs) | CLI options, Git source discovery, Rust comment detection, and running the checks and Clippy. |
| [src/mappings.rs](src/mappings.rs) | Representation conversion placement and mapper namespace checks. |
| [src/arguments.rs](src/arguments.rs) | Inline struct argument detection. |
| [src/errors.rs](src/errors.rs) | Shared service error contracts and exhaustive HTTP error handling; supporting conversions live under `src/errors/mappers/`. |
| [src/shared_values.rs](src/shared_values.rs) | Enum and named constant ownership checks. |

General tests live in [src/tests.rs](src/tests.rs). The `mappings/`, `arguments/`,
`errors/`, and `shared_values/` directories under `src/` contain focused
`tests.rs` regression suites.

## Scanning and diagnostics

The scanner uses Git to find tracked and untracked, nonignored `.rs` files.
Each check applies its own source and test scope; service-specific error and
shared-value rules do not apply to the lint tool itself.

Violations report the source path, line, column, and rule name. The process
returns a nonzero exit status if a repository check or Clippy fails. The tool
reports violations without rewriting source files.
