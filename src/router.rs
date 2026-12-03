use axum::routing::{get, post};
use axum::Router;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::{controllers::{health, limits}, state::AppState};

pub fn create_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health_check))
        .route("/limits/check", post(limits::check))
        .route("/limits", get(limits::get_limits).post(limits::add_limit))
        .route(
            "/limits/{id}",
            get(limits::get_limit)
                .patch(limits::update_limit)
                .delete(limits::delete_limit),
        )
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(state)
}
