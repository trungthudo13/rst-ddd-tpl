# Architecture

**Rust with DDD template** is a general-purpose Rust service template using
Domain-Driven Design (DDD) and hexagonal architecture. Item CRUD demonstrates the
boundaries without prescribing the business model of a downstream service.

Read the [root app rules](src/AGENTS.md), [library rules](apps/AGENTS.md), and every
affected scoped `AGENTS.md` before changing code.

## Workspace and dependency direction

```text
.
├── Cargo.toml                    # Root app package and workspace
├── Cargo.lock                    # Reproducible dependency resolution
├── tools/rslint/                 # Repository rules and workspace Clippy
├── src/                         # Executable, presentation, and composition root
│   ├── main.rs                  # Tokio entry point and source namespaces
│   ├── bootstrap.rs             # Configuration, providers, and lifecycle
│   ├── config.rs                # Application environment settings
│   ├── middlewares/             # Inbound tracing and timeout configuration
│   ├── di.rs                    # Use-case dependency registration
│   ├── routes.rs                # Host prefixes, middleware, and exposure
│   ├── openapi.rs               # Host-selected OpenAPI document
│   ├── server.rs                # Listener and graceful shutdown
│   ├── api/                     # HTTP handlers, schemas, mappers, and errors
│   ├── state.rs                 # Injected ItemHandlers bundle
│   ├── tests/                   # Mapper, middleware, and handler unit tests
│   └── integration_tests.rs     # Registers private-host integration suites
├── tests/host/                  # Host routes, Swagger, and CRUD
└── apps/
    ├── shared/                  # Contracts, errors, values, opt-in observability
    ├── domain/                  # Entities, invariants, and business behavior
    ├── application/             # Commands, queries, use cases, and input mappers
    └── infrastructure/          # Outbound adapters, rows, mappers, and migrations
```

The root `app` package owns the executable and presentation. The four packages
under `apps/` are libraries; there is no separate presentation package. The lint
tool is a development workspace member. Dependencies remain explicit and acyclic:

```text
application          -> domain -> shared
application          -> shared
infrastructure       -> domain/shared
root app             -> application + domain + infrastructure + shared
```

Root `app` is the default workspace member. `cargo run` builds `src/main.rs` as
binary `app`; use `--workspace` to check or test every library and the lint tool.

Domain depends only on shared and value libraries. Application consumes domain
behavior and shared infrastructure ports. Infrastructure implements those ports
and may depend on domain/shared, never application or presentation. Shared has
no layer dependencies. Associated types keep domain entities out of shared.

Presentation consumes application/domain contracts and injected state. Keep
shared, infrastructure, providers, and host configuration/registration imports
out of `src/api/` and `src/state.rs`. These source-module boundaries within the
root package follow the scoped instructions; Cargo still enforces the dependency
direction between the four libraries.

## Layer responsibilities

| Package or source boundary | Owns | Excludes |
| --- | --- | --- |
| [Root host modules](src/AGENTS.md) | Startup, configuration, DI, route/service selection, prefixes, OpenAPI assembly, Swagger UI, middleware, listeners | Business rules, persistence queries, endpoint conversion |
| [Shared](apps/shared/AGENTS.md) | Provider-independent ports, one service error enum, every enum and named constant; opt-in host observability | Entities, business workflows, DTOs, persistence adapters, inbound frameworks |
| [Presentation](src/api/AGENTS.md) | Receive requests, validate request format, invoke use cases, and map responses to HTTP/gRPC | Business rules, use-case orchestration, transaction boundaries, providers, host configuration |
| [Application](apps/application/AGENTS.md) | Execute use cases, orchestrate domain objects, manage transaction boundaries, and coordinate dependencies | Transport protocols, persistence rows, provider SDKs, duplicated business rules |
| [Domain](apps/domain/AGENTS.md) | Enforce business rules, invariants, and state transitions | SQL, network calls, commands, transport DTOs, provider implementations |
| [Infrastructure](apps/infrastructure/AGENTS.md) | Implement persistence, messaging, caching, and external integrations | Business policy, inbound handlers, use-case orchestration, decisions about transaction scope |

Presentation currently implements HTTP only. HiQLite persistence is the only
implemented infrastructure integration; messaging, caching, and external clients
remain extension points. Shared supplies provider-independent contracts, and the
root host composes the implementations.

Presentation checks request format, such as JSON field types and UUID syntax.
Domain checks business meaning, such as nonblank Item titles, and protects valid
state transitions. Application invokes that domain behavior before storing new
or changed entity data through shared repository ports.

Application defines which operations must commit or roll back together.
Infrastructure implements database begin, commit, and rollback behind shared
ports. Introduce a transaction port only when a use case needs atomic work across
multiple repository calls; a sequence of calls alone provides no such guarantee.

