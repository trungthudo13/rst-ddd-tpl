use std::{
    cell::Cell,
    time::Duration,
};

use tower::Layer;

use super::mappers;
use crate::Error;

thread_local! {
    static EXPORTER_THREAD: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn is_exporter_thread() -> bool {
    EXPORTER_THREAD.get()
}

#[derive(Clone)]
struct SuppressExporterTelemetry;

impl<S> Layer<S> for SuppressExporterTelemetry {
    type Service = S;

    fn layer(
        &self,
        inner: S,
    ) -> S {
        EXPORTER_THREAD.set(true);
        inner
    }
}

pub(super) fn blocking_client(timeout: Duration) -> Result<reqwest::blocking::Client, Error> {
    std::thread::Builder::new()
        .name("observability-http-init".into())
        .spawn(move || {
            reqwest::blocking::Client::builder()
                .timeout(timeout)
                .retry(reqwest::retry::never())
                .connector_layer(SuppressExporterTelemetry)
                .build()
                .map_err(mappers::errors::init)
        })
        .map_err(mappers::errors::init)?
        .join()
        .map_err(mappers::errors::client_thread_panic)?
}
