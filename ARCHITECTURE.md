# Architecture

This Rust service template uses Domain-Driven Design and hexagonal boundaries.
Item CRUD demonstrates the design with Axum, Tokio, and embedded HiQLite.

Read [AGENTS.md](AGENTS.md), the [root app rules](src/AGENTS.md), the
[library rules](apps/AGENTS.md), and affected scoped instructions before editing.
For operations, see [running the demo](docs/running.md),
[logging](docs/logging.md), and [containers and releases](docs/containers.md).

## Workspace and dependency direction

```text
src/                   Root app: executable, host wiring, presentation
apps/shared/           Ports, service errors, enums, constants
apps/domain/           Entities and business behavior
apps/application/      Commands, queries, use cases
apps/infrastructure/   Outbound adapters, persistence models, migrations
tests/host/            Host integration suites
tools/rslint/          Repository checks and workspace Clippy
```

```text
application          -> domain -> shared
application          -> shared
infrastructure       -> domain + shared
root app             -> application + domain + infrastructure + shared
```

The four `apps/` packages are libraries. Shared has no layer dependencies;
associated types or generics keep domain entities out of its contracts.
Infrastructure never depends on application or presentation. Root `app` is the
default workspace member; `--workspace` includes every library and the lint tool.

Presentation consumes application/domain contracts and injected state. Within the
root package, `src/api/` and `src/state.rs` must not import shared, infrastructure,
providers, or host configuration/registration modules.

## Layer responsibilities

| Boundary | Owns | Excludes |
| --- | --- | --- |
| [Root host](src/AGENTS.md) | Startup, configuration, DI, route selection/prefixes, OpenAPI, Swagger, middleware, listeners | Business rules, persistence queries, endpoint conversion |
| [Shared](apps/shared/AGENTS.md) | Provider-independent ports, service errors, every enum and named constant; opt-in host observability | Entities, workflows, DTOs, persistence adapters, inbound frameworks |
| [Presentation](src/api/AGENTS.md) | Request-format validation, use-case invocation, HTTP/gRPC response mapping | Business rules, orchestration, transaction policy, providers, host configuration |
| [Application](apps/application/AGENTS.md) | Use cases, domain orchestration, transaction boundaries, dependency coordination | Transport protocols, persistence rows, provider SDKs, duplicated business rules |
| [Domain](apps/domain/AGENTS.md) | Entities, business rules, invariants, state transitions | SQL, networking, commands, transport DTOs, provider implementations |
| [Infrastructure](apps/infrastructure/AGENTS.md) | Persistence, messaging, caching, external integrations | Business policy, inbound handlers, use-case orchestration, transaction scope |

The implemented boundaries are HTTP and HiQLite persistence. Add other
integrations only for actual use cases. Queue consumers and scheduled listeners
are inbound presentation adapters; outbound delivery belongs to infrastructure.
Shared observability is a feature-gated host utility exception: SDK dependencies
stay behind that feature, with initialization in the composition root.

Presentation validates JSON types and UUID syntax. Domain validates business
meaning, such as a nonblank Item title. Application invokes domain behavior and
coordinates persistence through shared ports. Application decides what must
commit together; infrastructure implements the transaction mechanics behind ports.

## Item flow and guarantees

```text
POST /api/items
  -> request DTO -> presentation mapper -> CreateItemCommand
  -> CreateItemHandler::execute -> application mapper with UUID/time
  -> validated Item -> ItemRepository::save -> HiQLite persistence mapper
  -> Item -> presentation response mapper -> ItemView
```

`Item` is the single domain representation: private UUID, trimmed nonblank title,
and creation time in Unix milliseconds. Application allocates UUID/time. Rename
preserves identity and creation time; rejected changes preserve valid state.
Boundary mappers use entity getters and validated constructors. `ItemRow` remains
an infrastructure persistence model; REST DTOs and command/query inputs remain
in their owning layers.

Each command performs at most one database write. Update reads, calls domain
`rename`, and writes in separate repository calls with last-write-wins behavior.
There is no transaction/unit-of-work port spanning these calls or grouping writes.
Introduce one when a use case requires atomic work across multiple calls.
Delete commands invoke repository ports directly because Item has no additional
deletion policy; future business deletion rules belong in domain.

Missing get/update/delete operations return not-found, including deletion between
update's read and write. Bulk deletion accepts empty lists and ignores absent IDs.
Lists are ordered by creation time and UUID. See [HTTP examples](docs/running.md#rest-api).

## Contracts, errors, and mappers

Infrastructure ports live in `apps/shared/src/ports/`, grouped by capability.
`ItemRepository::Entity` binds to `domain::Item`. The host selects the concrete
adapter and injects it; handlers support concrete repositories and trait objects
through `Arc<R>` with `?Sized`. Provider SDKs, SQL, and rows stay behind ports.

Every runtime service failure is a variant of
[`shared::Error`](apps/shared/src/errors.rs), re-exported by domain/application.
Layers propagate this enum without string, boxed, dynamic, or layer-specific
error contracts. Unexpected failures retain private diagnostics.
Presentation's transparent [`ApiError`](src/api/error.rs) response wrapper maps
every variant explicitly: validation to 400, not-found to 404, and unexpected or
observability failures to a safe 500. Catch-all error arms are forbidden. Axum
extractor rejections retain framework responses. Build-tool diagnostics are separate.

Follow the [mapper ownership rules](apps/AGENTS.md#mappers): presentation maps
schemas and application/domain values; application maps inputs and domain values;
infrastructure maps provider/persistence and domain values. Domain maps distinct
domain types when needed; shared maps only its own contracts/foundational values.
Keep conversions in physical capability-specific `mappers/` directories. Mappers
change representation; domain owns validation, use cases own allocation and
orchestration, and adapters own I/O. Require context or return a defined error for
missing data; preserve required reverse conversions without inventing values.

File conventions and enforcement live in [AGENTS.md](AGENTS.md) and the scoped
rules: all enums/constants in shared, no Rust comments, locally bound struct
arguments, `<module>.rs` namespaces, and capability-grouped files.

## Host lifecycle

`main.rs` enters Tokio and delegates to `bootstrap.rs`. HiQLite loads `.env`;
bootstrap loads `AppConfig`, initializes logging, connects/migrates the database,
and injects use cases through `di.rs`. `routes.rs` mounts relative API routes
under `/api`, selects documentation exposure, and applies request middleware.
Routers/servers receive settings rather than reading the environment themselves.

Middleware traces requests and applies a five-second timeout. The HTTP/1 + HTTP/2
server handles signals and drains connections. Database shutdown precedes the
final application event and logging shutdown, including error paths after logging
initialization. See [shutdown and delivery limits](docs/logging.md#delivery-and-shutdown).

## Extending and checking

Add domain behavior and required shared ports, then application use cases,
infrastructure adapters/mappers, and thin presentation handlers. Register them in
`src/di.rs`, select routes in `src/routes.rs`, and update `src/openapi.rs`.

Test behavior in its owning library. Root [unit tests](src/tests/AGENTS.md) cover
mappers, middleware, and handler contracts; [host suites](tests/AGENTS.md) cover
mounted HTTP workflows and Swagger through `src/integration_tests.rs`.

Run from the workspace root:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked --all-targets
cargo test --workspace --locked --all-targets
cargo lint
```

[`cargo lint`](tools/rslint/README.md) reports repository-rule violations and runs
workspace Clippy with warnings denied; it never rewrites source.
`cargo lint --errors-only` audits service errors and exhaustive HTTP mapping alone.
