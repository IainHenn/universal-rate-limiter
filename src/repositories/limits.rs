// Limit-related database queries live here.
use crate::{models::limits::AddLimitInput, state::AppState};
use axum::extract::State;
use sqlx::{Error, query, query_as};

pub async fn get_config(
    state: &State<AppState>,
    limit_input: &AddLimitInput,
) -> Result<(f64, f64), Error> {
    let (capacity, refill): (f64, f64) = query_as(
        "SELECT capacity, refill_rate FROM public.limits WHERE application_name = $1 AND route_name = $2 AND method_name = $3"
    )
    .bind(&limit_input.application_name)
    .bind(&limit_input.route_name)
    .bind(format!("{:?}", limit_input.method_name))
    .fetch_one(&state.pool)
    .await?;

    Ok((capacity, refill))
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
    .bind(&limit_input.refill_rate)
    .bind(&limit_input.capacity)
    .execute(&state.pool)
    .await?;

    Ok(())
}
