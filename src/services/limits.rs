use crate::repositories::limits::get_config;
use crate::{models::limits::AddLimitInput, repositories::limits::add_config, state::AppState};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use redis::{AsyncCommands, aio::MultiplexedConnection};
use serde_json::json;
use std::collections::HashMap;

pub async fn check_limit(
    user_key: String,
    mut conn: MultiplexedConnection,
    capacity: f64,
    refill: f64,
    tokens: u16,
    ts: i64,
) -> bool {
    let (secs, micros): (u64, u64) = redis::cmd("TIME")
        .query_async(&mut conn)
        .await
        .unwrap_or((0, 0));

    if secs == 0 && micros == 0 {
        return false;
    }

    let now_ms = (secs * 1000 + micros / 1000) as i64;
    let elapsed = now_ms - ts;
    let new_tokens = (tokens as f64 + (elapsed as f64) * 1000.0 * refill).min(capacity);

    // Single HSET with both fields is atomic — no torn read between tokens/ts.
    let _: () = match conn
        .hset_multiple(
            &user_key,
            &[
                ("tokens", new_tokens.to_string()),
                ("ts", now_ms.to_string()),
            ],
        )
        .await
    {
        Ok(res) => res,
        Err(_) => return false,
    };

    true
}

pub async fn add_config_to_cache(
    config_key: &str,
    capacity: &f64,
    refill: &f64,
    conn: &mut MultiplexedConnection,
) -> bool {
    const SET_CONFIG_BUCKET: &str = r#"
    redis.call('HSET', KEYS[1], 'capacity', ARGV[1], 'refill_rate', ARGV[2])
    redis.call('PEXPIRE', KEYS[1], ARGV[3])
    return 1
    "#;

    let script = redis::Script::new(SET_CONFIG_BUCKET);

    let _: i64 = match script
        .key(config_key)
        .arg(capacity)
        .arg(refill)
        .invoke_async(conn)
        .await
    {
        Ok(res) => res,
        Err(_) => return false,
    };

    true
}

pub async fn register_new_limit(state: State<AppState>, limit_input: &AddLimitInput) -> Response {
    // Check if there is a corresponding config for that route in redis
    let mut conn = match state.redis_client.get_multiplexed_async_connection().await {
        Ok(res) => res,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Internal server error: issue with redis",
                    "allowed": false
                })),
            )
                .into_response();
        }
    };

    // Check if the config is in the cache
    let config_key = format!(
        "rl:{}:{:?}:{}",
        limit_input.application_name, limit_input.method_name, limit_input.route_name,
    );

    let config_map: HashMap<String, String> = match conn.hgetall(&config_key).await {
        Ok(m) => m,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Internal server error: issue with redis",
                    "allowed": false
                })),
            )
                .into_response();
        }
    };

    let mut capacity: f64 = config_map
        .get("capacity")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let mut refill: f64 = config_map
        .get("refill_per_sec")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);

    if capacity == 0.0 || refill == 0.0 {
        // also check db for config refill/capacity
        let (new_capacity, new_refill): (f64, f64) = match get_config(&state, limit_input).await {
            Ok(m) => m,
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({
                        "message": "Internal server error: issue with redis",
                        "allowed": false
                    })),
                )
                    .into_response();
            }
        };

        capacity = new_capacity;
        refill = new_refill;
    }

    if config_map.is_empty() {
        // If not, then add it to the db on the repository level
        let _ = match add_config(&state, limit_input).await {
            Ok(m) => m,
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({
                        "message": "Internal server error: issue with redis",
                        "allowed": false
                    })),
                )
                    .into_response();
            }
        };

        // Add it to the redis cache
        let _: bool = add_config_to_cache(&config_key, &capacity, &refill, &mut conn).await;
    }

    let user_key = format!(
        "rl:{}:{:?}:{}",
        limit_input.application_name, limit_input.method_name, limit_input.route_name,
    );

    let user_map: HashMap<String, String> = match conn.hgetall(&user_key).await {
        Ok(m) => m,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Internal server error: issue with redis",
                    "allowed": false
                })),
            )
                .into_response();
        }
    };

    // Initialize the user's hash isn't created
    if user_map.is_empty() {
        const SET_BUCKET: &str = r#"
        local t   = redis.call('TIME')
        local now = t[1] * 1000 + math.floor(t[2] / 1000)
        redis.call('HSET', KEYS[1], 'tokens', ARGV[1], 'ts', now)
        redis.call('PEXPIRE', KEYS[1], ARGV[2])
        return now
        "#;

        let script = redis::Script::new(SET_BUCKET);
        let ttl_ms = (capacity / refill * 1000.0).ceil() as u64 + 1000;

        let _: i64 = match script
            .key(&user_key)
            .arg(capacity)
            .arg(ttl_ms)
            .invoke_async(&mut conn)
            .await
        {
            Ok(res) => res,
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({
                        "message": "Internal server error: issue with redis",
                        "allowed": false
                    })),
                )
                    .into_response();
            }
        };
    }

    let tokens: u16 = config_map
        .get("tokens")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let ts: i64 = config_map
        .get("refill_per_sec")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    (
        StatusCode::OK,
        Json(json!({
            "message": "success",
            "allowed":check_limit(user_key, conn, capacity, refill, tokens, ts).await,
        })),
    )
        .into_response()
}
