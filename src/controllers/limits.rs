use axum::response::IntoResponse;
use axum::{Json, extract::State, http::StatusCode};
use serde_json::{Value, json};
use crate::models::limits::{AddLimitInput};
use validator::{Validate};
use crate::state::AppState;

// Checks the rate limit
// If the in-memory cache doesn't have the config
// Upsert the config in the database and then register it in the cache
pub async fn check(State(_state): State<AppState>) -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({ "error": "not implemented" })),
    )
}

// Manual add limit for the service frontend (should also register in the cache)
pub async fn add_limit(State(state): State<AppState>,
Json(add): Json<AddLimitInput>,
) -> impl IntoResponse {

    /*
    pub struct AddLimitInput {
        pub application_name: String,
        pub route_name: String,
        pub method_name: HttpMethods,
        pub refill_rate: f32,
        pub tokens_remaining: f32,
    } 
    */

    let res: Result<(), _> = add.validate(); // -> Result<(), ValidationErrors>


    // Need to implement the service function next*
    match res {
        Ok(_) => {
            

            return (StatusCode::NOT_IMPLEMENTED, Json(json!({
                "message": "Not implemented yet"
            }))).into_response()
            }
            ,
        Err(_) => return (StatusCode::BAD_REQUEST, Json(json!({
                "message": "Invalid inputs received"
            }))).into_response()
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
pub async fn get_limit(State(_state): State<AppState>) -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({ "error": "not implemented" })),
    )
}

// Get limits for the service frontend, paginated by last_updated
pub async fn get_limits(State(_state): State<AppState>) -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({ "error": "not implemented" })),
    )
}
