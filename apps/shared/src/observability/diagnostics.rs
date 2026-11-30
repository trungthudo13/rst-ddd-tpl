use std::{
    sync::Mutex,
    time::Instant,
};

use tracing::{
    Event,
    Subscriber,
};
use tracing_subscriber::{
    Layer,
    layer::Context,
};

use super::config::DIAGNOSTIC_INTERVAL;

#[derive(Default)]
pub(super) struct Diagnostics {
    last_report: Mutex<Option<Instant>>,
}

pub(super) fn is_internal(metadata: &tracing::Metadata<'_>) -> bool {
    matches!(
        metadata.target().split("::").next(),
        Some(
            "opentelemetry"
                | "opentelemetry_sdk"
                | "opentelemetry_otlp"
                | "opentelemetry_http"
                | "opentelemetry_appender_tracing"
        )
    )
}

impl<S: Subscriber> Layer<S> for Diagnostics {
    fn on_event(
        &self,
        event: &Event<'_>,
        _: Context<'_, S>,
    ) {
        let metadata = event.metadata();
        if is_internal(metadata) && *metadata.level() <= tracing::Level::WARN {
            let Ok(mut last) = self.last_report.lock()
            else {
                return;
            };
            if last.is_none_or(|last| last.elapsed() >= DIAGNOSTIC_INTERVAL) {
                *last = Some(Instant::now());
                eprintln!(
                    "Observability diagnostic: {} (details omitted; at most once per 30 seconds)",
                    metadata.name()
                );
            }
        }
    }
}
