use std::time::{
    Duration,
    Instant,
};

use opentelemetry::KeyValue;
use tracing_subscriber::EnvFilter;
use url::Url;

use super::mappers;
use crate::Error;

pub(super) const DEFAULT_ENDPOINT: &str = "http://victorialogs:9428/insert/opentelemetry/v1/logs";
pub(super) const CONSOLE_QUEUE_SIZE: usize = 2048;
pub(super) const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(15);
pub(super) const DIAGNOSTIC_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoggingProvider {
    OpenTelemetry,
    Console,
    Both,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleFormat {
    Json,
    Pretty,
    Compact,
}

pub struct ServiceMetadata<'a> {
    pub name: &'a str,
    pub version: &'a str,
}

impl<'a> ServiceMetadata<'a> {
    pub fn new(
        name: &'a str,
        version: &'a str,
    ) -> Self {
        Self {
            name,
            version,
        }
    }
}

pub struct ObservabilityConfig {
    pub(super) filter: EnvFilter,
    pub(super) console: Option<ConsoleFormat>,
    pub(super) remote: Option<OtlpConfig>,
    pub(super) service_name: Option<String>,
    pub(super) attributes: Vec<KeyValue>,
}

pub(super) struct OtlpConfig {
    pub endpoint: String,
    pub timeout: Duration,
    pub queue_size: usize,
    pub batch_size: usize,
    pub schedule_delay: Duration,
}

impl ObservabilityConfig {
    pub fn from_lookup(mut lookup: impl FnMut(&str) -> Option<String>) -> Result<Self, Error> {
        let provider = mappers::config::provider(
            &lookup("LOGGING_PROVIDER").unwrap_or_else(|| "opentelemetry".into()),
        )?;
        let filter = lookup("RUST_LOG").unwrap_or_else(|| "info".into());
        if filter.trim().is_empty() {
            return Err(Error::ObservabilityConfig(
                "RUST_LOG must not be empty".into(),
            ));
        }
        let filter = EnvFilter::try_new(filter).map_err(mappers::errors::filter)?;
        let console = if matches!(provider, LoggingProvider::Console | LoggingProvider::Both) {
            Some(mappers::config::console_format(
                &lookup("LOGGING_CONSOLE_FORMAT").unwrap_or_else(|| "json".into()),
            )?)
        }
        else {
            None
        };
        let remote = if matches!(
            provider,
            LoggingProvider::OpenTelemetry | LoggingProvider::Both
        ) {
            let protocol = lookup("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL")
                .unwrap_or_else(|| "http/protobuf".into());
            if protocol != "http/protobuf" {
                return Err(Error::ObservabilityConfig(
                    "OTEL_EXPORTER_OTLP_LOGS_PROTOCOL must be http/protobuf".into(),
                ));
            }
            let endpoint = lookup("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT")
                .unwrap_or_else(|| DEFAULT_ENDPOINT.into());
            let url = Url::parse(&endpoint).map_err(mappers::errors::endpoint)?;
            if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
                return Err(mappers::errors::endpoint("unsupported URL"));
            }
            let queue_size = positive(&mut lookup, "OTEL_BLRP_MAX_QUEUE_SIZE", 2048)?;
            let batch_size = positive(&mut lookup, "OTEL_BLRP_MAX_EXPORT_BATCH_SIZE", 512)?;
            if batch_size > queue_size {
                return Err(Error::ObservabilityConfig(
                    "OTEL_BLRP_MAX_EXPORT_BATCH_SIZE must not exceed OTEL_BLRP_MAX_QUEUE_SIZE"
                        .into(),
                ));
            }
            let remote = OtlpConfig {
                endpoint,
                timeout: milliseconds(&mut lookup, "OTEL_EXPORTER_OTLP_LOGS_TIMEOUT", 10_000)?,
                queue_size,
                batch_size,
                schedule_delay: milliseconds(&mut lookup, "OTEL_BLRP_SCHEDULE_DELAY", 5_000)?,
            };
            Some(remote)
        }
        else {
            None
        };
        let service_name = lookup("OTEL_SERVICE_NAME");
        if service_name.as_ref().is_some_and(|name| name.trim().is_empty()) {
            return Err(Error::ObservabilityConfig(
                "OTEL_SERVICE_NAME must not be empty".into(),
            ));
        }
        let attributes = if remote.is_some() {
            mappers::config::resource_attributes(
                &lookup("OTEL_RESOURCE_ATTRIBUTES").unwrap_or_default(),
            )?
        }
        else {
            Vec::new()
        };
        let config = Self {
            filter,
            console,
            remote,
            service_name,
            attributes,
        };
        Ok(config)
    }

    pub(super) fn service_name<'a>(
        &'a self,
        metadata: &'a ServiceMetadata<'_>,
    ) -> Result<&'a str, Error> {
        let name = self
            .service_name
            .as_deref()
            .or_else(|| {
                self.attributes
                    .iter()
                    .rev()
                    .find(|attribute| attribute.key.as_str() == "service.name")
                    .and_then(|attribute| {
                        match &attribute.value {
                            | opentelemetry::Value::String(value) => Some(value.as_str()),
                            | _ => None,
                        }
                    })
            })
            .unwrap_or(metadata.name)
            .trim();
        if name.is_empty() {
            return Err(Error::ObservabilityConfig(
                "service name must not be empty".into(),
            ));
        }
        Ok(name)
    }
}

fn positive(
    lookup: &mut impl FnMut(&str) -> Option<String>,
    key: &str,
    default: usize,
) -> Result<usize, Error> {
    let Some(value) = lookup(key)
    else {
        return Ok(default);
    };
    value.parse::<usize>().ok().filter(|value| *value > 0).ok_or_else(|| {
        Error::ObservabilityConfig(format!("{key} must be a positive integer without overflow"))
    })
}

fn milliseconds(
    lookup: &mut impl FnMut(&str) -> Option<String>,
    key: &str,
    default: usize,
) -> Result<Duration, Error> {
    let value = positive(lookup, key, default)?;
    let duration = Duration::from_millis(value as u64);
    if Instant::now().checked_add(duration).is_none() {
        return Err(Error::ObservabilityConfig(format!(
            "{key} overflows a duration in milliseconds"
        )));
    }
    Ok(duration)
}
