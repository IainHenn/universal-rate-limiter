use crate::models::limits::{AddLimitInput, LimitInput, UpdateLimitInput};
use crate::repositories::limits::{add_config, get_config, get_config_by_id, get_config_by_route};
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use redis::{AsyncCommands, aio::MultiplexedConnection};
use serde_json::{Value, json};
use sqlx::Error::RowNotFound;
use std::collections::HashMap;

pub async fn check_limit(
    user_key: String,
    mut conn: MultiplexedConnection,
    capacity: f64,
    refill: f64,
    tokens: f64,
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
    let elapsed_ms = (now_ms - ts).max(0) as f64;
    // elapsed is ms; refill is tokens/sec
    let available = (tokens + (elapsed_ms / 1000.0) * refill).min(capacity);
    let allowed = available >= 1.0;
    let new_tokens = if allowed { available - 1.0 } else { available };

    // Single HSET with both fields is atomic — no torn write between tokens/ts.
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

    allowed
}

pub async fn add_config_to_cache(
    config_key: &str,
    capacity: &f64,
    refill: &f64,
    conn: &mut MultiplexedConnection,
) -> bool {
    // Config hashes are invalidated on PATCH/DELETE; do not expire while the row exists in Postgres.
    let _: () = match conn
        .hset_multiple(
            config_key,
            &[
                ("capacity", capacity.to_string()),
                ("refill_rate", refill.to_string()),
            ],
        )
        .await
    {
        Ok(res) => res,
        Err(_) => return false,
    };

    true
}

pub async fn check_user_limit(
    state: State<AppState>,
    limit_input: &LimitInput,
    ip: &str,
) -> (StatusCode, Json<Value>) {
    let mut conn = match state.redis_client.get_multiplexed_async_connection().await {
        Ok(res) => res,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Internal server error: issue with redis",
                    "allowed": false
                })),
            );
        }
    };

    let config_key = format!(
        "rl:{}:{:?}:{}",
        limit_input.application_name, limit_input.method_name, limit_input.route_name,
    );
    let user_key = format!(
        "rl:{}:{:?}:{}:{}",
        limit_input.application_name, limit_input.method_name, limit_input.route_name, ip,
    );

    // Config from cache (DB only on miss — check path never creates configs).
    let config_map: HashMap<String, String> = match conn.hgetall(&config_key).await {
        Ok(m) => m,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Internal server error: issue with redis",
                    "allowed": false
                })),
            );
        }
    };

    let mut capacity: f64 = config_map
        .get("capacity")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let mut refill: f64 = config_map
        .get("refill_rate")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);

    if config_map.is_empty() || capacity == 0.0 || refill == 0.0 {
        let (new_capacity, new_refill) = match get_config_by_route(
            &state,
            &limit_input.application_name,
            &limit_input.route_name,
            &limit_input.method_name,
        )
        .await
        {
            Ok(m) => m,
            Err(RowNotFound) => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(json!({
                        "message": "No rate limit config found for this route",
                        "allowed": false
                    })),
                );
            }
            Err(err) => {
                tracing::error!(error = %err, "check_user_limit: database config lookup failed");
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({
                        "message": "Internal server error: failed to load rate limit config",
                        "allowed": false
                    })),
                );
            }
        };
        capacity = new_capacity;
        refill = new_refill;
        if !add_config_to_cache(&config_key, &capacity, &refill, &mut conn).await {
            tracing::warn!(
                config_key = %config_key,
                "check_user_limit: failed to warm config cache after database load"
            );
        }
    }

    // User bucket from cache; initialize on first request.
    let user_map: HashMap<String, String> = match conn.hgetall(&user_key).await {
        Ok(m) => m,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Internal server error: issue with redis",
                    "allowed": false
                })),
            );
        }
    };

    let (tokens, ts): (f64, i64) = if user_map.is_empty() {
        const SET_BUCKET: &str = r#"
        local t   = redis.call('TIME')
        local now = t[1] * 1000 + math.floor(t[2] / 1000)
        redis.call('HSET', KEYS[1], 'tokens', ARGV[1], 'ts', now)
        redis.call('PEXPIRE', KEYS[1], ARGV[2])
        return now
        "#;

        let script = redis::Script::new(SET_BUCKET);
        let ttl_ms = (capacity / refill * 1000.0).ceil() as u64 + 1000;

        let now: i64 = match script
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
                );
            }
        };
        (capacity, now)
    } else {
        (
            user_map
                .get("tokens")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0),
            user_map.get("ts").and_then(|v| v.parse().ok()).unwrap_or(0),
        )
    };

    let allowed = check_limit(user_key, conn, capacity, refill, tokens, ts).await;
    (
        StatusCode::OK,
        Json(json!({
            "message": "success",
            "allowed": allowed
        })),
    )
}
pub async fn register_new_limit(
    state: State<AppState>,
    limit_input: &AddLimitInput,
    ip: &str,
) -> Response {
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
        .get("refill_rate")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);

    if capacity == 0.0 || refill == 0.0 {
        // also check db for config refill/capacity
        let (new_capacity, new_refill): (f64, f64) = match get_config(&state, limit_input).await {
            Ok(m) => m,
            Err(_) => match add_config(&state, limit_input).await {
                Ok(()) => (limit_input.capacity as f64, limit_input.refill_rate as f64),
                Err(_) => {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(json!({
                            "message": "Internal server error: Failed to create config",
                            "allowed": false
                        })),
                    )
                        .into_response();
                }
            },
        };

        capacity = new_capacity;
        refill = new_refill;
    }

    if capacity > 0.0 && refill > 0.0 {
        let _ = add_config_to_cache(&config_key, &capacity, &refill, &mut conn).await;
    }

    let user_key = format!(
        "rl:{}:{:?}:{}:{}",
        limit_input.application_name, limit_input.method_name, limit_input.route_name, ip,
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

    // Initialize the user bucket if it isn't created yet
    let (tokens, ts): (f64, i64) = if user_map.is_empty() {
        const SET_BUCKET: &str = r#"
        local t   = redis.call('TIME')
        local now = t[1] * 1000 + math.floor(t[2] / 1000)
        redis.call('HSET', KEYS[1], 'tokens', ARGV[1], 'ts', now)
        redis.call('PEXPIRE', KEYS[1], ARGV[2])
        return now
        "#;

        let script = redis::Script::new(SET_BUCKET);
        let ttl_ms = (capacity / refill * 1000.0).ceil() as u64 + 1000;

        let now: i64 = match script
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
        (capacity, now)
    } else {
        (
            user_map
                .get("tokens")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0),
            user_map.get("ts").and_then(|v| v.parse().ok()).unwrap_or(0),
        )
    };

    (
        StatusCode::OK,
        Json(json!({
            "message": "success",
            "allowed": check_limit(user_key, conn, capacity, refill, tokens, ts).await,
        })),
    )
        .into_response()
}

