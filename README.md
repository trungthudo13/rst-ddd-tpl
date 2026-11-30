# Rust with DDD template

A general-purpose Rust service template organized with Domain-Driven Design
(DDD) and hexagonal boundaries. It combines **Axum** for HTTP APIs, **Tokio** for
the async runtime, and **HiQLite** for demo persistence.

The Item CRUD example shows how to separate domain rules, application use cases,
infrastructure adapters, and presentation contracts. Root `src/` owns both
presentation and the executable; `apps/` contains the shared, domain, application,
and infrastructure libraries. Explicit layer-owned mapper directories preserve
representation boundaries, enforced by `cargo lint`. Replace or extend Item with
your own business modules and services.

Diagnostic logging defaults to OTLP HTTP/protobuf into VictoriaLogs. Set
`LOGGING_PROVIDER=console` for local console output, `both` for both outputs, or
`disabled` to turn them off. See [logging configuration and lifecycle](ARCHITECTURE.md#diagnostic-logging)
for defaults, delivery limits, and verification.

See [Architecture](ARCHITECTURE.md) for module responsibilities, separation
rationale, and instructions to run and adapt the template.

Tag pushes publish the runnable demo and a Rust builder with compiled
dependencies to GitHub Container Registry, including `latest` and `builder-latest`.
See [image publishing and reuse](ARCHITECTURE.md#publishing-and-reusing-images)
for release commands and downstream Dockerfiles.