Current Item commands perform at most one database write per execution. Update
reads the entity and writes its renamed state in separate calls; no transaction spans those
calls, and updates use last-write-wins. The template has no transaction or
unit-of-work port for grouping multiple writes. Delete commands call repository
ports directly because Item currently defines no additional deletion business
rule; any future deletion policy belongs in domain before the delete is invoked.

`main.rs` starts Tokio and delegates to bootstrap. HiQLite first loads `.env`;
bootstrap loads `AppConfig`, initializes tracing and the database, then registers
use cases in `di.rs`. `routes.rs` mounts relative REST routers under `/api` and
optional documentation routes. `middlewares/request.rs` applies tracing and the
five-second timeout.
`server.rs` serves HTTP/1 and HTTP/2, handles signals, and drains connections;
bootstrap shuts the database down when serving exits, then flushes and shuts down
observability even when initialization or serving returns an error. Routers and servers receive
application settings rather than reading the process environment.

## Module scope

| Module/path | Responsibility and reason for separation |
| --- | --- |
| `shared/errors.rs` | One `Error` enum propagated through all layers; statuses remain transport-owned. |
| `shared/ports/item_repository.rs` | Provider-independent Item persistence contract with associated `Entity`. |
| `shared/observability.rs` and `shared/observability/` | Opt-in host logging configuration, console/OTLP pipeline, diagnostics, and shutdown guard. |
| `domain/entities/item.rs` | Private entity fields, title normalization, validated construction, and rename behavior. |
| `application/commands/` and `queries/` | One input and constructor-injected handler per operation, exposing `execute`. |
| `application/mappers/item.rs` | Create input ↔ entity conversion with explicit caller-provided identity and timestamp. |
| `infrastructure/adapters/hiqlite/database.rs` | Node startup, embedded migrations, cleanup, and lifecycle. |
| `infrastructure/adapters/hiqlite/item_repository.rs` | Bound SQL queries, missing-write semantics, and repository operations. |
| Infrastructure provider/capability `mappers/` directories | Persistence/provider ↔ domain conversions and provider error translation. |
| `infrastructure/models/item.rs` | Private relational `ItemRow`; storage representation stays separate from entities. |
| `infrastructure/migrations/` | Ordered, embedded SQL schema changes. |
| `src/api/routes.rs` | Relative health and Item paths/methods; the host adds `/api`. |
| `src/api/handlers/item/` | Extract input, invoke mappers and use cases, and return mapped responses. |
| `src/api/schemas/item/` | One JSON request or response DTO per file; declarations and metadata only. |
| `src/api/mappers/item.rs` | REST schemas ↔ command/query inputs and domain results. |
| `src/api/error.rs` | Transparent `ApiError` wrapper, exhaustive HTTP mapping, public responses, private logging. |
| `src/state.rs` | Cloneable injected use-case bundle for HTTP handlers, without provider registration. |
| Root and library `src/tests/` | Unit tests at the owning boundary; no full host workflows in root unit tests. |
| `tests/host/` | Host integration suites, registered through `src/integration_tests.rs` to access private host modules. |

Additional infrastructure namespaces are extension points, not implemented
integrations. Add a provider only after a real use case requires its port:

| Namespace | Scope |
| --- | --- |
| `adapters/cache` | Connections, serialization, keys, and technical retries; the caller owns TTL policy. |
| `clients/internal_service` | Outbound internal contracts, credentials, deadlines, and transport errors. |
| `clients/third_party` | Vendor clients, SDKs, authentication, rate limits, and response models. |
| `messaging/broker` | Broker connection and lifecycle. |
| `messaging/producer` | Outbound publication, routing, headers, and retries; application owns message meaning. |
| `messaging/protocol` | Envelopes, encoding, and wire compatibility. |
| `notifications/email` and `sms` | Delivery mechanisms; application owns recipients, timing, and business content. |
| `interceptors` | Technical cross-cutting outbound integration behavior. |

Queue consumers and scheduled listeners are inbound adapters that invoke use
cases, so they belong in presentation. Infrastructure owns outbound mechanisms.

## Entity, persistence model, DTO, and use-case input

| Type | Example | Boundary |
| --- | --- | --- |
| Domain entity | `Item` | Protected identity, title, creation time, and invariants |
| Persistence model | `ItemRow` | Private database row mapped through infrastructure mappers |
| REST DTO | `CreateItemRequest`, `ItemView` | JSON contract only |
| Command/query | `UpdateItemCommand`, `GetItemQuery` | Application input independent of transport |
| Schema | Migration SQL | Stored or exchanged structure |

Item has a UUID, a trimmed nonblank title, and a creation time in Unix
milliseconds. Rename preserves identity and creation time. UUID/time allocation
belongs to application. Add domain services, events, or value objects when actual
business behavior needs them.

