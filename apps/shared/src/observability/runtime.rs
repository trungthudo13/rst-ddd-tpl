use opentelemetry_sdk::logs::SdkLoggerProvider;
use tracing_appender::non_blocking::WorkerGuard;

use super::{
    config::SHUTDOWN_TIMEOUT,
    mappers,
};
use crate::Error;

#[derive(Default)]
pub struct ObservabilityGuard {
    pub(super) provider: Option<SdkLoggerProvider>,
    pub(super) console: Option<WorkerGuard>,
}

impl ObservabilityGuard {
    pub async fn shutdown(mut self) -> Result<(), Error> {
        tokio::task::spawn_blocking(move || self.shutdown_blocking())
            .await
            .map_err(mappers::errors::shutdown)?
    }

    pub(super) fn shutdown_blocking(&mut self) -> Result<(), Error> {
        let result = if let Some(provider) = self.provider.take() {
            provider.shutdown_with_timeout(SHUTDOWN_TIMEOUT).map_err(mappers::errors::shutdown)
        }
        else {
            Ok(())
        };
        drop(self.console.take());
        result
    }
}

impl Drop for ObservabilityGuard {
    fn drop(&mut self) {
        if self.provider.is_some() || self.console.is_some() {
            let provider = self.provider.take();
            let console = self.console.take();
            let result =
                std::thread::Builder::new().name("observability-cleanup".into()).spawn(move || {
                    if provider.is_some_and(|provider| {
                        provider.shutdown_with_timeout(SHUTDOWN_TIMEOUT).is_err()
                    }) {
                        eprintln!("Observability best-effort cleanup failed");
                    }
                    drop(console);
                });
            if result.is_err() {
                eprintln!("Observability best-effort cleanup could not start");
            }
        }
    }
}
