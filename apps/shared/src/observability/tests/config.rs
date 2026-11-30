use super::super::{
    ConsoleFormat,
    ObservabilityConfig,
    ServiceMetadata,
    config::DEFAULT_ENDPOINT,
};

pub(super) fn config(values: &[(&str, &str)]) -> ObservabilityConfig {
    ObservabilityConfig::from_lookup(|key| {
        values.iter().find(|(name, _)| *name == key).map(|(_, value)| (*value).to_owned())
    })
    .unwrap()
}

#[test]
fn defaults_select_otlp_and_sdk_batching() {
    let config = config(&[]);
    assert_eq!(config.filter.to_string(), "info");
    assert!(config.console.is_none());
    let remote = config.remote.as_ref().unwrap();
    assert_eq!(remote.endpoint, DEFAULT_ENDPOINT);
    assert_eq!(remote.timeout.as_millis(), 10_000);
    assert_eq!(remote.queue_size, 2048);
    assert_eq!(remote.batch_size, 512);
    assert_eq!(remote.schedule_delay.as_millis(), 5000);
    let metadata = ServiceMetadata {
        name: "app",
        version: "1.2.3",
    };
    assert_eq!(config.service_name(&metadata).unwrap(), "app");
}

#[test]
fn invalid_configuration_names_the_setting_without_echoing_values() {
    let cases = [
        ("LOGGING_PROVIDER", "secret"),
        ("RUST_LOG", "secret=invalid"),
        ("RUST_LOG", ""),
        ("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL", "grpc"),
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "relative/path"),
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "ftp://secret.example"),
        ("OTEL_EXPORTER_OTLP_LOGS_TIMEOUT", "0"),
        ("OTEL_EXPORTER_OTLP_LOGS_TIMEOUT", "18446744073709551616"),
        ("OTEL_BLRP_MAX_QUEUE_SIZE", "0"),
        ("OTEL_BLRP_MAX_QUEUE_SIZE", "-1"),
        ("OTEL_BLRP_MAX_EXPORT_BATCH_SIZE", "0"),
        ("OTEL_BLRP_MAX_EXPORT_BATCH_SIZE", "2049"),
        ("OTEL_BLRP_SCHEDULE_DELAY", "0"),
        ("OTEL_BLRP_SCHEDULE_DELAY", "1s"),
        ("OTEL_SERVICE_NAME", " "),
        ("OTEL_RESOURCE_ATTRIBUTES", "secret"),
        ("OTEL_RESOURCE_ATTRIBUTES", "=secret"),
    ];
    for (key, value) in cases {
        let result = ObservabilityConfig::from_lookup(|name| (name == key).then(|| value.into()));
        let error = result.err().unwrap().to_string();
        assert!(error.contains(key), "{key}: {error}");
        assert!(!error.contains("secret"), "{error}");
    }
}

#[test]
fn inactive_outputs_do_not_validate_unused_settings() {
    for provider in ["console", "disabled"] {
        let config = config(&[
            ("LOGGING_PROVIDER", provider),
            ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "invalid"),
            ("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL", "grpc"),
            ("OTEL_BLRP_MAX_QUEUE_SIZE", "invalid"),
            ("OTEL_EXPORTER_OTLP_LOGS_TIMEOUT", "invalid"),
            ("OTEL_RESOURCE_ATTRIBUTES", "invalid"),
        ]);
        assert!(config.remote.is_none());
    }
    assert!(config(&[("LOGGING_CONSOLE_FORMAT", "invalid")]).console.is_none());
    for format in ["json", "pretty", "compact"] {
        assert!(
            config(&[("LOGGING_PROVIDER", "console"), ("LOGGING_CONSOLE_FORMAT", format)])
                .console
                .is_some()
        );
    }
    assert_eq!(
        config(&[("LOGGING_PROVIDER", "both")]).console,
        Some(ConsoleFormat::Json)
    );
    assert!(
        ObservabilityConfig::from_lookup(|key| {
            match key {
                | "LOGGING_PROVIDER" => Some("console".into()),
                | "LOGGING_CONSOLE_FORMAT" => Some("invalid".into()),
                | _ => None,
            }
        })
        .is_err()
    );
}

#[test]
fn resource_attributes_follow_sdk_string_pair_convention_and_service_precedence() {
    let metadata = ServiceMetadata {
        name: "app",
        version: "1.2.3",
    };
    let attributes = "service.name= resource-app , deployment.environment.name= test \
                      ,token=abc==,duplicate=first,duplicate=last,encoded=a%2Cb,";
    let resource_config = config(&[("OTEL_RESOURCE_ATTRIBUTES", attributes)]);
    assert_eq!(
        resource_config.service_name(&metadata).unwrap(),
        "resource-app"
    );
    assert_eq!(resource_config.attributes[2].value.to_string(), "abc==");
    assert_eq!(resource_config.attributes[5].value.to_string(), "a%2Cb");
    let explicit =
        config(&[("OTEL_RESOURCE_ATTRIBUTES", attributes), ("OTEL_SERVICE_NAME", "override")]);
    assert_eq!(explicit.service_name(&metadata).unwrap(), "override");
    let empty = ServiceMetadata {
        name: " ",
        version: "1.2.3",
    };
    assert!(config(&[]).service_name(&empty).is_err());
    assert!(
        config(&[("OTEL_RESOURCE_ATTRIBUTES", "service.name= ")]).service_name(&metadata).is_err()
    );
}
