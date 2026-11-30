# Rust with DDD template

A general-purpose Rust service template using Domain-Driven Design and hexagonal
boundaries, with **Axum** for HTTP, **Tokio** for async execution, and **HiQLite**
for embedded persistence.

Item CRUD demonstrates domain rules, application use cases, infrastructure
adapters, and presentation contracts. Root `src/` owns the executable, host wiring,
and presentation; `apps/` contains the four reusable libraries. `cargo lint`
enforces repository conventions and layer-owned mapper placement.

- [Architecture](ARCHITECTURE.md): responsibilities, dependencies, Item flow, and checks.
- [Run the demo](docs/running.md): local setup, configuration, and HTTP examples.
- [Logging](docs/logging.md): console/OTLP configuration, lifecycle, and delivery limits.
- [Containers and releases](docs/containers.md): Docker, private GHCR runtime/builder publication, and CI debugging.

Logging defaults to OTLP HTTP/protobuf for VictoriaLogs. Use
`LOGGING_PROVIDER=console` for local output, `both` for both outputs, or `disabled`.
Release tag pushes publish runtime and reusable builder images with versioned
tags and the `latest` / `builder-latest` aliases.
