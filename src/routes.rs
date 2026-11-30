use axum::Router;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    ItemHandlers,
    api,
    middlewares,
    openapi::ApiDoc,
};

pub(crate) fn router(
    handlers: ItemHandlers,
    debug: bool,
) -> Router {
    let api =
        Router::new().merge(api::routes::health()).merge(api::routes::item()).with_state(handlers);
    let app = Router::new().nest("/api", api);
    let app = if debug {
        app.merge(SwaggerUi::new("/docs/swagger").url("/docs/openapi.json", ApiDoc::openapi()))
    }
    else {
        app
    };
    middlewares::request::apply(app)
}
