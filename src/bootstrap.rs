use std::sync::Arc;

use domain::Item;
use hiqlite::NodeConfig;
use infrastructure::{
    Database,
    HiqliteItemRepository,
};
use shared::{
    ItemRepository,
    observability::{
        self,
        ObservabilityGuard,
        ServiceMetadata,
    },
};

use crate::{
    config::AppConfig,
    di,
    routes,
    server,
};

pub(crate) async fn run() -> Result<(), shared::Error> {
    let config = NodeConfig::from_env();
    let app_config = AppConfig::from_env().inspect_err(|_| {
        eprintln!("Application configuration failed");
    })?;
    let metadata = ServiceMetadata::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
    let observability = observability::init(&app_config.observability, metadata)?;
    run_with_observability(observability, run_application(config, app_config)).await
}

async fn run_application(
    config: NodeConfig,
    app_config: AppConfig,
) -> Result<(), shared::Error> {
    let database = Database::connect(config).await?;
    let repository: Arc<dyn ItemRepository<Entity = Item>> =
        Arc::new(HiqliteItemRepository::new(database.client()));
    let handlers = di::item_handlers(repository);
    let result = server::serve(
        routes::router(handlers, app_config.debug),
        &app_config.address,
    )
    .await;
    let shutdown = database.shutdown().await;
    if shutdown.is_err() {
        tracing::error!("Database shutdown failed");
    }
    result.and(shutdown)
}

pub(crate) async fn run_with_observability(
    observability: ObservabilityGuard,
    application: impl std::future::Future<Output = Result<(), shared::Error>>,
) -> Result<(), shared::Error> {
    tracing::info!("Application starting");
    let result = application.await;
    if result.is_err() {
        tracing::error!("Application stopped with an error");
    }
    tracing::info!("Application shutting down");
    if let Err(error) = observability.shutdown().await {
        eprintln!("Observability shutdown failed: {error}");
    }
    result
}
