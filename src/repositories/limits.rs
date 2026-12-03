// Limit-related database queries live here.
use crate::models::limits::{AddLimitInput, GetLimitResponse, HttpMethods, UpdateLimitInput};
use crate::state::AppState;
use axum::extract::State;
use sqlx::{Error, query, query_as};

pub async fn get_config_by_route(
    state: &State<AppState>,
    application_name: &str,
    route_name: &str,
    method_name: &HttpMethods,
) -> Result<(f64, f64), Error> {
    let (capacity, refill): (f64, f64) = query_as(
        "SELECT capacity, refill_rate FROM public.limits WHERE application_name = $1 AND route_name = $2 AND method_name = $3",
    )
    .bind(application_name)
    .bind(route_name)
    .bind(format!("{:?}", method_name))
    .fetch_one(&state.pool)
    .await?;

    Ok((capacity, refill))
}

pub async fn get_config(
    state: &State<AppState>,
    limit_input: &AddLimitInput,
) -> Result<(f64, f64), Error> {
    get_config_by_route(
        state,
        &limit_input.application_name,
        &limit_input.route_name,
        &limit_input.method_name,
    )
    .await
}

pub async fn get_config_by_id(
    state: &State<AppState>,
    id: &String,
) -> Result<GetLimitResponse, Error> {
    let res: GetLimitResponse = query_as(
        "SELECT id::text AS id, application_name, route_name, method_name, refill_rate, capacity, last_updated::text AS last_updated, created_at::text AS created_at FROM public.limits WHERE id = $1::uuid"
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(res)
}

pub async fn get_configs(
    state: &State<AppState>,
    limit: &i32,
    offset: &i32,
) -> Result<Vec<GetLimitResponse>, Error> {
    let res: Vec<GetLimitResponse> = query_as(
        "SELECT id::text AS id, application_name, route_name, method_name, refill_rate, capacity, last_updated::text AS last_updated, created_at::text AS created_at FROM public.limits LIMIT $1 OFFSET $2 ORDER BY last_updated DESC"
    )
    .bind(&limit)
    .bind(&offset)
    .fetch_all(&state.pool)
    .await?;
    Ok(res)
}

pub async fn add_config(
    state: &State<AppState>,
    limit_input: &AddLimitInput,
) -> std::result::Result<(), Error> {
    query(
        "INSERT INTO public.limits (application_name, route_name, method_name, refill_rate, capacity) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(&limit_input.application_name)
    .bind(&limit_input.route_name)
    .bind(format!("{:?}", limit_input.method_name))
    .bind(limit_input.refill_rate)
    .bind(limit_input.capacity)
    .execute(&state.pool)
    .await?;

    Ok(())
}

pub async fn delete_config(state: &State<AppState>, id: &String) -> Result<GetLimitResponse, Error> {
    let res: GetLimitResponse = query_as(
        "DELETE FROM public.limits WHERE id = $1 RETURNING id, application_name, route_name, method_name, refill_rate, capacity, last_updated::text AS last_updated, created_at::text AS created_at"
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(res)
}

pub async fn update_config(
    state: &State<AppState>,
    id: &String,
    update: &UpdateLimitInput,
) -> Result<GetLimitResponse, Error> {
    let method_name = update
        .method_name
        .as_ref()
        .map(|m| format!("{:?}", m));

    let res: GetLimitResponse = query_as(
        "UPDATE public.limits SET
            application_name = COALESCE($2, application_name),
            route_name = COALESCE($3, route_name),
            method_name = COALESCE($4::http_method, method_name),
            refill_rate = COALESCE($5, refill_rate),
            capacity = COALESCE($6, capacity),
            last_updated = NOW()
        WHERE id = $1::uuid
        RETURNING id::text AS id, application_name, route_name, method_name, refill_rate, capacity, last_updated::text AS last_updated, created_at::text AS created_at",
    )
    .bind(id)
    .bind(update.application_name.as_deref())
    .bind(update.route_name.as_deref())
    .bind(method_name)
    .bind(update.refill_rate)
    .bind(update.capacity)
    .fetch_one(&state.pool)
    .await?;

    Ok(res)
}