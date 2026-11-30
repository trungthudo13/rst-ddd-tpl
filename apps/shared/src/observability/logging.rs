use std::io::Write;

use opentelemetry::KeyValue;
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::{
    Protocol,
    RetryPolicy,
    WithExportConfig,
    WithHttpConfig,
};
use opentelemetry_sdk::{
    Resource,
    logs::{
        BatchConfigBuilder,
        BatchLogProcessor,
        SdkLoggerProvider,
    },
};
use tracing::{
    Dispatch,
    Subscriber,
};
use tracing_appender::non_blocking::NonBlockingBuilder;
use tracing_subscriber::{
    Layer,
    filter::filter_fn,
    layer::SubscriberExt,
    registry::LookupSpan,
};

use super::{
    ConsoleFormat,
    ObservabilityConfig,
    ObservabilityGuard,
    ServiceMetadata,
    config::CONSOLE_QUEUE_SIZE,
    diagnostics::{
        self,
        Diagnostics,
    },
    mappers,
    transport,
};
use crate::Error;

pub fn init(
    config: &ObservabilityConfig,
    metadata: ServiceMetadata<'_>,
) -> Result<ObservabilityGuard, Error> {
    let result = build(config, metadata, std::io::stdout());
    let (subscriber, mut guard) = match result {
        | Ok(result) => result,
        | Err(error) => {
            eprintln!("Observability initialization failed");
            return Err(error);
        }
    };
    if let Err(error) = tracing::dispatcher::set_global_default(subscriber) {
        if guard.shutdown_blocking().is_err() {
            eprintln!("Observability cleanup after duplicate initialization failed");
        }
        eprintln!("Observability initialization failed: a global subscriber is already installed");
        return Err(mappers::errors::init(error));
    }
    Ok(guard)
}

pub(super) fn build(
    config: &ObservabilityConfig,
    metadata: ServiceMetadata<'_>,
    writer: impl Write + Send + 'static,
) -> Result<(Dispatch, ObservabilityGuard), Error> {
    let service_name = config.service_name(&metadata)?;
    if config.remote.is_none() && config.console.is_none() {
        return Ok((
            Dispatch::new(tracing::subscriber::NoSubscriber::default()),
            ObservabilityGuard::default(),
        ));
    }
    let mut guard = ObservabilityGuard::default();
    if let Some(remote) = &config.remote {
        let exporter = opentelemetry_otlp::LogExporter::builder()
            .with_http()
            .with_protocol(Protocol::HttpBinary)
            .with_endpoint(&remote.endpoint)
            .with_timeout(remote.timeout)
            .with_http_client(transport::blocking_client(remote.timeout)?)
            .with_retry_policy(RetryPolicy::disabled())
            .build()
            .map_err(mappers::errors::init)?;
        let batch = BatchConfigBuilder::default()
            .with_max_queue_size(remote.queue_size)
            .with_max_export_batch_size(remote.batch_size)
            .with_scheduled_delay(remote.schedule_delay)
            .build();
        let processor = BatchLogProcessor::builder(exporter).with_batch_config(batch).build();
        let resource = Resource::builder_empty()
            .with_attributes(config.attributes.clone())
            .with_attributes([
                KeyValue::new("service.name", service_name.to_owned()),
                KeyValue::new("service.version", metadata.version.to_owned()),
            ])
            .build();
        guard.provider = Some(
            SdkLoggerProvider::builder()
                .with_log_processor(processor)
                .with_resource(resource)
                .build(),
        );
    }
    let subscriber = tracing_subscriber::registry().with(config.remote.as_ref().map(|_| {
        Diagnostics::default().with_filter(filter_fn(|metadata| {
            diagnostics::is_internal(metadata) && *metadata.level() <= tracing::Level::WARN
        }))
    }));
    let bridge = guard.provider.as_ref().map(|provider| {
        OpenTelemetryTracingBridge::new(provider)
            .with_filter(filter_fn(|metadata| {
                !diagnostics::is_internal(metadata) && !transport::is_exporter_thread()
            }))
            .with_filter(config.filter.clone())
    });
    let subscriber = subscriber.with(bridge);
    let console = config.console.map(|format| {
        let (writer, worker) = NonBlockingBuilder::default()
            .buffered_lines_limit(CONSOLE_QUEUE_SIZE)
            .lossy(true)
            .finish(writer);
        guard.console = Some(worker);
        console_layer(format, writer).with_filter(config.filter.clone())
    });
    Ok((Dispatch::new(subscriber.with(console)), guard))
}

fn console_layer<S>(
    format: ConsoleFormat,
    writer: tracing_appender::non_blocking::NonBlocking,
) -> Box<dyn Layer<S> + Send + Sync>
where
    S: Subscriber + for<'a> LookupSpan<'a>, {
    let layer =
        tracing_subscriber::fmt::layer().with_writer(writer).with_ansi(false).with_target(true);
    match format {
        | ConsoleFormat::Json => layer.json().boxed(),
        | ConsoleFormat::Pretty => layer.pretty().boxed(),
        | ConsoleFormat::Compact => layer.compact().boxed(),
    }
}
