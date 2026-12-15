use axum::{
    extract::FromRequestParts,
    http::{Method, request::Parts},
};
use uuid::Uuid;

use super::{password, session_token};
use crate::{error::ApiError, state::AppState};

/// Administrador autenticado. Todo handler admin lo recibe como primer argumento:
/// valida sesión, rol y (en métodos mutables) el token CSRF antes de leer el cuerpo.
pub struct AdminUser {
    pub id: Uuid,
    pub email: String,
    pub csrf_token: String,
}

#[derive(sqlx::FromRow)]
struct SessionRow {
    id: Uuid,
    email: String,
    role: String,
    csrf_token: String,
}

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = session_token(&parts.headers).ok_or(ApiError::Unauthorized)?;
        let row: SessionRow = sqlx::query_as(
            "SELECT u.id, u.email, u.role, s.csrf_token FROM sessions s \
             JOIN users u ON u.id = s.user_id \
             WHERE s.token_hash = $1 AND s.expires_at > now() AND u.is_active",
        )
        .bind(password::token_hash(token))
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::Unauthorized)?;

        if row.role != "admin" {
            return Err(ApiError::Forbidden);
        }
        let safe = matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS);
        if !safe {
            let sent = parts
                .headers
                .get("x-csrf-token")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if !password::constant_eq(sent, &row.csrf_token) {
                return Err(ApiError::CsrfInvalid);
            }
        }
        Ok(Self {
            id: row.id,
            email: row.email,
            csrf_token: row.csrf_token,
        })
    }
}
