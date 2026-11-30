use opentelemetry::KeyValue;

use super::super::{
    ConsoleFormat,
    LoggingProvider,
};
use crate::Error;

pub(in crate::observability) fn provider(value: &str) -> Result<LoggingProvider, Error> {
    match value {
        | "opentelemetry" => Ok(LoggingProvider::OpenTelemetry),
        | "console" => Ok(LoggingProvider::Console),
        | "both" => Ok(LoggingProvider::Both),
        | "disabled" => Ok(LoggingProvider::Disabled),
        | _ => {
            Err(Error::ObservabilityConfig(
                "LOGGING_PROVIDER must be opentelemetry, console, both, or disabled".into(),
            ))
        }
    }
}

pub(in crate::observability) fn console_format(value: &str) -> Result<ConsoleFormat, Error> {
    match value {
        | "json" => Ok(ConsoleFormat::Json),
        | "pretty" => Ok(ConsoleFormat::Pretty),
        | "compact" => Ok(ConsoleFormat::Compact),
        | _ => {
            Err(Error::ObservabilityConfig(
                "LOGGING_CONSOLE_FORMAT must be json, pretty, or compact".into(),
            ))
        }
    }
}

pub(in crate::observability) fn resource_attributes(value: &str) -> Result<Vec<KeyValue>, Error> {
    value
        .split_terminator(',')
        .map(|entry| {
            let (key, value) = entry.split_once('=').ok_or_else(|| {
                Error::ObservabilityConfig(
                    "OTEL_RESOURCE_ATTRIBUTES must contain comma-separated key=value pairs".into(),
                )
            })?;
            if key.trim().is_empty() {
                return Err(Error::ObservabilityConfig(
                    "OTEL_RESOURCE_ATTRIBUTES keys must not be empty".into(),
                ));
            }
            Ok(KeyValue::new(
                key.trim().to_owned(),
                value.trim().to_owned(),
            ))
        })
        .collect()
}
