use std::{
    process::Command,
    time::{
        Duration,
        Instant,
    },
};

use opentelemetry_proto::tonic::common::v1::{
    AnyValue,
    KeyValue,
    any_value::Value,
};

use super::{
    config::config,
    fixtures::{
        Buffer,
        MockOtlp,
    },
};
use crate::{
    Error,
    observability::{
        self,
        ServiceMetadata,
        logging,
    },
};

fn value<'a>(
    attributes: &'a [KeyValue],
    key: &str,
) -> &'a Value {
    attributes
        .iter()
        .find(|attribute| attribute.key == key)
        .and_then(|attribute| attribute.value.as_ref())
        .and_then(|value| value.value.as_ref())
        .unwrap()
}

fn string(value: &str) -> Value {
    Value::StringValue(value.into())
}

#[tokio::test]
async fn both_outputs_map_fields_filter_batch_and_flush_without_duplicate_records() {
    let server = MockOtlp::start(200, Duration::ZERO);
    let config = config(&[
        ("LOGGING_PROVIDER", "both"),
        ("RUST_LOG", "warn,app::allowed=info"),
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", &server.endpoint),
        ("OTEL_BLRP_MAX_QUEUE_SIZE", "8"),
        ("OTEL_BLRP_MAX_EXPORT_BATCH_SIZE", "2"),
        ("OTEL_BLRP_SCHEDULE_DELAY", "60000"),
        (
            "OTEL_RESOURCE_ATTRIBUTES",
            "deployment.environment.name=test,service.version=ignored",
        ),
        ("OTEL_SERVICE_NAME", "test-service"),
    ]);
    let metadata = ServiceMetadata {
        name: "default-app",
        version: "2.3.4",
    };
    let buffer = Buffer::default();
    let (subscriber, guard) = logging::build(&config, metadata, buffer.clone()).unwrap();
    tracing::dispatcher::with_default(&subscriber, || {
        let span =
            tracing::info_span!(target: "app::allowed", "request", request_id = "console-span");
        let _entered = span.enter();
        for sequence in 0..3 {
            tracing::info!(target: "app::allowed", sequence, operation = "create_item", outcome = "success", elapsed_ms = 42_u64, enabled = true, ratio = 1.5_f64, detail = %"displayed", "payload marker");
        }
        tracing::info!(target: "app::blocked", "filtered message");
    });
    server.wait_for_requests(1);
    let provider = guard.provider.as_ref().unwrap().clone();
    tokio::task::spawn_blocking(move || provider.force_flush()).await.unwrap().unwrap();
    guard.shutdown().await.unwrap();
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    let mut sequences = Vec::new();
    for request in requests.iter() {
        assert!(request.headers.starts_with("POST /insert/opentelemetry/v1/logs HTTP/1.1\r\n"));
        assert!(
            request.headers.to_lowercase().contains("content-type: application/x-protobuf\r\n")
        );
        let resource = &request.payload.resource_logs[0];
        let attributes = &resource.resource.as_ref().unwrap().attributes;
        assert_eq!(value(attributes, "service.name"), &string("test-service"));
        assert_eq!(value(attributes, "service.version"), &string("2.3.4"));
        assert_eq!(
            value(attributes, "deployment.environment.name"),
            &string("test")
        );
        let records = &resource.scope_logs[0].log_records;
        assert!(records.len() <= 2);
        for record in records {
            assert_eq!(
                record.body.as_ref().unwrap().value.as_ref(),
                Some(&string("payload marker"))
            );
            assert_eq!(record.severity_number, 9);
            assert_eq!(record.severity_text, "INFO");
            assert!(record.time_unix_nano > 0 || record.observed_time_unix_nano > 0);
            assert_eq!(
                value(&record.attributes, "operation"),
                &string("create_item")
            );
            assert_eq!(value(&record.attributes, "outcome"), &string("success"));
            assert_eq!(
                value(&record.attributes, "elapsed_ms"),
                &Value::IntValue(42)
            );
            assert_eq!(
                value(&record.attributes, "enabled"),
                &Value::BoolValue(true)
            );
            assert_eq!(value(&record.attributes, "ratio"), &Value::DoubleValue(1.5));
            assert_eq!(value(&record.attributes, "detail"), &string("displayed"));
            assert!(!record.attributes.iter().any(|attribute| attribute.key == "request_id"));
            assert!(record.trace_id.is_empty());
            assert!(record.span_id.is_empty());
            sequences.push(value(&record.attributes, "sequence").clone());
        }
    }
    assert_eq!(sequences, [
        Value::IntValue(0),
        Value::IntValue(1),
        Value::IntValue(2)
    ]);
    let bytes = buffer.0.lock().unwrap();
    let lines: Vec<serde_json::Value> = std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["target"], "app::allowed");
    assert_eq!(lines[0]["fields"]["message"], "payload marker");
    assert_eq!(lines[0]["fields"]["elapsed_ms"], 42);
    assert_eq!(lines[0]["span"]["request_id"], "console-span");
    assert!(lines[0]["timestamp"].as_str().is_some());
}