pub async fn get_config_with_id(state: State<AppState>, id: &String) -> (StatusCode, Json<Value>) {
    if uuid::Uuid::parse_str(id).is_err() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "message": "Limit not found"
            })),
        );
    }

    match get_config_by_id(&state, id).await {
        Ok(m) => (
            StatusCode::OK,
            Json(json!({
                "message": "success",
                "data": m
            })),
        ),
        Err(RowNotFound) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "message": "Limit not found"
            })),
        ),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "message": "Failed to retrieve config from server"
            })),
        ),
    }
}

pub async fn update_config_with_id(
    state: State<AppState>,
    id: &String,
    update: &UpdateLimitInput,
) -> (StatusCode, Json<Value>) {
    if uuid::Uuid::parse_str(id).is_err() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "message": "Limit not found"
            })),
        );
    }

    if update.application_name.is_none()
        && update.route_name.is_none()
        && update.method_name.is_none()
        && update.refill_rate.is_none()
        && update.capacity.is_none()
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "message": "No fields to update"
            })),
        );
    }

    let old = match get_config_by_id(&state, id).await {
        Ok(row) => row,
        Err(RowNotFound) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({
                    "message": "Limit not found"
                })),
            );
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Failed to retrieve config from server"
                })),
            );
        }
    };

    match crate::repositories::limits::update_config(&state, id, update).await {
        Ok(m) => {
            let mut conn = match state.redis_client.get_multiplexed_async_connection().await {
                Ok(res) => res,
                Err(_) => {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(json!({
                            "message": "Internal server error: issue with redis"
                        })),
                    );
                }
            };

            let old_key = format!(
                "rl:{}:{:?}:{}",
                old.application_name, old.method_name, old.route_name,
            );
            let new_key = format!(
                "rl:{}:{:?}:{}",
                m.application_name, m.method_name, m.route_name,
            );
            let capacity = m.capacity as f64;
            let refill = m.refill_rate as f64;

            if old_key != new_key {
                let _ = conn.del::<_, ()>(&old_key).await;
            }

            if !add_config_to_cache(&new_key, &capacity, &refill, &mut conn).await {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({
                        "message": "Internal server error: issue with redis"
                    })),
                );
            }

            (
                StatusCode::OK,
                Json(json!({
                    "message": "success",
                    "data": m
                })),
            )
        }
        Err(RowNotFound) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "message": "Limit not found"
            })),
        ),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "message": "Failed to update config on server"
            })),
        ),
    }
}

pub async fn get_configs(
    state: State<AppState>,
    limit: &i32,
    offset: &i32,
) -> (StatusCode, Json<Value>) {
    let _ = match crate::repositories::limits::get_configs(&state, &limit, &offset).await {
        Ok(m) => {
            return (
                StatusCode::OK,
                Json(json!({
                    "message": "success",
                    "data": m
                })),
            );
        },
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Failed to retrieve config from server"
                })),
            );
        }
    };
}

pub async fn delete_config_with_id(state: State<AppState>, id: &String) -> (StatusCode, Json<Value>) {
    if uuid::Uuid::parse_str(id).is_err() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "message": "Limit not found"
            })),
        );
    }

    let mut conn = match state.redis_client.get_multiplexed_async_connection().await {
        Ok(res) => res,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "message": "Internal server error: issue with redis"
                })),
            );
        }
    };

    match crate::repositories::limits::delete_config(&state, id).await {
        Ok(m) => {
            let key_to_delete = format!(
                "rl:{}:{:?}:{}",
                m.application_name, m.method_name, m.route_name,
            );

            let _ = conn.del::<_, ()>(&key_to_delete).await;

            (
                StatusCode::OK,
                Json(json!({
                    "message": "success",
                    "data": m
                })),
            )
        }
        Err(RowNotFound) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "message": "Limit not found"
            })),
        ),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "message": "Failed to delete config on server"
            })),
        ),
    }
}