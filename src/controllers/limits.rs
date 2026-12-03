use crate::models::limits::{AddLimitInput, LimitInput};
use crate::services::limits::{check_user_limit, get_config_with_id, register_new_limit};
use crate::state::AppState;
use axum::extract::{ConnectInfo, Path, Query};
use axum::response::IntoResponse;
use axum::{Json, extract::State, http::StatusCode};
use serde_json::{Value, json};
use std::net::SocketAddr;
use validator::Validate;


// Checks the rate limit
// If the in-memory cache doesn't have the config
// Upsert the config in the database and then register it in the cache
pub async fn check(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(check): Json<LimitInput>,
) -> (StatusCode, Json<Value>) {
    check_user_limit(State(state), &check, &addr.ip().to_string()).await
}

// Manual add limit for the service frontend (should also register in the cache)
pub async fn add_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(add): Json<AddLimitInput>,
) -> impl IntoResponse {
    let res: Result<(), _> = add.validate(); // -> Result<(), ValidationErrors>

    match res {
        Ok(_) => register_new_limit(State(state), &add, &addr.ip().to_string()).await,
        Err(_) => (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "message": "Invalid inputs received"
            })),
        )
            .into_response(),
    }
}

// Update limit for the service frontend
pub async fn update_limit(State(_state): State<AppState>) -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({ "error": "not implemented" })),
    )
}

// Get limit for the service frontend
pub async fn get_limit(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> (StatusCode, Json<Value>) {
    return get_config_with_id(State(state), &id).await;
}

// Get limits for the service frontend, paginated by last_updated
pub async fn get_limits(
    State(state): State<AppState>,
    Query(limit): Query<i32>,
    Query(offset): Query<i32>,
) -> (StatusCode, Json<Value>) {
    return crate::services::limits::get_configs(State(state), &limit, &offset).await;
}