#[tokio::test]
async fn console_formats_flush_on_shutdown_and_disabled_creates_no_outputs() {
    let server = MockOtlp::start(200, Duration::ZERO);
    for format in ["json", "pretty", "compact", "disabled"] {
        let provider = if format == "disabled" { "disabled" } else { "console" };
        let config = config(&[
            ("LOGGING_PROVIDER", provider),
            ("LOGGING_CONSOLE_FORMAT", format),
            ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", &server.endpoint),
        ]);
        let metadata = ServiceMetadata {
            name: "app",
            version: "1.0",
        };
        let buffer = Buffer::default();
        let (subscriber, guard) = logging::build(&config, metadata, buffer.clone()).unwrap();
        assert!(guard.provider.is_none());
        assert_eq!(guard.console.is_none(), format == "disabled");
        tracing::dispatcher::with_default(&subscriber, || {
            if format == "disabled" {
                assert!(!tracing::enabled!(tracing::Level::ERROR));
            }
            tracing::warn!(target: "app::test", count = 7, "console marker");
        });
        guard.shutdown().await.unwrap();
        let bytes = buffer.0.lock().unwrap();
        let output = std::str::from_utf8(&bytes).unwrap();
        if format == "disabled" {
            assert!(output.is_empty());
        }
        else {
            assert!(output.contains("console marker"));
            assert!(output.contains("WARN"));
            assert!(output.contains("app::test"));
            assert!(output.contains('7'));
        }
    }
    assert!(server.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn schedule_exports_below_the_batch_threshold_and_shutdown_errors_still_flush_console() {
    let server = MockOtlp::start(200, Duration::ZERO);
    let config = config(&[
        ("LOGGING_PROVIDER", "both"),
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", &server.endpoint),
        ("OTEL_BLRP_SCHEDULE_DELAY", "10"),
    ]);
    let metadata = ServiceMetadata::new("app", "1.0");
    let buffer = Buffer::default();
    let (subscriber, guard) = logging::build(&config, metadata, buffer.clone()).unwrap();
    tracing::dispatcher::with_default(&subscriber, || {
        tracing::info!("scheduled export marker");
    });
    server.wait_for_requests(1);
    let provider = guard.provider.as_ref().unwrap().clone();
    tokio::task::spawn_blocking(move || provider.shutdown()).await.unwrap().unwrap();
    tracing::dispatcher::with_default(&subscriber, || {
        tracing::info!("console after remote shutdown");
    });
    assert!(matches!(
        guard.shutdown().await,
        Err(Error::ObservabilityShutdown(_))
    ));
    let bytes = buffer.0.lock().unwrap();
    let output = std::str::from_utf8(&bytes).unwrap();
    assert!(output.contains("scheduled export marker"));
    assert!(output.contains("console after remote shutdown"));
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn slow_backend_and_full_queue_do_not_block_event_producers() {
    let server = MockOtlp::start(200, Duration::from_millis(300));
    let config = config(&[
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", &server.endpoint),
        ("OTEL_EXPORTER_OTLP_LOGS_TIMEOUT", "40"),
        ("OTEL_BLRP_MAX_QUEUE_SIZE", "2"),
        ("OTEL_BLRP_MAX_EXPORT_BATCH_SIZE", "1"),
    ]);
    let metadata = ServiceMetadata {
        name: "app",
        version: "1.0",
    };
    let (subscriber, guard) = logging::build(&config, metadata, std::io::sink()).unwrap();
    let started = Instant::now();
    tracing::dispatcher::with_default(&subscriber, || {
        for sequence in 0..100 {
            tracing::info!(sequence, "bounded queue marker");
        }
    });
    assert!(started.elapsed() < Duration::from_millis(300));
    let _ = guard.shutdown().await;
    let requests = server.requests.lock().unwrap();
    let count: usize = requests
        .iter()
        .flat_map(|request| &request.payload.resource_logs)
        .flat_map(|resource| &resource.scope_logs)
        .map(|scope| scope.log_records.len())
        .sum();
    assert!(count < 100);
}

#[tokio::test]
async fn unreachable_endpoint_does_not_prevent_startup_or_business_work() {
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/v1/logs", socket.local_addr().unwrap());
    drop(socket);
    let config = config(&[
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", &endpoint),
        ("OTEL_EXPORTER_OTLP_LOGS_TIMEOUT", "50"),
    ]);
    let metadata = ServiceMetadata {
        name: "app",
        version: "1.0",
    };
    let (subscriber, guard) = logging::build(&config, metadata, std::io::sink()).unwrap();
    let business_result = tracing::dispatcher::with_default(&subscriber, || {
        tracing::info!("business completed");
        42
    });
    assert_eq!(business_result, 42);
    let _ = guard.shutdown().await;
}

#[test]
fn global_registration_and_export_errors_are_isolated_in_a_child_process() {
    for status in ["400", "503"] {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "observability::tests::pipeline::global_process", "--nocapture"])
            .env("SHARED_OBSERVABILITY_TEST_CHILD", status)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("global subscriber is already installed"));
        assert!(stderr.contains("Observability diagnostic:"));
    }
}

