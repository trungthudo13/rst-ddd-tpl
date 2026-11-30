use std::fmt::Display;

use crate::Error;

pub(in crate::observability) fn filter(_: impl Display) -> Error {
    Error::ObservabilityConfig("RUST_LOG must contain valid tracing directives".into())
}

pub(in crate::observability) fn endpoint(_: impl Display) -> Error {
    Error::ObservabilityConfig(
        "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT must be an absolute http or https URL".into(),
    )
}

pub(in crate::observability) fn init(error: impl Display) -> Error {
    Error::ObservabilityInit(error.to_string())
}

pub(in crate::observability) fn client_thread_panic(_: impl std::any::Any) -> Error {
    Error::ObservabilityInit("HTTP client initialization thread panicked".into())
}

pub(in crate::observability) fn shutdown(error: impl Display) -> Error {
    Error::ObservabilityShutdown(error.to_string())
}
