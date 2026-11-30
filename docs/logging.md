# Diagnostic logging

[Architecture](../ARCHITECTURE.md) · [Run the demo](running.md) · [Containers](containers.md)

The host enables `shared/observability` and initializes it in bootstrap. Business
code emits `tracing` events. Remote output passes through OpenTelemetry to an
OTLP HTTP/protobuf endpoint, defaulting to VictoriaLogs ingestion. Deploy a
reachable backend separately; console mode works without one.

## Configuration

These are built-in defaults from
[ObservabilityConfig](../apps/shared/src/observability/config.rs).
[.env.tpl](../.env.tpl) overrides the endpoint to
`http://127.0.0.1:9428/insert/opentelemetry/v1/logs` and adds
`deployment.environment.name=development` as a resource attribute.

| Setting | Built-in default | Meaning |
| --- | --- | --- |
| `LOGGING_PROVIDER` | `opentelemetry` | `opentelemetry`, `console`, `both`, or `disabled` |
| `RUST_LOG` | `info` | Tracing directives, including module/span directives |
| `LOGGING_CONSOLE_FORMAT` | `json` | `json`, `pretty`, or `compact` |
| `OTEL_SERVICE_NAME` | Executable package name (`app`), unless `service.name` attribute is set | Deployment-specific service name |
| `OTEL_RESOURCE_ATTRIBUTES` | Empty | Comma-separated `key=value` attributes |
| `OTEL_EXPORTER_OTLP_LOGS_PROTOCOL` | `http/protobuf` | Supported protocol |
| `OTEL_EXPORTER_OTLP_LOGS_ENDPOINT` | `http://victorialogs:9428/insert/opentelemetry/v1/logs` | Full absolute HTTP(S) logs URL; no path appended |
| `OTEL_EXPORTER_OTLP_LOGS_TIMEOUT` | `10000` | HTTP timeout in milliseconds |
| `OTEL_BLRP_MAX_QUEUE_SIZE` | `2048` | Maximum queued records |
| `OTEL_BLRP_MAX_EXPORT_BATCH_SIZE` | `512` | Records per batch, at most queue size |
| `OTEL_BLRP_SCHEDULE_DELAY` | `5000` | Batch interval in milliseconds |

Process environment values override `.env`; restart after configuration changes.
Service name precedence is `OTEL_SERVICE_NAME`, resource attribute `service.name`,
then executable package name. `service.version` always uses the executable's
`CARGO_PKG_VERSION`. No instance ID is generated.

Attributes split on commas and the first `=`; whitespace is trimmed, later `=`
and percent escapes are preserved, and the last duplicate key wins. Malformed
pairs and empty keys are rejected. Keep secrets out of attributes.

Provider, filter, and service name are validated in every mode. Console/disabled
ignore remote settings; remote-only/disabled ignore console format. Invalid
configuration returns `shared::Error` without echoing supplied values. Durations
and sizes must be positive and fit their supported ranges.

For local output, set these in `.env`:

```dotenv
LOGGING_PROVIDER=console
LOGGING_CONSOLE_FORMAT=pretty
RUST_LOG=debug
```

For both outputs with a backend reachable from the host:

```dotenv
LOGGING_PROVIDER=both
RUST_LOG=info,application=debug
OTEL_EXPORTER_OTLP_LOGS_ENDPOINT=http://127.0.0.1:9428/insert/opentelemetry/v1/logs
```

The built-in `victorialogs` hostname needs a Docker network with that service name.
Inside a container, `127.0.0.1` refers to that container; use an endpoint reachable
from the application. Each downstream service should set its own service name.

## Delivery and shutdown

Console output includes timestamps, levels, targets, messages, structured fields,
and format-supported span context. Its queue holds 2048 write buffers and drops
new writes when full. Disposal requests a flush; a stalled writer can outlive it.

The remote queue also drops new records when full. Batches export at the size
threshold or interval and drain at shutdown. Each batch gets one export attempt,
with the configured HTTP timeout and no retries; failed batches are discarded.
Backend availability is not checked at startup. Export failures use an independent
stderr path and do not become business errors. SDK warning/error event names are
reported at most once per 30 seconds, without payloads, URLs, or private fields.
SDK/exporter diagnostics are excluded from remote export to prevent feedback.

Bootstrap drains the server and closes the database before the final application
event and logging shutdown, including startup/serving error paths after logging
initialization. Logging shutdown runs blocking cleanup off the async executor.
Cleanup errors preserve the application result. Skipped explicit shutdown triggers
best-effort cleanup, which process exit can interrupt.

Logging has a 15-second SDK shutdown deadline; a timeout does not cancel an
in-flight export. At the default 10-second HTTP timeout, queued batches can exceed
that budget and be lost. Server drain allows 10 seconds and database cleanup can
allow another 20 seconds. Use at least 60 seconds of container stop grace with
defaults and adjust for deployment settings; it does not extend the logging deadline.
Crash/SIGKILL can lose buffered records. Diagnostic logs provide no durable or
exactly-once delivery guarantee and cannot replace transactional audit records.

## Events and verification

Emit searchable fields directly on events:

```rust
tracing::info!(operation = "create_item", outcome = "success", "Operation completed");
```

Messages become the log body and event fields become typed attributes; `%`/`?`
fields may become strings. Plain `tracing` spans do not create remote trace/span
IDs or copy their fields to every event. Keep passwords, tokens, authorization
headers, connection strings, request bodies, and personal data out of events.
Use `#[instrument(skip_all)]` with explicit safe fields for sensitive inputs.

The host passes executable package metadata to `init` and retains the returned
`ObservabilityGuard` for `shutdown().await`. Importing the module does not
initialize it; duplicate global registration returns `ObservabilityInit`.
See [bootstrap](../src/bootstrap.rs), the
[logging implementation](../apps/shared/src/observability/logging.rs), and
[logging tests](../apps/shared/src/observability/tests.rs).

To verify an actual backend, emit a unique marker, stop the service to flush,
then query the marker and inspect the message, service name, severity, and fields.
