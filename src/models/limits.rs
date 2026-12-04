// Domain models live here (e.g. rate limit rules, buckets, clients).
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Type};
use validator::Validate;

#[derive(Debug, Clone, PartialEq, Eq, Type, Serialize, Deserialize)]
#[sqlx(type_name = "http_method", rename_all = "UPPERCASE")]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethods {
    GET,
    POST,
    PUT,
    PATCH,
    DELETE,
    OPTIONS,
}

// For attempting to use limit
#[derive(Debug, Clone, Validate, Serialize, Deserialize, FromRow)]
pub struct LimitInput {
    pub ip: String,
    pub application_name: String,
    pub route_name: String,
    pub method_name: HttpMethods,
}

#[derive(Debug, Clone, Validate, Serialize, Deserialize, FromRow)]
pub struct LimitResponse {
    pub allowed: bool,
}

// CRUD OPs for internal website

// For GET /limits/:id and /limits
#[derive(Debug, Clone, Validate, Serialize, Deserialize, FromRow)]

pub struct GetLimitResponse {
    pub id: String,
    pub application_name: String,
    pub route_name: String,
    pub method_name: HttpMethods,
    pub refill_rate: f32,
    pub capacity: f32, 
    pub last_updated: String,
    pub created_at: String
}

#[derive(Debug, Clone, Validate, Serialize, Deserialize, FromRow)]

pub struct GetLimitsResponse {
    pub last_updated: String,
    pub limits: Vec<GetLimitResponse>,
}

// GET /limits query (?limit=&offset=)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListLimitsQuery {
    pub limit: i32,
    pub offset: i32,
}

// PATCH /limits
#[derive(Debug, Clone, Validate, Serialize, Deserialize, FromRow)]
pub struct UpdateLimitInput {
    pub application_name: Option<String>,
    pub route_name: Option<String>,
    pub method_name: Option<HttpMethods>,
    pub refill_rate: Option<f32>,
    pub capacity: Option<f32>,
}

// Add /limits (rare, but an option on the application)
#[derive(Debug, Clone, Validate, Serialize, Deserialize, FromRow)]
pub struct AddLimitInput {
    #[validate(length(min = 1))]
    pub application_name: String,
    #[validate(length(min = 1))]
    pub route_name: String,
    pub method_name: HttpMethods,
    #[validate(range(min = 0.0, max = 100.0))]
    pub refill_rate: f32,
    #[validate(range(min = 0.0, max = 100.0))]
    pub capacity: f32,
}