#[test]
fn global_process() {
    let Ok(status) = std::env::var("SHARED_OBSERVABILITY_TEST_CHILD")
    else {
        return;
    };
    let server = MockOtlp::start(status.parse().unwrap(), Duration::ZERO);
    let config = config(&[
        ("RUST_LOG", "trace"),
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", &server.endpoint),
        ("OTEL_EXPORTER_OTLP_LOGS_TIMEOUT", "100"),
        ("OTEL_BLRP_MAX_QUEUE_SIZE", "8"),
        ("OTEL_BLRP_MAX_EXPORT_BATCH_SIZE", "1"),
        ("OTEL_BLRP_SCHEDULE_DELAY", "10"),
    ]);
    let metadata = ServiceMetadata {
        name: "app",
        version: "1.0",
    };
    let guard = observability::init(&config, metadata).unwrap();
    let metadata = ServiceMetadata {
        name: "app",
        version: "1.0",
    };
    assert!(matches!(
        observability::init(&config, metadata),
        Err(Error::ObservabilityInit(_))
    ));
    tracing::warn!(target: "hyper_util::client::application", "application HTTP diagnostic");
    server.wait_for_requests(1);
    std::thread::sleep(Duration::from_millis(100));
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let _ = runtime.block_on(guard.shutdown());
    tracing::warn!("event after shutdown");
    std::thread::sleep(Duration::from_millis(30));
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let record = &requests[0].payload.resource_logs[0].scope_logs[0].log_records[0];
    let body = AnyValue {
        value: Some(string("application HTTP diagnostic")),
    };
    assert_eq!(record.body, Some(body));
    assert_eq!(record.severity_number, 13);
}
