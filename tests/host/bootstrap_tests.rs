use std::process::Command;

use shared::{
    Error,
    observability::{
        self,
        ObservabilityConfig,
        ServiceMetadata,
    },
};

#[test]
fn application_success_and_startup_error_both_flush_logging_and_preserve_the_result() {
    for outcome in ["success", "error"] {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "integration_tests::bootstrap_tests::lifecycle_process",
                "--nocapture",
            ])
            .env("APP_LOGGING_TEST_CHILD", outcome)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("Application starting"));
        assert!(stdout.contains("Application shutting down"));
        assert!(stdout.contains("event before application result"));
        assert_eq!(
            stdout.contains("Application stopped with an error"),
            outcome == "error"
        );
    }
}

#[test]
fn lifecycle_process() {
    let Some(outcome) = std::env::var_os("APP_LOGGING_TEST_CHILD")
    else {
        return;
    };
    let config = ObservabilityConfig::from_lookup(|key| {
        (key == "LOGGING_PROVIDER").then(|| "console".into())
    })
    .unwrap();
    let metadata = ServiceMetadata {
        name: "app-test",
        version: "1.0",
    };
    let guard = observability::init(&config, metadata).unwrap();
    let expected = if outcome == "error" {
        Err(Error::Unexpected("original startup failure".into()))
    }
    else {
        Ok(())
    };
    let application_result = if outcome == "error" {
        Err(Error::Unexpected("original startup failure".into()))
    }
    else {
        Ok(())
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let result = runtime.block_on(crate::bootstrap::run_with_observability(
        guard,
        async move {
            tracing::info!("event before application result");
            application_result
        },
    ));
    assert_eq!(result, expected);
}