`Item` is the single domain representation. Application, presentation, and
infrastructure mappers use its public getters and validated `Item::new`
constructor directly. Add another domain representation only when an actual use
case needs different data.

## Item request flow

```text
POST /api/items
  -> presentation request DTO
  -> presentation mapper
  -> CreateItemCommand
  -> CreateItemHandler::execute
  -> application mapper with allocated UUID/time
  -> validated domain construction
  -> ItemRepository::save
  -> HiqliteItemRepository and persistence mapper
  -> Item
  -> presentation response mapper
  -> ItemView
```

Read, update, and delete use their own handlers. Update loads an entity and invokes
rename before persistence. Missing updates/deletes remain not-found outcomes,
including deletion between read and write. Bulk deletion ignores absent IDs and
accepts an empty list. List is ordered by creation time and UUID. Updates use
last-write-wins; add optimistic revisions when a real workflow requires them.

## Ports, errors, and transport concerns

Infrastructure interfaces live in `shared/ports/`, grouped by capability. Shared
uses associated types or generic parameters for domain values and never imports
domain/application. The Item adapter binds `ItemRepository::Entity = domain::Item`.
The composition root selects a provider once and injects it:

```rust
let repository: Arc<dyn ItemRepository<Entity = Item>> =
    Arc::new(HiqliteItemRepository::new(database.client()));
let get_items = GetItemsHandler::new(Arc::clone(&repository));
```

Use cases support concrete repositories and trait objects through `Arc<R>` with
`?Sized` bounds. Shared owns contracts rather than provider factories or global
service locators. SQL, provider SDKs, and persistence models stay behind ports.

Every runtime service failure is a variant of `shared::Error` in
`apps/shared/src/errors.rs`; domain and application re-export it. All layers
propagate it without layer-specific error enums or wrappers. `EmptyTitle`,
`InvalidId`, `NotFound`, and `Unexpected` describe Item outcomes.
`ObservabilityConfig`, `ObservabilityInit`, and `ObservabilityShutdown` describe
host logging failures. Unexpected failures
preserve private diagnostics. Build tooling may use its own diagnostic contracts.

Presentation exhaustively maps each variant without a catch-all arm. HTTP uses a
transparent response newtype in `src/api/error.rs`. Validation uses HTTP 400,
missing records use 404, and unexpected or observability failures use 500 with
`internal server error`. Provider details are logged privately.
`cargo lint --errors-only` audits these contracts independently.

## File and mapper conventions

- Define every enum and named constant under `apps/shared/src/`, including test
  and associated constants. Use generic enum payloads for layer-owned types;
  keep entities, DTOs, workflows, and business validation in their owning layers.
- Keep `.rs` files free of line, block, and documentation comments. Bind struct
  literals to local variables before passing them as function arguments.
