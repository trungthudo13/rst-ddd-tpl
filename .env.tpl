DEBUG=true                           # Enables Swagger UI and OpenAPI
APP_ADDR=127.0.0.1:13000
RUST_BACKTRACE=1

# Logging providers: opentelemetry | console | both | disabled
LOGGING_PROVIDER=opentelemetry
RUST_LOG=info
# Console output only: json | pretty | compact
LOGGING_CONSOLE_FORMAT=json
# This template has one executable. Override for each downstream service/deployment.
# Without this setting the executable's Cargo package name is used.
OTEL_SERVICE_NAME=app
OTEL_RESOURCE_ATTRIBUTES=deployment.environment.name=development
# Full logs URL; use localhost instead of victorialogs when running on the host.
OTEL_EXPORTER_OTLP_LOGS_PROTOCOL=http/protobuf
OTEL_EXPORTER_OTLP_LOGS_ENDPOINT=http://127.0.0.1:9428/insert/opentelemetry/v1/logs
# All durations below are milliseconds; batch/queue sizes are record counts.
OTEL_EXPORTER_OTLP_LOGS_TIMEOUT=10000
OTEL_BLRP_MAX_QUEUE_SIZE=2048
OTEL_BLRP_MAX_EXPORT_BATCH_SIZE=512
OTEL_BLRP_SCHEDULE_DELAY=5000

HQL_NODE_ID=1
HQL_NODES="1 127.0.0.1:18100 127.0.0.1:18200"
HQL_LISTEN_ADDR_RAFT="127.0.0.1"
HQL_LISTEN_ADDR_API="127.0.0.1"
HQL_DATA_DIR=".data"
HQL_FILENAME_DB="hiqlite.db"
HQL_SECRET_RAFT="raft-secret-change-me"
HQL_SECRET_API="api-secret-change-me"
HQL_LOG_SYNC="immediate_async"          # immediate_async | immediate | interval_<ms>
