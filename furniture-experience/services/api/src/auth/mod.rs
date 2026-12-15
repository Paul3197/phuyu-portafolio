//! Autenticación de administración: login, logout y sesión (PDF §7.2, §9).
//!
//! - Cookie `nc_session` HttpOnly + SameSite=Strict (+ Secure según config). Solo
//!   se guarda en BD el SHA-256 del token.
//! - CSRF por token sincronizado: se devuelve en el JSON de login/me, el cliente lo
//!   mantiene en memoria y lo envía en `X-CSRF-Token` en toda operación mutable.
//! - No existe registro público: los admins se crean con `cargo run -- create-admin`.

pub mod extract;
pub mod password;

use std::net::SocketAddr;

use axum::{
    Json, Router,
    extract::{ConnectInfo, FromRequestParts, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::{ApiError, ApiJson},
    state::AppState,
};
pub use extract::AdminUser;

const SESSION_COOKIE: &str = "nc_session";
const SESSION_HOURS: i32 = 8;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/me", get(me))
}

#[derive(Serialize)]
struct UserView {
    id: Uuid,
    email: String,
    role: &'static str,
}

#[derive(Serialize)]
struct SessionView {
    user: UserView,
    csrf_token: String,
}

#[derive(Deserialize)]
struct LoginInput {
    email: String,
    password: String,
}

/// IP del cliente (la del socket; no se confía en cabeceras reenviadas).
pub(crate) struct ClientIp(pub String);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or_else(|| "unknown".to_owned(), |c| c.0.ip().to_string());
        Ok(Self(ip))
    }
}

fn cookie(value: &str, max_age: i32, secure: bool) -> HeaderValue {
    let secure = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{secure}"
    ))
    .expect("cookie ASCII")
}

pub(crate) fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == SESSION_COOKIE && !value.is_empty()).then_some(value)
        })
}

#[derive(sqlx::FromRow)]
struct LoginRow {
    id: Uuid,
    email: String,
    password_hash: String,
}

async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    ApiJson(input): ApiJson<LoginInput>,
) -> Result<Response, ApiError> {
    let email = input.email.trim().to_lowercase();
    let (email_key, ip_key) = (format!("e:{email}"), format!("i:{ip}"));
    if state.login_by_email.is_limited(&email_key) || state.login_by_ip.is_limited(&ip_key) {
        return Err(ApiError::TooManyRequests);
    }

    let well_formed = (3..=254).contains(&email.len())
        && (1..=password::MAX_PASSWORD_LEN).contains(&input.password.len());
    let user: Option<LoginRow> = if well_formed {
        sqlx::query_as(
            "SELECT id, email, password_hash FROM users \
             WHERE lower(email) = $1 AND is_active AND role = 'admin'",
        )
        .bind(&email)
        .fetch_optional(&state.pool)
        .await?
    } else {
        None
    };

    let phc = user.as_ref().map_or_else(
        || password::dummy_hash().to_owned(),
        |u| u.password_hash.clone(),
    );
    let attempt = input.password;
    let verified = tokio::task::spawn_blocking(move || password::verify(&attempt, &phc))
        .await
        .map_err(|e| ApiError::Fault(e.to_string()))?;

    let Some(user) = user.filter(|_| verified) else {
        state.login_by_email.record(&email_key);
        state.login_by_ip.record(&ip_key);
        return Err(ApiError::InvalidCredentials);
    };
    state.login_by_email.clear(&email_key);

    let token = password::random_token();
    let csrf_token = password::random_token();
    sqlx::query("DELETE FROM sessions WHERE expires_at < now()")
        .execute(&state.pool)
        .await?;
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, csrf_token, expires_at) \
         VALUES ($1, $2, $3, now() + make_interval(hours => $4))",
    )
    .bind(password::token_hash(&token))
    .bind(user.id)
    .bind(&csrf_token)
    .bind(SESSION_HOURS)
    .execute(&state.pool)
    .await?;

    let view = SessionView {
        user: UserView {
            id: user.id,
            email: user.email,
            role: "admin",
        },
        csrf_token,
    };
    Ok((
        [(
            header::SET_COOKIE,
            cookie(&token, SESSION_HOURS * 3600, state.cookie_secure),
        )],
        Json(view),
    )
        .into_response())
}

/// Restaura la sesión al recargar la página (devuelve el token CSRF).
async fn me(admin: AdminUser) -> Json<SessionView> {
    Json(SessionView {
        user: UserView {
            id: admin.id,
            email: admin.email,
            role: "admin",
        },
        csrf_token: admin.csrf_token,
    })
}

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    _admin: AdminUser,
) -> Result<Response, ApiError> {
    if let Some(token) = session_token(&headers) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(password::token_hash(token))
            .execute(&state.pool)
            .await?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, cookie("", 0, state.cookie_secure))],
    )
        .into_response())
}

/// Crea o actualiza un administrador (único camino: no hay registro público).
pub async fn upsert_admin(pool: &PgPool, email: &str, plain: &str) -> Result<(), ApiError> {
    let email = email.trim().to_lowercase();
    if !(3..=254).contains(&email.len()) || !email.contains('@') {
        return Err(ApiError::Fault("ADMIN_EMAIL no válido".into()));
    }
    if !(password::MIN_PASSWORD_LEN..=password::MAX_PASSWORD_LEN).contains(&plain.len()) {
        return Err(ApiError::Fault(format!(
            "ADMIN_PASSWORD debe tener entre {} y {} caracteres",
            password::MIN_PASSWORD_LEN,
            password::MAX_PASSWORD_LEN
        )));
    }
    let plain = plain.to_owned();
    let phc = tokio::task::spawn_blocking(move || password::hash(&plain))
        .await
        .map_err(|e| ApiError::Fault(e.to_string()))?
        .map_err(|e| ApiError::Fault(e.to_string()))?;
    sqlx::query(
        "INSERT INTO users (email, password_hash, role) VALUES ($1, $2, 'admin') \
         ON CONFLICT (lower(email)) DO UPDATE SET password_hash = $2, is_active = true",
    )
    .bind(&email)
    .bind(phc)
    .execute(pool)
    .await?;
    // Cambiar la clave invalida las sesiones abiertas de ese usuario.
    sqlx::query(
        "DELETE FROM sessions WHERE user_id = (SELECT id FROM users WHERE lower(email) = $1)",
    )
    .bind(&email)
    .execute(pool)
    .await?;
    Ok(())
}