- Follow the [mapper ownership rules](apps/AGENTS.md#mappers). Put conversions in
  capability-specific physical `mappers/` directories; `mappers.rs` only declares
  modules and re-exports. Handlers and adapters delegate representation changes.
- Place mappers in a layer allowed to depend on both types. Implement required
  reverse conversions; require explicit context for missing data or return a
  defined error. Do not silently invent values or claim a lossy mapping is reversible.
- Presentation owns schemas ↔ commands/queries and response/domain conversions;
  application owns its inputs ↔ domain values; infrastructure owns
  persistence/provider ↔ domain conversions. Domain owns conversions between
  distinct domain types when needed.
  Shared only maps its own contracts and foundational values without outward imports.
- Mappers only change representation. Domain owns business rules and validation;
  use cases own allocation, ports, and orchestration; adapters own provider I/O.
- Use `<module>.rs` and same-named child folders, never `mod.rs`. Namespace files
  declare modules and re-exports.
- Keep each command/query input with its handler. Do not call handlers from other
  handlers or introduce a generic handler framework or catch-all helper modules.
- Group handlers, DTOs, entities, and contracts by business capability. Keep each
  request, response, query, and nested REST DTO in a separate file.

## Extending and verifying the template

Start with business behavior in domain and required ports in shared. Add
application use cases, infrastructure adapters and mappers, and thin transport
handlers. Register dependencies in `src/di.rs`, select routes in `src/routes.rs`,
and update host OpenAPI. Add internal protocols only for an actual interaction.
Keep business invariants and provider behavior tested in their owning libraries.

Root `src/tests/` holds mapper, middleware, and handler contract unit tests with
controlled inputs/results. Root `tests/host/` holds mounted HTTP workflows and
Swagger gating. `src/integration_tests.rs` registers those suites in the binary
test harness without exposing private production modules. Provider tests use
isolated temporary HiQLite nodes and clean shutdown.

Run from the workspace root:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked --all-targets
cargo test --workspace --locked --all-targets
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo lint
```

`cargo lint` reports Rust comments, misplaced representation mappings, inline
struct arguments, noncanonical error contracts, and enum/constant ownership,
then runs workspace Clippy. It never rewrites source. The lint tool's own tests
exercise rejected and accepted patterns, including mapper namespace placement.

## Running the Item demo

Install Rust through rustup and the native C/C++ build tools for your platform.
Cargo uses the pinned toolchain in `rust-toolchain.toml`, including rustfmt and
Clippy. HiQLite runs inside the service, so no separate database server is needed.

From the workspace root:

```bash
cp .env.tpl .env
cargo run --locked
```

HiQLite's configuration loader reads `.env` without overriding existing process
environment variables. The checked-in values describe a local single-node demo:

| Setting | Default in `.env.tpl` | Purpose |
| --- | --- | --- |
| `APP_ADDR` | `127.0.0.1:13000` | HTTP listener |
| `DEBUG` | `true` | Enable `/docs/swagger/` and `/docs/openapi.json` HTTP routes |
| `RUST_LOG` | `info` | Tracing filter |
| `HQL_NODE_ID` | `1` | HiQLite node identity |
| `HQL_NODES` | `1 127.0.0.1:18100 127.0.0.1:18200` | Node identity, Raft address, and database API address |
| `HQL_LISTEN_ADDR_RAFT` / `HQL_LISTEN_ADDR_API` | `127.0.0.1` | Database listeners |
| `HQL_DATA_DIR` / `HQL_FILENAME_DB` | `.data` / `hiqlite.db` | Local persistence location |
| `HQL_SECRET_RAFT` / `HQL_SECRET_API` | Demo values | Database transport secrets; replace for a deployment |
| `HQL_LOG_SYNC` | `immediate_async` | HiQLite log synchronization mode |

The service embeds and applies migrations before accepting requests. `.env` and
`.data/` are ignored by Git; `Cargo.lock` is included for reproducible builds.
Stop with Ctrl-C to drain connections and shut down the database. `/api/health`
reports process liveness, not a database readiness check.

### REST example

```bash
curl -sS http://127.0.0.1:13000/api/health
curl -sS -X POST http://127.0.0.1:13000/api/items \
  -H 'content-type: application/json' -d '{"title":"First item"}'
```

Copy the returned `id` into `ITEM_ID`, then run:

```bash
ITEM_ID="paste-created-uuid-here"
curl -sS http://127.0.0.1:13000/api/items
curl -sS "http://127.0.0.1:13000/api/items/$ITEM_ID"
curl -sS -X PATCH "http://127.0.0.1:13000/api/items/$ITEM_ID" \
  -H 'content-type: application/json' -d '{"title":"Updated item"}'
curl -i -X DELETE "http://127.0.0.1:13000/api/items/$ITEM_ID"
```

Create returns HTTP 201; reads and updates return 200; deletion returns 204.
`POST /api/items/bulk-delete` accepts `{"ids":["<uuid>"]}` and returns 204, ignoring
missing IDs. Valid JSON with a blank title or malformed UUID returns 400; an
unknown UUID returns 404 for get/update/delete. Repository failures return a
generic 500 response. Axum handles malformed JSON and missing fields through its
standard extractor responses.

OpenAPI uses `/api` as its server URL and keeps operation paths relative to it.
With `DEBUG=true`, Swagger UI remains at `/docs/swagger/` and the document at
`/docs/openapi.json`.

## Diagnostic logging

`shared::observability` is an opt-in module of the existing shared library,
enabled by the root app's `shared/observability` feature. It adds no crate or
workspace member. This requested host utility is an exception to shared's
otherwise provider-independent contracts: SDK dependencies stay behind the
feature, with no layer dependencies. Building domain/application alone does not
enable it. The one service executable, `app`, initializes logging in bootstrap;
the development-only `rslint` CLI keeps its functional diagnostic output.

The remote pipeline is `tracing` → subscriber → `OpenTelemetryTracingBridge` →
SDK `BatchLogProcessor` → OTLP HTTP/protobuf → VictoriaLogs. Business code emits
events without logger injection or transport knowledge. Metrics, distributed
trace exporters, persistent queues, backend deployment, hot reload, and logging
UI remain outside this diagnostic-logging capability.

| Setting | Default | Meaning |
| --- | --- | --- |
| `LOGGING_PROVIDER` | `opentelemetry` | `opentelemetry`, `console`, `both`, or `disabled` |
| `RUST_LOG` | `info` | Tracing directives, including module/span directives |
| `LOGGING_CONSOLE_FORMAT` | `json` | Console only: `json`, `pretty`, or `compact` |
| `OTEL_SERVICE_NAME` | Executable package name (`app`) | Deployment-specific service name |
| `OTEL_RESOURCE_ATTRIBUTES` | Empty in code; development environment in `.env.tpl` | Comma-separated `key=value` resource attributes |
| `OTEL_EXPORTER_OTLP_LOGS_PROTOCOL` | `http/protobuf` | The only configured protocol |
| `OTEL_EXPORTER_OTLP_LOGS_ENDPOINT` | `http://victorialogs:9428/insert/opentelemetry/v1/logs` | Full absolute HTTP(S) logs URL; no path is appended |
| `OTEL_EXPORTER_OTLP_LOGS_TIMEOUT` | `10000` | HTTP timeout, milliseconds |
| `OTEL_BLRP_MAX_QUEUE_SIZE` | `2048` | Maximum queued records |
| `OTEL_BLRP_MAX_EXPORT_BATCH_SIZE` | `512` | Maximum records per export, at most queue size |
| `OTEL_BLRP_SCHEDULE_DELAY` | `5000` | Batch interval, milliseconds |

HiQLite loads `.env` without overriding process variables. `AppConfig` then
passes an environment lookup to `ObservabilityConfig::from_lookup`, the single
application parser for these settings. Explicit settings precede executable
metadata and shared defaults. Service-name precedence is `OTEL_SERVICE_NAME`,
resource attribute `service.name`, then executable package name. An empty final
name is an error. `service.version` always comes from the executable's
`CARGO_PKG_VERSION`, overriding resource attributes. No instance ID is generated.

Resource attributes use SDK 0.33.1's string-pair convention: split on commas and
the first `=`, trim whitespace, preserve remaining `=` and percent escapes
literally, and keep the last duplicate key. Malformed pairs and empty keys are
rejected rather than silently ignored. Do not put secrets in attributes.
Console/disabled ignore remote endpoint, protocol, attributes, queue, and timeout
settings; remote-only/disabled ignore console format. Provider, filter, and
service name are validated for every mode. Invalid configuration returns
`shared::Error` without echoing the supplied values.

For local output:

```dotenv
LOGGING_PROVIDER=console
LOGGING_CONSOLE_FORMAT=pretty
RUST_LOG=debug
```

For both outputs with the application on the host:

```dotenv
LOGGING_PROVIDER=both
RUST_LOG=info,application=debug
OTEL_EXPORTER_OTLP_LOGS_ENDPOINT=http://localhost:9428/insert/opentelemetry/v1/logs
```

The `victorialogs` hostname requires a shared Docker network; otherwise override
the URL with an address reachable from the process. Each downstream service
sets its own `OTEL_SERVICE_NAME` or uses its executable's package name. Restart
after changing settings.

The public API is `ObservabilityConfig::from_lookup(...)`,
`init(&config, ServiceMetadata::new(name, version)) -> Result<ObservabilityGuard, shared::Error>`,
and `guard.shutdown().await -> Result<(), shared::Error>`. Pass
`env!("CARGO_PKG_NAME")` and `env!("CARGO_PKG_VERSION")` from the executable.
Importing the module does not initialize it. Global registration is fallible;
duplicates return `ObservabilityInit` and clean up the resources just created.
No `log` facade bridge is installed.

All fallible work after init runs inside `run_application`. Server drain and
database shutdown precede the final event and logging shutdown. Blocking SDK
shutdown and console guard disposal run on `spawn_blocking`. Cleanup errors
never replace an earlier application/startup error. Logging failures use an
independent stderr path. `Drop` starts a best-effort cleanup thread if explicit
shutdown was skipped; process exit can interrupt it.

Console includes timestamps, levels, targets, messages, structured fields, and
format-supported span context. Its worker queue holds 2048 write buffers and
drops new writes when full. Worker disposal requests a flush, with
tracing-appender's 100 ms shutdown-send and 1000 ms acknowledgment waits; a
blocked writer can outlive these waits.

The remote queue drops new records when full. SDK batches export at the size
threshold or interval and drain at shutdown. The exporter explicitly receives
the standard reqwest blocking client with Rustls TLS and the configured HTTP
timeout. Retries are explicitly disabled: one export attempt per batch, with
failed batches discarded by the SDK. Backend availability is never checked at
startup; export errors never become business errors.

SDK targets are excluded from remote export. SDK worker suppression is
supplemented by a marker installed through the dedicated reqwest client's
connector layer when its private runtime is constructed. The remote filter
excludes that marked thread, leaving application HTTP diagnostics on other
threads enabled. This prevents HTTP debug/trace feedback without globally
filtering HTTP targets. SDK warning/error event names go directly to stderr at
most once per 30 seconds, independently of `RUST_LOG`; payloads, URLs, and
private fields are omitted. Remote-only mode does not enable a console sink.

Logging shutdown uses an SDK deadline of 15 seconds, followed by console
disposal (approximately 1.1 seconds maximum). A timeout does not cancel an
in-flight export or its worker. The default queue can require four batches plus
an in-flight batch; at the 10-second HTTP timeout it can exceed this shutdown
budget and lose remaining records. Server drain allows another 10 seconds;
HiQLite allows up to 20 seconds for database cleanup. Use a container stop grace of at least
60 seconds with defaults, leaving time for database cleanup, and adjust for
deployment settings/backlog. Longer container grace alone does not extend the
15-second logging deadline.

Emit searchable fields directly on events:

```rust
tracing::info!(operation = "create_item", outcome = "success", "Operation completed");
```

The bridge maps messages to body and event fields to typed attributes; `%`/`?`
fields may become strings. Plain `tracing` spans do not create remote trace/span
IDs or copy span fields onto every event. No experimental enrichment is enabled.
Avoid passwords, tokens, authorization headers, connection strings, request
bodies, and personal data in events. Use `#[instrument(skip_all)]` and explicit
safe fields when instrumenting sensitive inputs. Crash/SIGKILL can lose buffered
records. There is no exactly-once or durable-delivery guarantee; diagnostic logs
do not replace transactional audit records.

Resolved versions: `tracing` 0.1.44; `tracing-subscriber` 0.3.23 (registry,
env-filter, fmt, JSON); `tracing-appender` 0.2.5; OpenTelemetry API, SDK, OTLP,
bridge 0.33.1; `reqwest` 0.13.5 (blocking, Rustls); `tower` 0.5.3 (connector
layer); `url` 2.5.8. OTLP defaults are disabled; explicit features are logs,
HTTP/protobuf, blocking reqwest, Rustls, and internal diagnostics. Upstream
`http-proto` transitively enables trace/metrics support; no such providers or
exporters are instantiated. Explicitly supplying the blocking client preserves
compatibility if other HTTP client features later unify.

Shared tests decode real mock-HTTP protobuf payloads and check URL, content type,
severity, body, resources, typed fields, filters, both outputs, batching/flush,
bounded loss, disabled mode, unreachable/slow/error backends, and duplicate init.
Global-subscriber tests use child processes without mutating parent environment
variables. Host lifecycle tests cover success and errors after init, including
final-event flush. CI requires no VictoriaLogs. Real ingestion has not been
verified; no existing instance was available on local port 9428. For an E2E
check, emit a unique marker, shut down the service, query the marker, and inspect
message, service name, severity, and event fields.

Verification on 2026-11-30 passed all 119 workspace tests, formatting, workspace
checking, `cargo lint --errors-only`, and `cargo lint` (including Clippy with
warnings denied). Five real-process probes passed: console/SIGTERM, both/SIGINT
with the backend down, disabled/SIGTERM, listener-bind startup failure, and
invalid logging configuration. Successful probes exercised Item create, update,
and delete; database shutdown logs preceded the final application event.

References: [SDK batch processor](https://docs.rs/opentelemetry_sdk/0.33.1/opentelemetry_sdk/logs/struct.BatchLogProcessor.html),
[bridge mapping](https://docs.rs/opentelemetry-appender-tracing/0.33.1/opentelemetry_appender_tracing/),
[VictoriaLogs ingestion](https://docs.victoriametrics.com/victorialogs/data-ingestion/opentelemetry/).

## Container image

The Dockerfile separates dependency compilation from application source:

1. `toolchain` installs native build dependencies and the Rust version pinned in
   `rust-toolchain.toml`, plus the pinned cargo-chef version.
2. `planner` extracts a cargo-chef recipe from the workspace manifests and lockfile.
3. `builder` cooks that recipe in release mode. Cargo downloads under
   `/usr/local/cargo` and compiled dependencies under `/build/target` remain in
   image layers, so downstream builds inherit them after pulling the image.
   These directories do not use BuildKit cache mounts. Cargo then removes the
   dummy app artifacts, preserving dependency artifacts while ensuring the real
   application compiles even if the consumer matches the recipe's placeholder
   package version.
4. `build` copies the real source over the recipe skeleton and compiles the root
   `app` binary with the same release settings and symbols stripped. By default
   it inherits the local `builder` stage; `BUILDER_IMAGE` can select a published
   builder instead, retaining its toolchain, release settings, and dependencies.
5. `base` provides an internal Distroless C/C++ runtime stage, HiQLite defaults,
   writable storage at `/data`, UID/GID `65532:65532`, and the `/app/app` entrypoint.
   It can be built independently of the Rust build stages and contains no
   application binary.
6. `runtime` extends `base` with the compiled demo binary at `/app/app`.

The runtime contains no source, Cargo, compiler, or shell. The internal `base`
stage is not published as a separate image.

SQL migrations and Swagger assets are embedded at build time.
Local env files, database state, Git history, and host build artifacts
are excluded from the build context by `.dockerignore`.

Build with Docker and the Buildx/BuildKit component:

```bash
docker build -t app:local .
docker build --target builder -t app:builder .
```

The Dockerfile defines all HiQLite settings used by the demo as single-node
runtime defaults: node identity and addresses, listeners, `/data`, database
filename, transport secrets, and log synchronization. Override app settings and
HiQLite defaults through `--env` or your own `--env-file`, including
`HQL_SECRET_RAFT` and `HQL_SECRET_API` for the deployment.
The `CARGO_*` variables belong to the build stage only and are not inherited by
runtime.

```bash
docker run --rm --name app \
  --publish 13000:13000 \
  --mount type=volume,source=app-data,target=/data \
  --stop-timeout 60 \
  app:local
```

The base declares HiQLite TCP ports `18100` and `18200` through `EXPOSE`.
Downstream images declare their own application ports. This is image metadata;
publish ports with `--publish` as needed. The demo's HTTP listener uses port
`13000`.

In `HQL_NODES`, each entry contains the node ID, Raft address, and HiQLite API
address, in that order. Port `18100` carries Raft replication, leader elections,
and snapshot transfer between nodes. Port `18200` serves the HiQLite API used by
clients to communicate with the database leader. Both listeners bind to
`127.0.0.1` in the default single-node configuration, keeping them internal to
the container.

The image declares a volume at `/data`, writable by the runtime user. The named
volume in the example retains database and Raft state across container
replacement. Check liveness from the host with
`curl http://127.0.0.1:13000/api/health`.

Without an explicit mount, Docker creates an anonymous volume, which is removed
with the container when using `--rm`. `VOLUME ["${HQL_DATA_DIR}"]` expands to
`/data` at build time; changing `HQL_DATA_DIR` at runtime does not change this
declared volume. Mount writable storage at the configured path when overriding
the data directory.

The default build uses one Cargo job to limit memory consumption. On a larger
builder, override it with `docker build --build-arg CARGO_BUILD_JOBS=4 -t app:local .`.

### Publishing and reusing images

`.github/workflows/publish-image.yml` runs when a Git tag is pushed. It uses
`ubuntu-24.04` for native amd64 builds and `ubuntu-24.04-arm` for native arm64
builds, with four Cargo jobs and separate architecture caches. QEMU is not needed.
Each runner first pushes its `builder` by digest, then uses that exact image to
compile the runnable service, so dependencies compile once per architecture.
After both runners succeed, the publication jobs assemble their digests into
multi-architecture tags at `ghcr.io/<owner>/<repository>` using `GITHUB_TOKEN`.
Forks publish to their own repository path; no additional registry credentials
are required.

For a tag such as `v1.0.1`, the published images are:

| Image tag | Contents and use |
| --- | --- |
| `v1.0.1` | Runnable Item demo, built from the tagged source. |
| `builder-v1.0.1` | Pinned Rust compiler, native build tools, cargo-chef, downloaded crates, and compiled template dependencies. |
| `latest` | Runnable image from the most recently published tag build. |
| `builder-latest` | Builder image from the most recently published tag build. |

Commit and push the workflow and Dockerfile changes before creating a release
tag. Use a new Docker-compatible release tag name for each release:

```bash
git tag v1.0.1
git push origin v1.0.1
```

The versioned builder tag is always `builder-<tag>` and the runnable tag is
`<tag>`. The two mutable aliases update on tag builds. New builds do not publish
`base-*` tags. After publishing the runnable image, the workflow removes existing
package versions tagged only with `base-*` names; versions with any other tag
are preserved. This uses the publishing repository's package admin access through
`GITHUB_TOKEN`; see [GitHub package deletion permissions](https://docs.github.com/en/packages/learn-github-packages/deleting-and-restoring-a-package#required-permissions-to-delete-or-restore-a-package).
Existing release tags do not automatically gain builder images when this
workflow changes.

For anonymous pulls, make the GHCR package public after its first publication.
For private packages, authenticate pulls and grant consuming repositories access
to the package. See [GHCR access and visibility](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry).

To compile a downstream service using the published dependencies, its Dockerfile
can be:

```dockerfile
FROM ghcr.io/<owner>/<repository>:builder-v1.0.1 AS build
WORKDIR /build
COPY . .
RUN cargo build --locked --release --package app --bin app \
    && install -Dm755 target/release/app /out/app

FROM ghcr.io/<owner>/<repository>:v1.0.1 AS runtime
ENV HQL_LOG_SYNC=immediate
COPY --from=build --chown=65532:65532 /out/app /app/app
EXPOSE 8080/tcp
```

Replace the owner, repository, version, package, and binary name with the intended
values. Use `builder-latest` and `latest` together to consume the latest tag build, or pin
versioned tags for repeatable builds. Exclude host `target/` directories,
credentials, local env files, and database state from the downstream build
context as this template's `.dockerignore` does.
The runnable image supplies `WORKDIR`, `USER`, HiQLite defaults, `VOLUME`,
`STOPSIGNAL`, and `ENTRYPOINT`; copying the binary to `/app/app` replaces the
template binary with the downstream service.
Configure the binary to listen on `0.0.0.0:8080` and publish it with
`--publish 8080:8080`. For hosts retaining this template's configuration, set
`APP_ADDR=0.0.0.0:8080`. `EXPOSE` does not change the application's listen port.

The binary must match the image's Linux architecture and be compatible with
Debian 13's glibc. Building with `rust:1-slim-trixie` matches this runtime. Any
additional dynamically linked libraries required by a service must also be
provided in its runtime image. HiQLite code and migrations remain embedded in
the service binary.

### Dependency reuse and build timing

The builder and consumer must use the same pinned Rust toolchain, native Linux
architecture, `/build` working directory, and release profile. The builder
inherits `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_RELEASE_DEBUG=0`, and
`CARGO_PROFILE_RELEASE_STRIP=symbols`; keep them in the consumer. Use the same
Cargo feature selections and compiler flags, including `RUSTFLAGS` and any
`.cargo/config.toml` settings. The template uses the native target without an
explicit `--target` and adds no `RUSTFLAGS`. Changing these settings invalidates
affected artifacts. Matching dependencies can be reused; new versions, new
dependencies, changed features, and workspace source still compile normally.
See the [cargo-chef cache limitations](https://github.com/LukeMathWalker/cargo-chef#benefits-vs-limitations).

Measure the same service source and build settings using two fresh, isolated
BuildKit builders: one Dockerfile starting from the compiler image and building
all dependencies, and one using `builder-<tag>` as above. Time the entire
`docker buildx build --progress=plain` invocation, starting before pulling base
images and ending after exporting the runtime image. Do not pre-pull the builder
or import external caches for the fresh comparison. Record the builder image's
compressed size and the layer download/extraction time in the plain build log.

Then change one application `.rs` file in a temporary copy of the service and
rebuild with each respective BuildKit builder. Preserve the first build's cache
and use `cargo build --locked --release --package app --bin app -v` in the timed
Dockerfiles to verify that unchanged registry dependencies are reported as
`Fresh` while the application recompiles. Record all four wall times and the
CPU architecture, job count, Rust version, image digests, and network conditions.
The download cost is part of the fresh builder measurement; a faster Cargo step
alone does not establish a faster fresh service build.

The 2026-11-24 comparison used Linux amd64, an Intel i5-12400F (12 logical CPUs),
62 GiB RAM, four Cargo jobs, BuildKit 0.35.1, and the pinned
`rustc 1.102.0-nightly (9c5648833 2026-11-10)`. Separate empty BuildKit builders
included all image downloads, extraction, and OCI export in the fresh timings.
The compiled-dependency builder was pulled from GHCR. No background ARM64
emulation build ran during these measurements.

| Build | Compiler-only image | Compiled-dependency builder |
| --- | ---: | ---: |
| Fresh service | 389.2 s | 258.1 s |
| After one application source edit | 55.6 s | 65.8 s |

The fresh builder case was 34% faster in this single comparison. Its compressed
amd64 layers totaled 968.3 MB; the builder download/extraction stage took 88.9 s,
overlapping other stages and included in the total above. All 294 registry
dependency names were `Fresh` in both builder cases. Source-edit rebuilds took
10.2 s longer with the builder: its five workspace crates compiled again, while
the compiler-only warm build recompiled only `app`. The edit added one blank
line to `src/main.rs` in separate temporary copies with matching source hashes.

Both cases used source revision `bd74a1d` and the same Rust base digest
`sha256:3b199fd6db7d709274df56565b8f4003f9e30d7bfcff9d53148c86053b7855e2`.
The builder was pinned to
`sha256:ea3951c303edc8a629e8e1d7c5f2c4aacf741fb353a88c204db7bc25f8dd2e19`.
Both timed Dockerfiles retained the same `v0.1.0` runtime image to hold packaging
constant; the published `v1.0.1` runtimes were checked separately.

The [native v1.0.1 publication](https://github.com/trungthudo13/rst-ddd-tpl/actions/runs/45412614743)
completed in 9 minutes 3 seconds. Its builder and runtime tags include amd64 and
arm64, and each latest alias matches its versioned image. The original runnable
`v0.1.0` digest is unchanged; `base-*` tags were removed. Both published runtimes
passed health and Item CRUD smoke checks. ARM64 runtime execution used local
QEMU for that smoke check; all release compilation ran on native CI runners.
