use axum::{Json, extract::State};
use serde::Serialize;
use sqlx::PgPool;

use crate::error::ApiError;

#[derive(Serialize)]
pub struct Health {
    status: &'static str,
}

/// `GET /health`: la API responde y la base de datos contesta.
pub async fn health(State(pool): State<PgPool>) -> Result<Json<Health>, ApiError> {
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .map_err(ApiError::Unavailable)?;
    Ok(Json(Health { status: "ok" }))
}
